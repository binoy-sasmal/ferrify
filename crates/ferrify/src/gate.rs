use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use serde::Serialize;

use crate::benchmark::{self, BenchmarkEvidence};
use crate::config::{Config, Mode};
use crate::record;
use crate::verify::{self, VerifyEvidence};

pub(crate) const MIN_HOLDOUT_CASES: usize = 15;
pub(crate) const MIN_WARMUPS: usize = 3;
pub(crate) const MIN_RUNS: usize = 10;
pub(crate) const TARGET_SPEEDUP: f64 = 1.5;
pub(crate) const TARGET_RSS_REDUCTION: f64 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CheckStatus {
    Passed,
    Failed,
    Unavailable,
}

#[derive(Debug, Serialize)]
pub(crate) struct Check {
    pub id: &'static str,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Split {
    pub config_path: String,
    pub reference_sha256: String,
    pub environment: BTreeMap<String, String>,
    pub evidence: VerifyEvidence,
    pub stdout_modes: BTreeMap<String, Mode>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Assessment {
    pub release: bool,
    pub checks: Vec<Check>,
    pub public: Option<Split>,
    pub holdout: Option<Split>,
    pub benchmark: Option<BenchmarkEvidence>,
}

impl Assessment {
    pub fn exit_code(&self) -> i32 {
        if self
            .checks
            .iter()
            .any(|check| check.status == CheckStatus::Unavailable)
        {
            return 2;
        }
        i32::from(
            self.checks
                .iter()
                .any(|check| check.status == CheckStatus::Failed),
        )
    }
}

fn check(id: &'static str, success: bool, detail: impl Into<String>) -> Check {
    Check {
        id,
        status: if success {
            CheckStatus::Passed
        } else {
            CheckStatus::Failed
        },
        detail: detail.into(),
    }
}

fn unavailable(id: &'static str, detail: impl Into<String>) -> Check {
    Check {
        id,
        status: CheckStatus::Unavailable,
        detail: detail.into(),
    }
}

fn read_split(config: &Config, name: &'static str, checks: &mut Vec<Check>) -> Option<Split> {
    let result = verify::load_current(config).and_then(|evidence| {
        let snapshot = record::load_current(config)?;
        Ok(Split {
            config_path: config.path.display().to_string(),
            reference_sha256: snapshot.reference_sha256,
            environment: benchmark::environment(config),
            evidence,
            stdout_modes: config
                .cases
                .iter()
                .map(|case| (case.id.clone(), case.stdout_mode))
                .collect(),
        })
    });
    match result {
        Ok(split) => {
            let required = split
                .evidence
                .cases
                .iter()
                .filter(|case| case.required)
                .count();
            let passed = split
                .evidence
                .cases
                .iter()
                .filter(|case| case.required && case.status == verify::Status::Passed)
                .count();
            let detail = format!("{passed}/{required} required cases passed");
            let status = split.evidence.exit_code();
            checks.push(if status == 2 {
                unavailable(name, detail)
            } else {
                check(name, required > 0 && status == 0, detail)
            });
            Some(split)
        }
        Err(error) => {
            checks.push(unavailable(name, format!("{error:#}")));
            None
        }
    }
}

fn load_holdout(path: Option<&Path>, checks: &mut Vec<Check>) -> Option<Split> {
    match path.map(Config::load).transpose() {
        Ok(Some(holdout)) => read_split(&holdout, "holdout-verification", checks),
        Ok(None) => {
            checks.push(unavailable(
                "holdout-verification",
                "supply --holdout-config",
            ));
            None
        }
        Err(error) => {
            checks.push(unavailable("holdout-verification", format!("{error:#}")));
            None
        }
    }
}

fn load_benchmarks(path: Option<&Path>, checks: &mut Vec<Check>) -> Option<BenchmarkEvidence> {
    let Some(path) = path else {
        checks.push(unavailable(
            "benchmark-verification",
            "supply --benchmark-config",
        ));
        return None;
    };
    match Config::load(path).and_then(|config| benchmark::load_current(&config)) {
        Ok(evidence) => {
            let required = evidence
                .workloads
                .iter()
                .filter(|workload| workload.required)
                .count();
            let passed = evidence
                .workloads
                .iter()
                .filter(|workload| {
                    workload.required && workload.status == benchmark::Status::Passed
                })
                .count();
            let status = evidence.exit_code();
            let detail = format!("{passed}/{required} required workloads verified and measured");
            checks.push(if status == 2 {
                unavailable("benchmark-verification", detail)
            } else {
                check(
                    "benchmark-verification",
                    required > 0 && status == 0,
                    detail,
                )
            });
            Some(evidence)
        }
        Err(error) => {
            checks.push(unavailable("benchmark-verification", format!("{error:#}")));
            None
        }
    }
}

fn check_holdout(public: &Split, holdout: &Split, checks: &mut Vec<Check>) {
    let public_ids: BTreeSet<_> = public.evidence.cases.iter().map(|case| &case.id).collect();
    let required = holdout
        .evidence
        .cases
        .iter()
        .filter(|case| case.required)
        .count();
    let disjoint = holdout
        .evidence
        .cases
        .iter()
        .all(|case| !public_ids.contains(&case.id));
    checks.push(check(
        "holdout-coverage",
        required >= MIN_HOLDOUT_CASES && disjoint && public.config_path != holdout.config_path,
        format!(
            "{required} required cases (minimum {MIN_HOLDOUT_CASES}), disjoint case IDs {disjoint}"
        ),
    ));
    checks.push(check(
        "holdout-identities",
        holdout.reference_sha256 == public.reference_sha256
            && holdout.evidence.candidate_sha256 == public.evidence.candidate_sha256
            && holdout.environment == public.environment,
        "public and holdout executable identities and environments must agree",
    ));
}

fn check_benchmarks(public: Option<&Split>, evidence: &BenchmarkEvidence, checks: &mut Vec<Check>) {
    if let Some(public) = public {
        checks.push(check(
            "benchmark-identities",
            evidence.binding.reference_sha256 == public.reference_sha256
                && evidence.binding.candidate_sha256 == public.evidence.candidate_sha256
                && evidence.environment == public.environment,
            "public and benchmark executable identities and environments must agree",
        ));
    }
    checks.push(check(
        "benchmark-repetitions",
        evidence.warmups >= MIN_WARMUPS && evidence.runs >= MIN_RUNS,
        format!(
            "{} warm-ups and {} measured runs per side (minimum {MIN_WARMUPS} and {MIN_RUNS})",
            evidence.warmups, evidence.runs
        ),
    ));
    let primary = evidence.primary_workload.as_ref().and_then(|id| {
        evidence
            .workloads
            .iter()
            .find(|workload| &workload.id == id)
    });
    if let Some(workload) =
        primary.filter(|workload| workload.status == benchmark::Status::Mismatch)
    {
        checks.push(check(
            "primary-improvement",
            false,
            format!("{} output differs", workload.id),
        ));
        return;
    }
    let Some((id, (speedup, rss_reduction))) = primary.and_then(|workload| {
        workload
            .improvement()
            .map(|metrics| (&workload.id, metrics))
    }) else {
        checks.push(unavailable(
            "primary-improvement",
            "primary workload needs complete wall-time and peak RSS evidence",
        ));
        return;
    };
    checks.push(check(
        "primary-improvement",
        speedup > 1.0 && rss_reduction > 0.0,
        format!("{id} measured {speedup:.3}× speedup and {rss_reduction:.2}% peak RSS reduction"),
    ));
}

pub(crate) fn assess(
    config: &Config,
    holdout_path: Option<&Path>,
    benchmark_path: Option<&Path>,
) -> Assessment {
    let release = holdout_path.is_some() || benchmark_path.is_some();
    let mut checks = Vec::new();
    let public = read_split(config, "public-verification", &mut checks);
    let (holdout, benchmark) = if release {
        let holdout = load_holdout(holdout_path, &mut checks);
        if let (Some(public), Some(holdout)) = (&public, &holdout) {
            check_holdout(public, holdout, &mut checks);
        }
        let benchmark = load_benchmarks(benchmark_path, &mut checks);
        if let Some(evidence) = &benchmark {
            check_benchmarks(public.as_ref(), evidence, &mut checks);
        }
        (holdout, benchmark)
    } else {
        (None, None)
    };
    Assessment {
        release,
        checks,
        public,
        holdout,
        benchmark,
    }
}

pub fn gate(config: &Config, holdout: Option<&Path>, benchmark: Option<&Path>) -> Result<i32> {
    let assessment = assess(config, holdout, benchmark);
    for check in &assessment.checks {
        println!("{} {:?} — {}", check.id, check.status, check.detail);
    }
    Ok(assessment.exit_code())
}
