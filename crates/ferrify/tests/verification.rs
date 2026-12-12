#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ferrify::config::Config;
use ferrify::provenance::write_checked;
use ferrify::{record, verify};

const SETTINGS: &str = r#"
schema_version = 1
results_dir = "results"
fixtures_dir = "fixtures"
timeout_ms = 2500
max_output_bytes = 128
jobs = 2

[reference]
argv = ["reference"]

[candidate]
argv = ["candidate"]
"#;

const CASES: &str = r#"
[[cases]]
id = "binary"
args = ["binary"]
required = true
stdout_mode = "exact"

[[cases]]
id = "json"
args = ["json"]
required = true
stdout_mode = "json"

[[cases]]
id = "signal"
args = ["signal"]
required = true
stdout_mode = "exact"
"#;

const REFERENCE: &str = r#"
case "$1" in
  binary) printf '\377\000'; printf 'diagnostic\n' >&2; exit 7;;
  json) printf '{"z":2,"a":[1,"1"]}\n';;
  signal) kill -TERM "$$";;
esac
"#;

fn executable(directory: &Path, name: &str, body: &str) {
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn setup(cases: &str) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("ferrify.toml");
    fs::create_dir(directory.path().join("fixtures")).unwrap();
    fs::write(&config, format!("{SETTINGS}{cases}")).unwrap();
    executable(directory.path(), "reference", REFERENCE);
    executable(directory.path(), "candidate", REFERENCE);
    (directory, config)
}

fn call(command: &str, config: &Path, expected_code: i32) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_ferrify"))
        .args([command, "--config"])
        .arg(config)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn records_binary_safe_observations_and_reports_ordered_failures() {
    let (directory, path) = setup(CASES);
    call("verify", &path, 2);
    call("record", &path, 0);
    call("record", &path, 2);
    let config = Config::load(&path).unwrap();
    let snapshot = record::load_current(&config).unwrap();
    assert_eq!(snapshot.cases[0].observation.stdout, [0xff, 0]);

    let reordered = REFERENCE.replace(r#"{"z":2,"a":[1,"1"]}"#, r#"{"a":[1,"1"],"z":2}"#);
    executable(directory.path(), "candidate", &reordered);
    call("verify", &path, 0);
    let evidence = verify::load_current(&config).unwrap();
    assert_eq!(evidence.exit_code(), 0);

    let changed = reordered
        .replace("exit 7", "exit 8")
        .replace(r#"[1,"1"]"#, r#"["1",1]"#);
    executable(directory.path(), "candidate", &changed);
    assert!(verify::load_current(&config).is_err());
    call("verify", &path, 1);
    let evidence = verify::load_current(&config).unwrap();
    assert_eq!(evidence.cases[0].id, "binary");
    assert_eq!(evidence.cases[0].differences[0].field, "termination");
    assert_eq!(evidence.cases[1].id, "json");
    assert!(evidence.cases[1].differences[0].detail.contains("/a/0"));
    assert_eq!(evidence.cases[2].status, verify::Status::Passed);
}

#[test]
fn refuses_missing_required_results_even_with_a_recomputed_digest() {
    let (directory, path) = setup(CASES);
    call("record", &path, 0);
    call("verify", &path, 0);
    let config = Config::load(&path).unwrap();
    let mut evidence = verify::load_current(&config).unwrap();
    evidence.cases.remove(0);
    write_checked(&verify::verification_path(&config), &evidence, true).unwrap();
    assert!(
        verify::load_current(&config)
            .unwrap_err()
            .to_string()
            .contains("configured cases")
    );
    fs::write(directory.path().join("fixtures/new"), b"new fixture").unwrap();
    call("verify", &path, 2);
}

#[test]
fn gate_rejects_a_candidate_that_lost_execute_permission() {
    let (directory, path) = setup(CASES);
    call("record", &path, 0);
    call("verify", &path, 0);
    call("gate", &path, 0);
    fs::set_permissions(
        directory.path().join("candidate"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    let result = call("gate", &path, 2);
    assert!(String::from_utf8_lossy(&result.stdout).contains("cannot execute"));
}

#[test]
fn report_cannot_write_into_fixtures_through_a_results_symlink() {
    let (directory, path) = setup(CASES);
    let fixtures = directory.path().join("fixtures");
    fs::write(fixtures.join("report.md"), "fixture contents").unwrap();
    symlink(&fixtures, directory.path().join("results")).unwrap();
    let result = call("report", &path, 2);
    assert!(String::from_utf8_lossy(&result.stderr).contains("outside fixtures_dir"));
    assert_eq!(
        fs::read_to_string(fixtures.join("report.md")).unwrap(),
        "fixture contents"
    );
}

#[test]
fn rejects_malformed_reference_and_categorizes_candidate_infrastructure_errors() {
    let (directory, path) = setup(CASES);
    executable(directory.path(), "reference", "printf 'not JSON'");
    call("record", &path, 2);
    let config = Config::load(&path).unwrap();
    assert!(!record::snapshot_path(&config).exists());
    executable(directory.path(), "reference", REFERENCE);
    call("record", &path, 0);
    executable(directory.path(), "candidate", "head -c 129 /dev/zero");
    call("verify", &path, 2);
    let evidence = verify::load_current(&config).unwrap();
    assert!(
        evidence
            .cases
            .iter()
            .all(|case| case.status == verify::Status::OutputLimit)
    );
}
