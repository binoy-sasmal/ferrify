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

use self::state::{Handoff, Outcome, Run, RunStatus, WorkflowConfig};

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

fn inspectable(run: &mut Run, time: u64) -> bool {
    if run.status != RunStatus::Running {
        return false;
    }
    let reason = if run.run_expired(time) {
        Some("run time budget expired")
    } else if run.active.is_none() {
        run.eligibility_blocker()
    } else {
        None
    };
    if let Some(reason) = reason {
        run.stop(RunStatus::Blocked, reason, time);
        return true;
    }
    false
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
    if inspectable(&mut run, time) {
        store.save(&run)?;
    }
    match args.operation {
        Operation::Status { .. } => json(&run)?,
        Operation::Next { .. } => json(&run.next())?,
        Operation::Claim { task, .. } => {
            run.ensure_running()?;
            evidence::revalidate(&run.workspace, &run, run.phase)?;
            let time = now()?;
            if inspectable(&mut run, time) {
                store.save(&run)?;
            }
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
            let task = run.claimed_task(&result, time)?;
            evidence::validate_artifacts(&run.workspace, &result)?;
            let validated = if result.status == Outcome::Passed {
                Some(evidence::validate(
                    &run.workspace,
                    store.path(),
                    &run,
                    task,
                    &result,
                )?)
            } else {
                None
            };
            let time = now()?;
            run.accept(result, validated, time)?;
            inspectable(&mut run, time);
            store.save(&run)?;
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
                inspectable(&mut run, time);
                store.save(&run)?;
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
