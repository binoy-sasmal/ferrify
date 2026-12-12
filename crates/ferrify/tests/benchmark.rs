#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use ferrify::benchmark::{self, Side, Status};
use ferrify::config::Config;
use ferrify::{gate, record, report, verify};

fn fixture(path: &Path, candidate: &str) -> Config {
    let fixtures = path.join("fixtures");
    fs::create_dir(&fixtures).unwrap();
    fs::write(fixtures.join("sentinel.txt"), b"first bytes").unwrap();
    let config = path.join("config.toml");
    fs::write(
        &config,
        format!(
            r#"
schema_version = 1
results_dir = "evidence"
fixtures_dir = "fixtures"
timeout_ms = 3000
max_output_bytes = 16384
jobs = 1
primary_workload = "copy"
[reference]
argv = ["/usr/bin/python3", "-c", "print('equal output')"]
[candidate]
argv = ["/usr/bin/python3", "-c", "print('{candidate}')"]
[[cases]]
id = "copy-check"
stdout_mode = "exact"
required = true
[[workloads]]
id = "copy"
stdout_mode = "exact"
required = true
"#,
        ),
    )
    .unwrap();
    Config::load(&config).unwrap()
}

#[test]
fn captures_valid_wall_and_rss_samples_and_rejects_stale_inputs() {
    let temp = tempfile::tempdir().unwrap();
    let config = fixture(temp.path(), "equal output");
    assert_eq!(benchmark::bench(&config, 1, 2).unwrap(), 0);
    let evidence = benchmark::load_current(&config).unwrap();
    let workload = &evidence.workloads[0];
    assert_eq!(workload.status, Status::Passed);
    assert!(workload.differences.is_empty());
    assert_eq!(workload.samples[0].side, Side::Reference);
    assert_eq!(workload.samples[2].side, Side::Candidate);
    for side in [Side::Reference, Side::Candidate] {
        let summary = workload.summary(side).unwrap();
        assert_eq!(summary.samples, 2);
        assert!(summary.wall_min_ms > 0.0 && summary.rss_median_kib > 0.0);
    }
    fs::write(config.fixtures_dir.join("sentinel.txt"), b"changed bytes").unwrap();
    let error = benchmark::load_current(&config).unwrap_err();
    assert!(error.to_string().contains("stale"));
}

#[test]
fn preflight_mismatch_prevents_sampling() {
    let temp = tempfile::tempdir().unwrap();
    let config = fixture(temp.path(), "changed output");
    assert_eq!(benchmark::bench(&config, 1, 2).unwrap(), 1);
    let evidence = benchmark::load_current(&config).unwrap();
    let workload = &evidence.workloads[0];
    assert_eq!(workload.status, Status::Mismatch);
    assert!(workload.samples.is_empty());
    assert_eq!(workload.differences[0].field, "stdout");
}

#[test]
fn gate_uses_current_evidence_and_reports_missing_release_inputs() {
    let temp = tempfile::tempdir().unwrap();
    let config = fixture(temp.path(), "equal output");
    assert_eq!(gate::gate(&config, None, None).unwrap(), 2);
    record::record(&config).unwrap();
    assert_eq!(verify::verify(&config).unwrap().exit_code(), 0);
    assert_eq!(gate::gate(&config, None, None).unwrap(), 0);
    assert_eq!(
        report::report(&config, None, Some(&config.path)).unwrap(),
        2
    );
    let markdown = fs::read_to_string(config.results_dir.join("report.md")).unwrap();
    assert!(markdown.contains("Gate exit status `2`"));
    assert!(markdown.contains("holdout-verification"));
    let report: serde_json::Value =
        ferrify::evidence::read_json(&config.results_dir.join("report.json")).unwrap();
    assert_eq!(report["exit_code"], 2);
    assert_eq!(
        report["assessment"]["public"]["evidence"]["cases"][0]["status"],
        "passed"
    );
}
