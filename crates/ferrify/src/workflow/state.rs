use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{relative_path, valid_digest};

pub(super) const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Host {
    Codex,
    ClaudeCode,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WorkflowConfig {
    pub schema_version: u32,
    pub run_id: String,
    pub host: Host,
    pub host_version: Option<String>,
    pub model: Option<String>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    pub source_revision: String,
    pub public_config: PathBuf,
    pub benchmark_config: PathBuf,
    pub holdout_config: Option<PathBuf>,
    pub holdout_commitment: Option<String>,
    pub minimum_speedup: f64,
    pub minimum_rss_reduction_pct: f64,
    #[serde(default = "default_repairs")]
    pub max_repairs: u32,
    #[serde(default = "default_optimisations")]
    pub max_optimisations: u32,
    #[serde(default = "default_run_timeout")]
    pub run_timeout_secs: u64,
    #[serde(default = "default_task_timeout")]
    pub task_timeout_secs: u64,
}

const fn default_repairs() -> u32 {
    3
}

const fn default_optimisations() -> u32 {
    2
}

const fn default_run_timeout() -> u64 {
    14_400
}

const fn default_task_timeout() -> u64 {
    3_600
}

impl WorkflowConfig {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == VERSION,
            "unsupported workflow config version"
        );
        ensure!(
            !self.run_id.is_empty()
                && self.run_id.len() <= 80
                && self
                    .run_id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')),
            "run_id must contain 1–80 letters, digits, hyphens or underscores"
        );
        ensure!(
            self.source_revision.len() == 40
                && self
                    .source_revision
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')),
            "source_revision must be a full lowercase Git SHA"
        );
        ensure!(
            relative_path(&self.public_config),
            "public_config must be workspace-relative"
        );
        ensure!(
            relative_path(&self.benchmark_config),
            "benchmark_config must be workspace-relative"
        );
        if let Some(path) = &self.holdout_config {
            ensure!(
                relative_path(path),
                "holdout_config must be workspace-relative"
            );
        }
        ensure!(
            self.holdout_config.is_some() == self.holdout_commitment.is_some(),
            "holdout_config and holdout_commitment must be supplied together"
        );
        if let Some(commitment) = &self.holdout_commitment {
            ensure!(
                valid_digest(commitment),
                "holdout_commitment must be a lowercase SHA-256"
            );
        }
        ensure!(
            self.minimum_speedup.is_finite() && self.minimum_speedup > 1.0,
            "minimum_speedup must be finite and greater than 1"
        );
        ensure!(
            self.minimum_rss_reduction_pct > 0.0 && self.minimum_rss_reduction_pct < 100.0,
            "minimum_rss_reduction_pct must be between 0 and 100"
        );
        ensure!(self.max_repairs <= 100, "max_repairs exceeds 100");
        ensure!(
            (1..=100).contains(&self.max_optimisations),
            "max_optimisations must be between 1 and 100"
        );
        ensure!(
            self.task_timeout_secs > 0 && self.task_timeout_secs <= self.run_timeout_secs,
            "task_timeout_secs must be positive and no longer than run_timeout_secs"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Role {
    Orchestrator,
    Analyst,
    TestDesigner,
    Migrator,
    Verifier,
    Optimizer,
    Reviewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Phase {
    Analyze,
    Prepare,
    Implement,
    Verify,
    Repair,
    Baseline,
    Optimize,
    Reverify,
    Benchmark,
    Review,
    Finalize,
}

impl Phase {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Analyze => "analyze",
            Self::Prepare => "prepare",
            Self::Implement => "implement",
            Self::Verify => "verify",
            Self::Repair => "repair",
            Self::Baseline => "baseline",
            Self::Optimize => "optimize",
            Self::Reverify => "reverify",
            Self::Benchmark => "benchmark",
            Self::Review => "review",
            Self::Finalize => "finalize",
        }
    }

    fn role(self) -> Role {
        match self {
            Self::Analyze => Role::Analyst,
            Self::Prepare => Role::TestDesigner,
            Self::Implement | Self::Repair => Role::Migrator,
            Self::Verify | Self::Baseline | Self::Reverify | Self::Benchmark => Role::Verifier,
            Self::Optimize => Role::Optimizer,
            Self::Review => Role::Reviewer,
            Self::Finalize => Role::Orchestrator,
        }
    }

    fn instructions(self) -> &'static str {
        match self {
            Self::Analyze => {
                "Inspect the pinned CLI. Submit a scope, licence and implementation plan."
            }
            Self::Prepare => {
                "Record stable reference behavior and submit the public contract and workload manifest."
            }
            Self::Implement => "Write and build the native candidate in its assigned worktree.",
            Self::Verify => {
                "Run public verification for the current candidate and record any counterexamples."
            }
            Self::Repair => {
                "Repair the native candidate using the public counterexamples, then rebuild it."
            }
            Self::Baseline => {
                "Measure the reference and the initial verified candidate on the frozen workloads."
            }
            Self::Optimize => "Profile the verified candidate, document changes and rebuild it.",
            Self::Reverify => "Verify the optimized candidate and record any regressions.",
            Self::Benchmark => {
                "Measure the reverified candidate and the reference on the frozen workloads."
            }
            Self::Review => {
                "Evaluate the frozen candidate against the committed holdout and report review findings."
            }
            Self::Finalize => "Confirm the current candidate passes the deterministic final gate.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Outcome {
    Passed,
    Failed,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum RunStatus {
    Running,
    Complete,
    Failed,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Task {
    pub schema_version: u32,
    pub run_id: String,
    pub task_id: String,
    pub attempt: u32,
    pub role: Role,
    pub phase: Phase,
    pub contract_id: Option<String>,
    pub candidate_id: Option<String>,
    pub source_revision: String,
    pub workspace: PathBuf,
    pub inputs: Vec<PathBuf>,
    pub instructions: String,
    pub counterexamples: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Artifact {
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Handoff {
    pub schema_version: u32,
    pub run_id: String,
    pub task_id: String,
    pub attempt: u32,
    pub role: Role,
    pub contract_id: Option<String>,
    pub candidate_id: Option<String>,
    pub status: Outcome,
    pub summary: String,
    #[serde(default)]
    pub evidence: Vec<Artifact>,
    pub execution_id: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Facts {
    pub contract_id: Option<String>,
    pub candidate_id: Option<String>,
    pub passed: bool,
    pub counterexamples: Vec<String>,
    pub controller_evidence: Vec<Artifact>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Claim {
    pub task: Task,
    pub claimed_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub(super) enum EventKind {
    Initialized,
    Claimed {
        task: Task,
    },
    Submitted {
        phase: Phase,
        result: Handoff,
        validated: Option<Facts>,
        next_phase: Phase,
        status: RunStatus,
    },
    Abandoned {
        task_id: String,
        attempt: u32,
        reason: String,
    },
    Stopped {
        reason: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Event {
    pub at_unix_secs: u64,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Run {
    pub config: WorkflowConfig,
    pub workspace: PathBuf,
    pub started_at: u64,
    pub phase: Phase,
    pub status: RunStatus,
    pub terminal_reason: Option<String>,
    pub contract_id: Option<String>,
    pub candidate_id: Option<String>,
    pub verified_candidate_id: Option<String>,
    pub frozen_candidate_id: Option<String>,
    pub repairs: u32,
    pub optimisations: u32,
    pub counterexamples: Vec<String>,
    pub active: Option<Claim>,
    pub history: Vec<Event>,
    pub ordinal: u32,
    pub attempts: u32,
}

impl Run {
    pub(super) fn new(config: WorkflowConfig, workspace: PathBuf, now: u64) -> Self {
        Self {
            config,
            workspace,
            started_at: now,
            phase: Phase::Analyze,
            status: RunStatus::Running,
            terminal_reason: None,
            contract_id: None,
            candidate_id: None,
            verified_candidate_id: None,
            frozen_candidate_id: None,
            repairs: 0,
            optimisations: 0,
            counterexamples: Vec::new(),
            active: None,
            history: vec![Event {
                at_unix_secs: now,
                kind: EventKind::Initialized,
            }],
            ordinal: 1,
            attempts: 0,
        }
    }

    pub(super) fn next(&self) -> Option<Task> {
        if self.status != RunStatus::Running || self.active.is_some() {
            return None;
        }
        let inputs = match self.phase {
            Phase::Analyze => vec![],
            Phase::Prepare
            | Phase::Baseline
            | Phase::Optimize
            | Phase::Benchmark
            | Phase::Finalize => {
                vec![
                    self.config.public_config.clone(),
                    self.config.benchmark_config.clone(),
                ]
            }
            Phase::Review => self.config.holdout_config.iter().cloned().collect(),
            _ => vec![self.config.public_config.clone()],
        };
        Some(Task {
            schema_version: VERSION,
            run_id: self.config.run_id.clone(),
            task_id: format!("{}-{:03}", self.phase.name(), self.ordinal),
            attempt: self.attempts.checked_add(1)?,
            role: self.phase.role(),
            phase: self.phase,
            contract_id: self.contract_id.clone(),
            candidate_id: self.candidate_id.clone(),
            source_revision: self.config.source_revision.clone(),
            workspace: self.workspace.clone(),
            inputs,
            instructions: self.phase.instructions().into(),
            counterexamples: self.counterexamples.clone(),
        })
    }

    pub(super) fn event(&mut self, now: u64, kind: EventKind) {
        self.history.push(Event {
            at_unix_secs: now,
            kind,
        });
    }
}
