//! Host-mediated migration policy. The controller does not execute AI agents.

mod evidence;
mod policy;
mod state;
mod store;

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand};
use serde::Serialize;

use self::state::{Facts, Handoff, Outcome, Phase, Run, RunStatus, WorkflowConfig};
use self::store::Store;

#[derive(Args)]
pub struct WorkflowArgs {
    #[command(subcommand)]
    operation: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Create a new migration run using the workflow TOML passed to --config
    Init {
        #[arg(long)]
        run: PathBuf,
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },
    /// Compute the commitment for a sealed holdout's Ferrify TOML and fixtures
    Fingerprint {
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },
    /// Inspect run status and its active claim
    Status {
        #[arg(long)]
        run: PathBuf,
    },
    /// Inspect the eligible task
    Next {
        #[arg(long)]
        run: PathBuf,
    },
    /// Atomically claim the eligible task for native host delegation
    Claim {
        #[arg(long)]
        run: PathBuf,
        #[arg(long)]
        task: String,
    },
    /// Validate and apply a native worker's handoff
    Submit {
        #[arg(long)]
        run: PathBuf,
        #[arg(long)]
        result: PathBuf,
    },
    /// Export the authoritative history as JSON Lines
    History {
        #[arg(long)]
        run: PathBuf,
    },
    /// Reopen a checkpoint or explicitly abandon an interrupted claim
    Resume {
        #[arg(long)]
        run: PathBuf,
        #[arg(long)]
        abandon: Option<String>,
    },
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn json(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string(value)?);
    Ok(())
}

pub(super) fn relative_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

pub(super) fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

pub(super) fn contained_file(root: &Path, path: &Path) -> Result<PathBuf> {
    ensure!(
        relative_path(path),
        "expected a contained relative path: {}",
        path.display()
    );
    let path = root.join(path);
    ensure!(
        path.canonicalize()? == path && path.is_file(),
        "not a contained regular file: {}",
        path.display()
    );
    Ok(path)
}

fn workspace(path: &Path) -> Result<PathBuf> {
    let resolved = path.canonicalize().context("resolve workspace")?;
    ensure!(resolved.is_dir(), "workspace must be a directory");
    Ok(resolved)
}

fn persist_blocker(store: &Store, run: &mut Run, time: u64, check_holdout: bool) -> Result<bool> {
    if run.status != RunStatus::Running {
        return Ok(false);
    }
    let reason = if run.run_expired(time) {
        Some("run time budget expired")
    } else if check_holdout
        && run.phase == Phase::Review
        && evidence::holdout_started(store.path()).try_exists()?
    {
        Some("holdout evaluation was interrupted; preserve first-pass evidence")
    } else if run.active.is_none() {
        run.eligibility_blocker()
    } else {
        None
    };
    if let Some(reason) = reason {
        run.stop(RunStatus::Blocked, reason, time);
        store.save(run)?;
        return Ok(true);
    }
    Ok(false)
}

fn finish_submission(
    store: &Store,
    run: &mut Run,
    result: Handoff,
    validated: Result<Option<Facts>>,
    time: u64,
) -> Result<()> {
    let interrupted = validated.is_err() || run.task_expired(time);
    if persist_blocker(store, run, time, interrupted)? {
        return Ok(());
    }
    run.accept(result, validated?, time)?;
    if !persist_blocker(store, run, time, false)? {
        store.save(run)?;
    }
    Ok(())
}

