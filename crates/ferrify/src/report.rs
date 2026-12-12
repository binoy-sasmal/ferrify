use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use anyhow::Result;
use serde::Serialize;

use crate::benchmark::{BenchmarkEvidence, Side, Summary};
use crate::config::{Config, Mode};
use crate::evidence::{write_artifact, write_json};
use crate::gate::{self, Assessment, Split};
use crate::verify::Status;

#[derive(Serialize)]
struct Performance<'a> {
    id: &'a str,
    reference: Option<Summary>,
    candidate: Option<Summary>,
    speedup: Option<f64>,
    rss_reduction_percent: Option<f64>,
}

#[derive(Serialize)]
struct Report<'a> {
    schema_version: u32,
    exit_code: i32,
    assessment: &'a Assessment,
    workloads: Vec<Performance<'a>>,
    speedup_target: f64,
    rss_reduction_target_percent: f64,
}

fn show_split(markdown: &mut String, title: &str, split: Option<&Split>) -> Result<()> {
    writeln!(markdown, "## {title}\n")?;
    let Some(split) = split else {
        writeln!(markdown, "No current evidence supplied.\n")?;
        return Ok(());
    };
    let total = split.evidence.cases.len();
    let exact = split
        .stdout_modes
        .values()
        .filter(|mode| **mode == Mode::Exact)
        .count();
    let count = |status| {
        split
            .evidence
            .cases
            .iter()
            .filter(|case| case.status == status)
            .count()
    };
    let infra = split
        .evidence
        .cases
        .iter()
        .filter(|case| case.status.is_infrastructure() && case.status != Status::Unsupported)
        .count();
    writeln!(
        markdown,
        "{} passed, {} mismatched, {} skipped, {} unsupported, and {infra} infrastructure errors across {total} cases. Stdout uses {exact} exact and {} structural JSON comparisons.\n",
        count(Status::Passed),
        count(Status::Mismatch),
        count(Status::Skipped),
        count(Status::Unsupported),
        total - exact
    )?;
    for case in split
        .evidence
        .cases
        .iter()
        .filter(|case| case.status != Status::Passed)
    {
        writeln!(
            markdown,
            "- `{}` {:?}{}",
            case.id,
            case.status,
            case.detail
                .as_ref()
                .map_or_else(String::new, |detail| format!(" — {detail}"))
        )?;
        for difference in &case.differences {
            writeln!(markdown, "  - `{}` {}", difference.field, difference.detail)?;
        }
    }
    writeln!(
        markdown,
        "Reference identity `{}`. Candidate identity `{}`. Snapshot `{}`.\n",
        split.reference_sha256, split.evidence.candidate_sha256, split.evidence.snapshot_sha256
    )?;
    Ok(())
}

