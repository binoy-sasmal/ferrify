use std::collections::BTreeSet;
use std::fs::File;
use std::io;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::contained_file;
use super::state::{Artifact, EventKind, Facts, Handoff, Phase, Run, Task, WorkflowConfig};
use crate::config::Config;
use crate::provenance::{config_sha256, digest, hash_file, identity_sha256, require_executable};
use crate::{benchmark, compare, gate, record, verify};

fn load(root: &Path, path: &Path) -> Result<Config> {
    let config = Config::load(&contained_file(root, path)?)?;
    ensure!(
        config.fixtures_dir.starts_with(root) && config.results_dir.starts_with(root),
        "workflow fixtures and results must stay in the workspace"
    );
    Ok(config)
}

pub(super) fn holdout_commitment(root: &Path, path: &Path) -> Result<String> {
    config_sha256(&load(root, path)?)
}

fn holdout(
    root: &Path,
    config: &WorkflowConfig,
    public: &Config,
    bench: &Config,
) -> Result<Config> {
    let path = config
        .holdout_config
        .as_deref()
        .context("missing independent holdout")?;
    let holdout = load(root, path)?;
    ensure!(
        Some(config_sha256(&holdout)?) == config.holdout_commitment,
        "holdout commitment changed"
    );
    ensure!(
        holdout.cases.iter().filter(|case| case.required).count() >= gate::MIN_HOLDOUT_CASES,
        "too few required holdout cases"
    );
    ensure!(
        holdout.fixtures_dir != public.fixtures_dir
            && holdout.results_dir != public.results_dir
            && holdout.results_dir != bench.results_dir,
        "holdout needs distinct fixtures and results directories"
    );
    ensure!(
        holdout
            .cases
            .iter()
            .all(|case| !public.cases.iter().any(|public| public.id == case.id)),
        "holdout case IDs overlap public cases"
    );
    Ok(holdout)
}

pub(super) fn preflight(root: &Path, config: &WorkflowConfig) -> Result<()> {
    let public = load(root, &config.public_config)?;
    let bench = load(root, &config.benchmark_config)?;
    ensure!(
        public.cases.iter().any(|case| case.required),
        "public config has no required cases"
    );
    ensure!(
        bench.primary_workload.is_some(),
        "benchmark config needs a required primary_workload"
    );
    ensure!(
        public.results_dir != bench.results_dir,
        "workflow configs need distinct results directories"
    );
    if let Some(path) = &config.holdout_config
        && root.join(path).try_exists()?
    {
        holdout(root, config, &public, &bench)?;
    }
    Ok(())
}

fn candidate(config: &Config) -> Result<String> {
    require_executable(Path::new(&config.candidate_argv[0]))?;
    identity_sha256(&config.candidate_argv, &config.candidate_inputs)
}

fn contract(run: &Run, public: &Config, bench: &Config) -> Result<String> {
    let original = record::load_current(public)?;
    let reference = identity_sha256(&bench.reference_argv, &bench.reference_inputs)?;
    ensure!(
        original.reference_sha256 == reference && public.environment == bench.environment,
        "public and benchmark reference identities or environments differ"
    );
    digest(&(
        &run.config.source_revision,
        &run.config.holdout_commitment,
        config_sha256(public)?,
        config_sha256(bench)?,
        digest(&original)?,
        reference,
    ))
}

pub(super) fn revalidate(root: &Path, run: &Run, phase: Phase) -> Result<()> {
    if let Some(frozen) = &run.contract_id {
        let public = load(root, &run.config.public_config)?;
        let bench = load(root, &run.config.benchmark_config)?;
        ensure!(
            &contract(run, &public, &bench)? == frozen,
            "frozen contract is stale"
        );
        if let Some(id) = &run.candidate_id
            && (!matches!(phase, Phase::Repair | Phase::Optimize)
                || (phase == Phase::Optimize && run.attempts == 0))
        {
            ensure!(
                &candidate(&public)? == id && &candidate(&bench)? == id,
                "candidate identity is stale"
            );
        }
    }
    if phase == Phase::Optimize {
        ensure!(
            run.verified_candidate_id.is_some() && run.verified_candidate_id == run.candidate_id,
            "optimization requires a public pass"
        );
    }
    Ok(())
}

pub(super) fn validate_artifacts(root: &Path, handoff: &Handoff) -> Result<()> {
    let mut seen = BTreeSet::new();
    for artifact in &handoff.evidence {
        ensure!(seen.insert(&artifact.path), "duplicate evidence path");
        ensure!(
            hash_file(&contained_file(root, &artifact.path)?)? == artifact.sha256,
            "handoff evidence hash mismatch: {}",
            artifact.path.display()
        );
    }
    Ok(())
}