pub fn command(args: WorkflowArgs, config_path: &Path) -> Result<i32> {
    match args.operation {
        Operation::Init {
            run,
            workspace: base,
        } => {
            let base = workspace(&base)?;
            let config: WorkflowConfig = toml::from_str(&fs::read_to_string(config_path)?)?;
            config.validate()?;
            evidence::preflight(&base, &config)?;
            let run = store::init(&run, Run::new(config, base, now()?))?;
            json(&run)?;
            return Ok(0);
        }
        Operation::Fingerprint { workspace: base } => {
            json(&evidence::holdout_commitment(
                &workspace(&base)?,
                config_path,
            )?)?;
            return Ok(0);
        }
        _ => {}
    }

    let path = match &args.operation {
        Operation::Status { run }
        | Operation::Next { run }
        | Operation::Claim { run, .. }
        | Operation::Submit { run, .. }
        | Operation::History { run }
        | Operation::Resume { run, .. } => run,
        _ => unreachable!(),
    };
    let (store, mut run) = store::open(path)?;
    let time = now()?;
    persist_blocker(&store, &mut run, time, true)?;
    match args.operation {
        Operation::Status { .. } => json(&run)?,
        Operation::Next { .. } => json(&run.next())?,
        Operation::Claim { task, .. } => {
            run.ensure_running()?;
            evidence::revalidate(&run.workspace, &run, run.phase)?;
            let time = now()?;
            persist_blocker(&store, &mut run, time, false)?;
            let task = run.reserve(&task, time)?;
            store.save(&run)?;
            json(&task)?;
        }
        Operation::Submit { result, .. } => {
            let result_path = contained_file(&run.workspace, &result)?;
            ensure!(
                result_path.metadata()?.len() <= 256 * 1024,
                "handoff exceeds 256 KiB"
            );
            let result: Handoff = serde_json::from_slice(&fs::read(result_path)?)?;
            run.claimed_task(&result, time)?;
            let artifacts = evidence::validate_artifacts(&run.workspace, &result);
            let time = now()?;
            if persist_blocker(&store, &mut run, time, false)? {
                json(&run)?;
                return Ok(1);
            }
            artifacts?;
            let task = run.claimed_task(&result, time)?;
            let validated = if result.status == Outcome::Passed {
                evidence::validate(&run.workspace, store.path(), &run, task, &result).map(Some)
            } else {
                Ok(None)
            };
            finish_submission(&store, &mut run, result, validated, now()?)?;
            json(&run)?;
        }
        Operation::History { .. } => {
            for event in &run.history {
                json(event)?;
            }
        }
        Operation::Resume { abandon, .. } => {
            run.ensure_running()?;
            if let Some(reason) = abandon {
                run.abandon(reason, time)?;
                if !persist_blocker(&store, &mut run, time, false)? {
                    store.save(&run)?;
                }
            }
            if run.status == RunStatus::Running {
                evidence::revalidate(&run.workspace, &run, run.phase)?;
            }
            json(&run)?;
        }
        _ => unreachable!(),
    }
    Ok(i32::from(matches!(
        run.status,
        RunStatus::Failed | RunStatus::Blocked
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checkpoint() -> (tempfile::TempDir, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().canonicalize().unwrap();
        let path = workspace.join("run");
        let config = toml::from_str(
            r#"
schema_version = 1
run_id = "deadline"
host = "codex"
source_revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
public_config = "public.toml"
benchmark_config = "bench.toml"
minimum_speedup = 1.5
minimum_rss_reduction_pct = 25.0
run_timeout_secs = 100
task_timeout_secs = 10
"#,
        )
        .unwrap();
        store::init(&path, Run::new(config, workspace, 100)).unwrap();
        (directory, path)
    }

    #[test]
    fn validation_finishing_at_the_run_deadline_persists_blocked_without_acceptance() {
        let (_directory, path) = checkpoint();
        let (store, mut run) = store::open(&path).unwrap();
        let task = run.reserve("analyze-001", 195).unwrap();
        store.save(&run).unwrap();
        let result = Handoff {
            schema_version: task.schema_version,
            run_id: task.run_id,
            task_id: task.task_id,
            attempt: task.attempt,
            role: task.role,
            contract_id: task.contract_id,
            candidate_id: task.candidate_id,
            status: Outcome::Passed,
            summary: "validation finished after its run budget".into(),
            evidence: vec![],
            execution_id: None,
        };
        finish_submission(
            &store,
            &mut run,
            result,
            Ok(Some(Facts {
                passed: true,
                ..Facts::default()
            })),
            200,
        )
        .unwrap();
        drop(store);
        let (_store, persisted) = store::open(&path).unwrap();
        assert_eq!(persisted.status, RunStatus::Blocked);
        assert_eq!(
            persisted.terminal_reason.as_deref(),
            Some("run time budget expired")
        );
        assert!(persisted.active.is_some());
        assert!(
            !persisted
                .history
                .iter()
                .any(|entry| matches!(entry.kind, state::EventKind::Submitted { .. }))
        );
    }

    #[test]
    fn reopening_an_interrupted_holdout_preserves_its_marker_and_blocks_replay() {
        let (_directory, path) = checkpoint();
        let (store, mut run) = store::open(&path).unwrap();
        run.phase = Phase::Review;
        store.save(&run).unwrap();
        let marker = evidence::holdout_started(store.path());
        fs::write(&marker, b"first pass started").unwrap();
        assert!(persist_blocker(&store, &mut run, 110, true).unwrap());
        drop(store);
        let (_store, persisted) = store::open(&path).unwrap();
        assert_eq!(persisted.status, RunStatus::Blocked);
        assert_eq!(fs::read(marker).unwrap(), b"first pass started");
        assert!(
            persisted
                .terminal_reason
                .unwrap()
                .contains("holdout evaluation was interrupted")
        );
    }
}