fn show_benchmarks(
    markdown: &mut String,
    evidence: &BenchmarkEvidence,
    workloads: &[Performance<'_>],
) -> Result<()> {
    let host = &evidence.host;
    let package_version = host
        .time_package_version
        .as_deref()
        .unwrap_or("unavailable");
    writeln!(markdown, "## Benchmarks\n\n{}\n", evidence.protocol)?;
    writeln!(
        markdown,
        "{} warm-ups and {} measured runs per side and workload. Equal-work preflight compares full stdout, stderr, and exit status.\n",
        evidence.warmups, evidence.runs
    )?;
    writeln!(
        markdown,
        "Host `{}`, kernel `{}`, CPU `{}` with {} logical CPUs and {} KiB visible memory. GNU time `{}` with package version `{package_version}`. Measured at Unix timestamp `{}`.\n",
        host.os.as_deref().unwrap_or("unavailable"),
        host.kernel,
        host.cpu.as_deref().unwrap_or("unavailable"),
        host.logical_cpus,
        host.memory_kib
            .map_or_else(|| "unavailable".into(), |value| value.to_string()),
        host.time_version,
        host.timestamp_unix_seconds
    )?;
    writeln!(
        markdown,
        "| Workload | Side | Samples | Wall median ms | Wall range ms | Peak RSS median KiB | Peak RSS max KiB |"
    )?;
    writeln!(markdown, "| --- | --- | ---: | ---: | ---: | ---: | ---: |")?;
    for workload in workloads {
        for (side, summary) in [
            ("Reference", &workload.reference),
            ("Candidate", &workload.candidate),
        ] {
            if let Some(summary) = summary {
                writeln!(
                    markdown,
                    "| `{}` | {side} | {} | {:.3} | {:.3}–{:.3} | {:.0} | {} |",
                    workload.id,
                    summary.samples,
                    summary.wall_median_ms,
                    summary.wall_min_ms,
                    summary.wall_max_ms,
                    summary.rss_median_kib,
                    summary.rss_max_kib
                )?;
            } else {
                writeln!(
                    markdown,
                    "| `{}` | {side} | — | — | — | — | — |",
                    workload.id
                )?;
            }
        }
    }
    writeln!(markdown)?;
    for (workload, performance) in evidence.workloads.iter().zip(workloads) {
        match (performance.speedup, performance.rss_reduction_percent) {
            (Some(speedup), Some(reduction)) => writeln!(
                markdown,
                "- `{}` measured {speedup:.3}× speedup and {reduction:.2}% peak RSS reduction.",
                workload.id
            )?,
            _ => writeln!(
                markdown,
                "- `{}` {:?}{}",
                workload.id,
                workload.status,
                workload
                    .detail
                    .as_ref()
                    .map_or_else(String::new, |detail| format!(" — {detail}"))
            )?,
        }
    }
    if let Some(primary) = &evidence.primary_workload {
        let results = workloads.iter().find(|workload| workload.id == primary);
        let speed_target = results
            .and_then(|m| m.speedup)
            .map(|ratio| ratio >= gate::TARGET_SPEEDUP);
        let rss_target = results
            .and_then(|m| m.rss_reduction_percent)
            .map(|value| value >= gate::TARGET_RSS_REDUCTION);
        let label = |met| match met {
            Some(true) => "met",
            Some(false) => "unmet",
            None => "unmeasured",
        };
        writeln!(
            markdown,
            "\nPrimary workload `{primary}`. The {:.1}× time target was {}. The {:.0}% peak RSS target was {}.\n",
            gate::TARGET_SPEEDUP,
            label(speed_target),
            gate::TARGET_RSS_REDUCTION,
            label(rss_target)
        )?;
    }
    writeln!(
        markdown,
        "Raw samples, workload and output hashes, and invocation arguments are in the JSON report and the original `benchmarks.json`.\n"
    )?;
    Ok(())
}

pub fn report(config: &Config, holdout: Option<&Path>, benchmark: Option<&Path>) -> Result<i32> {
    let assessment = gate::assess(config, holdout, benchmark);
    let workloads = assessment
        .benchmark
        .iter()
        .flat_map(|evidence| &evidence.workloads)
        .map(|workload| {
            let improvement = workload.improvement();
            Performance {
                id: &workload.id,
                reference: workload.summary(Side::Reference),
                candidate: workload.summary(Side::Candidate),
                speedup: improvement.map(|(speedup, _)| speedup),
                rss_reduction_percent: improvement.map(|(_, reduction)| reduction),
            }
        })
        .collect();
    let model = Report {
        schema_version: 1,
        exit_code: assessment.exit_code(),
        assessment: &assessment,
        workloads,
        speedup_target: gate::TARGET_SPEEDUP,
        rss_reduction_target_percent: gate::TARGET_RSS_REDUCTION,
    };
    let kind = if assessment.release {
        "Release evidence"
    } else {
        "Verification evidence"
    };
    let mut markdown = format!(
        "# Ferrify {kind}\n\nGate exit status `{}`.\n\n",
        model.exit_code
    );
    for check in &assessment.checks {
        writeln!(
            markdown,
            "- `{}` {:?} — {}",
            check.id, check.status, check.detail
        )?;
    }
    writeln!(markdown)?;
    show_split(
        &mut markdown,
        "Public verification",
        assessment.public.as_ref(),
    )?;
    if assessment.release {
        show_split(
            &mut markdown,
            "Holdout verification",
            assessment.holdout.as_ref(),
        )?;
    }
    if let Some(evidence) = &assessment.benchmark {
        show_benchmarks(&mut markdown, evidence, &model.workloads)?;
    }
    writeln!(
        markdown,
        "## Limits\n\nThese observations cover the supplied cases and workload inputs. Filesystem effects are outside the comparison. Holdout independence and excluded features are documented in the migration contract and evaluator log. Warm-cache results depend on the host and include process startup.\n"
    )?;
    let markdown_path = config.results_dir.join("report.md");
    write_artifact(&markdown_path, true, |file| {
        Ok(file.write_all(markdown.as_bytes())?)
    })?;
    let json_path = config.results_dir.join("report.json");
    write_json(&json_path, &model, true)?;
    println!(
        "Reports {} and {}",
        markdown_path.display(),
        json_path.display()
    );
    Ok(model.exit_code)
}