fn named_artifact(root: &Path, handoff: &Handoff, name: &str) -> Result<std::path::PathBuf> {
    let mut matching = handoff
        .evidence
        .iter()
        .filter(|artifact| artifact.path.file_name().is_some_and(|part| part == name));
    let artifact = matching
        .next()
        .with_context(|| format!("missing {name} artifact"))?;
    ensure!(matching.next().is_none(), "ambiguous {name} artifact");
    let path = contained_file(root, &artifact.path)?;
    ensure!(
        path.metadata()?.len() <= 256 * 1024,
        "{name} exceeds 256 KiB"
    );
    Ok(path)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Analysis {
    source_revision: String,
    scope: String,
    license: String,
    plan: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    candidate_id: String,
    findings: Vec<Finding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    severity: Severity,
    resolved: bool,
    detail: String,
}

fn record_check(public: &Config, mut scratch: Config) -> Result<()> {
    let sealed = record::load_current(public)?;
    let staging = tempfile::tempdir()?;
    scratch.results_dir = staging.path().to_path_buf();
    record::record(&scratch)?;
    let replay = record::load_current(&scratch)?;
    for ((expected, actual), case) in sealed
        .cases
        .iter()
        .zip(replay.cases.iter())
        .zip(public.cases.iter())
    {
        ensure!(
            compare::compare(&expected.observation, &actual.observation, case.stdout_mode)
                .is_empty(),
            "frozen reference differs in {}",
            case.id
        );
    }
    Ok(())
}

fn receipt_path(run_dir: &Path, task: &Task, name: &str) -> std::path::PathBuf {
    run_dir.join(format!("{}-a{}-{name}", task.task_id, task.attempt))
}

pub(super) fn holdout_started(run_dir: &Path) -> std::path::PathBuf {
    run_dir.join("holdout-started.json")
}

fn archive(root: &Path, run_dir: &Path, task: &Task, path: &Path) -> Result<Artifact> {
    let name = path
        .file_name()
        .and_then(|part| part.to_str())
        .context("evidence file name")?;
    let destination = receipt_path(run_dir, task, name);
    crate::evidence::write_artifact(&destination, false, |file| {
        io::copy(&mut File::open(path)?, file)?;
        Ok(())
    })?;
    Ok(Artifact {
        path: destination.strip_prefix(root)?.to_path_buf(),
        sha256: hash_file(&destination)?,
    })
}

fn apply_verification(config: &Config, facts: &mut Facts) -> Result<()> {
    let result = verify::verify(config)?;
    facts.passed = result.exit_code() == 0;
    facts.counterexamples = result
        .cases
        .iter()
        .filter(|case| case.required && case.status != verify::Status::Passed)
        .map(|case| case.id.clone())
        .collect();
    Ok(())
}

pub(super) fn validate(
    root: &Path,
    run_dir: &Path,
    run: &Run,
    task: &Task,
    result: &Handoff,
) -> Result<Facts> {
    let mut facts = Facts {
        passed: true,
        ..Facts::default()
    };
    if task.phase == Phase::Analyze {
        let analysis: Analysis =
            crate::evidence::read_json(&named_artifact(root, result, "analysis.json")?)?;
        ensure!(
            analysis.source_revision == run.config.source_revision,
            "analysis describes another source revision"
        );
        ensure!(
            [analysis.scope, analysis.license, analysis.plan]
                .iter()
                .all(|item| !item.trim().is_empty()),
            "analysis needs scope, license and plan"
        );
        return Ok(facts);
    }
    let public = load(root, &run.config.public_config)?;
    let bench = load(root, &run.config.benchmark_config)?;
    if task.phase == Phase::Prepare {
        if !record::snapshot_path(&public).exists() {
            record::record(&public)?;
        }
        record_check(&public, load(root, &run.config.public_config)?)?;
        facts.contract_id = Some(contract(run, &public, &bench)?);
        facts.controller_evidence.push(archive(
            root,
            run_dir,
            task,
            &record::snapshot_path(&public),
        )?);
        return Ok(facts);
    }

    let frozen = contract(run, &public, &bench)?;
    ensure!(
        Some(&frozen) == run.contract_id.as_ref(),
        "frozen contract is stale"
    );
    facts.contract_id = Some(frozen);
    let id = candidate(&public)?;
    ensure!(
        candidate(&bench)? == id,
        "public and benchmark candidate identities differ"
    );
    facts.candidate_id = Some(id.clone());
    if !matches!(
        task.phase,
        Phase::Implement | Phase::Repair | Phase::Optimize
    ) {
        ensure!(
            run.candidate_id.as_ref() == Some(&id),
            "candidate identity changed since claim"
        );
    }

    match task.phase {
        Phase::Implement | Phase::Repair | Phase::Optimize => {
            ensure!(
                !result.evidence.is_empty(),
                "candidate handoff needs a build or change artifact"
            );
        }
        Phase::Verify | Phase::Reverify => {
            apply_verification(&public, &mut facts)?;
            facts.controller_evidence.push(archive(
                root,
                run_dir,
                task,
                &verify::verification_path(&public),
            )?);
        }
        Phase::Baseline | Phase::Benchmark => {
            ensure!(
                verify::load_current(&public)?.exit_code() == 0,
                "fresh public evidence must pass before timing"
            );
            let status = benchmark::run_bench(&bench, gate::MIN_WARMUPS, gate::MIN_RUNS, false)?;
            let evidence = benchmark::load_current(&bench)?;
            facts.passed = status == 0;
            if task.phase == Phase::Benchmark {
                let metrics = evidence
                    .workloads
                    .iter()
                    .find(|workload| Some(&workload.id) == evidence.primary_workload.as_ref())
                    .and_then(|workload| workload.improvement());
                facts.passed &= metrics.is_some_and(|(speedup, rss)| {
                    speedup >= run.config.minimum_speedup
                        && rss >= run.config.minimum_rss_reduction_pct
                });
            }
            if !facts.passed {
                facts
                    .counterexamples
                    .push("benchmark output or performance gate failed".into());
            }
            facts.controller_evidence.push(archive(
                root,
                run_dir,
                task,
                &benchmark::evidence_path(&bench),
            )?);
        }
        Phase::Review => {
            let review: Review =
                crate::evidence::read_json(&named_artifact(root, result, "review.json")?)?;
            ensure!(
                review.candidate_id == id,
                "review concerns another candidate"
            );
            ensure!(
                review
                    .findings
                    .iter()
                    .all(|item| !item.detail.trim().is_empty()),
                "review finding has no detail"
            );
            let holdout = holdout(root, &run.config, &public, &bench)?;
            ensure!(
                !verify::verification_path(&holdout).try_exists()?,
                "holdout verification already exists; preserve the first pass and stop this review"
            );
            ensure!(
                candidate(&holdout)? == id,
                "holdout candidate differs from the frozen candidate"
            );
            if !record::snapshot_path(&holdout).exists() {
                record::record(&holdout)?;
            }
            record_check(
                &holdout,
                load(
                    root,
                    run.config
                        .holdout_config
                        .as_deref()
                        .context("missing holdout")?,
                )?,
            )?;
            crate::evidence::write_json(&holdout_started(run_dir), task, false)
                .context("holdout already started; preserve first-pass evidence")?;
            apply_verification(&holdout, &mut facts)?;
            facts.passed &= review.findings.iter().all(|item| {
                item.resolved || !matches!(item.severity, Severity::High | Severity::Critical)
            });
            facts.controller_evidence.push(archive(
                root,
                run_dir,
                task,
                &verify::verification_path(&holdout),
            )?);
        }
        Phase::Finalize => {
            let holdout = holdout(root, &run.config, &public, &bench)?;
            for (phase, path) in [
                (Phase::Reverify, verify::verification_path(&public)),
                (Phase::Benchmark, benchmark::evidence_path(&bench)),
                (Phase::Review, verify::verification_path(&holdout)),
            ] {
                let (handoff, evidence) = run
                    .history
                    .iter()
                    .rev()
                    .find_map(|event| match &event.kind {
                        EventKind::Submitted {
                            phase: submitted,
                            result,
                            validated: Some(checked),
                            ..
                        } if *submitted == phase && checked.passed => checked
                            .controller_evidence
                            .first()
                            .map(|evidence| (result, evidence)),
                        _ => None,
                    })
                    .with_context(|| format!("missing controller evidence from {phase:?}"))?;
                if phase == Phase::Review {
                    validate_artifacts(root, handoff)?;
                }
                ensure!(
                    hash_file(&path)? == evidence.sha256,
                    "controller evidence changed since {phase:?}"
                );
                ensure!(
                    hash_file(&contained_file(root, &evidence.path)?)? == evidence.sha256,
                    "controller receipt changed since {phase:?}"
                );
            }
            let assessment = gate::assess(&public, Some(&holdout.path), Some(&bench.path));
            facts.passed = assessment.exit_code() == 0;
            facts.counterexamples = assessment
                .checks
                .iter()
                .filter(|check| check.status != gate::CheckStatus::Passed)
                .map(|check| check.id.to_owned())
                .collect();
            let path = receipt_path(run_dir, task, "final-gate.json");
            crate::evidence::write_json(&path, &assessment, false)?;
            facts.controller_evidence.push(Artifact {
                path: path.strip_prefix(root)?.to_path_buf(),
                sha256: hash_file(&path)?,
            });
        }
        Phase::Analyze | Phase::Prepare => unreachable!(),
    }
    Ok(facts)
}
