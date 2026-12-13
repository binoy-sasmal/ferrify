use anyhow::{Context, Result, ensure};

use super::state::{
    Claim, EventKind, Facts, Handoff, Outcome, Phase, Run, RunStatus, Task, VERSION,
};
use super::valid_digest;

impl Run {
    pub(super) fn ensure_running(&self) -> Result<()> {
        ensure!(
            self.status == RunStatus::Running,
            "workflow is {:?}",
            self.status
        );
        Ok(())
    }

    pub(super) fn run_expired(&self, now: u64) -> bool {
        now.checked_sub(self.started_at)
            .is_none_or(|elapsed| elapsed >= self.config.run_timeout_secs)
    }

    pub(super) fn task_expired(&self, now: u64) -> bool {
        self.active.as_ref().is_some_and(|claim| {
            now.checked_sub(claim.claimed_at)
                .is_none_or(|elapsed| elapsed >= self.config.task_timeout_secs)
        })
    }

    pub(super) fn eligibility_blocker(&self) -> Option<&'static str> {
        match self.phase {
            Phase::Repair if self.repairs >= self.config.max_repairs => {
                Some("public repair budget exhausted")
            }
            Phase::Optimize if self.optimisations >= self.config.max_optimisations => {
                Some("optimisation budget exhausted")
            }
            Phase::Review if self.config.holdout_commitment.is_none() => {
                Some("independent holdout commitment is unavailable")
            }
            _ => None,
        }
    }

    pub(super) fn stop(&mut self, status: RunStatus, reason: impl Into<String>, now: u64) {
        let reason = reason.into();
        self.status = status;
        self.terminal_reason = Some(reason.clone());
        self.event(now, EventKind::Stopped { reason });
    }

    pub(super) fn reserve(&mut self, requested: &str, now: u64) -> Result<Task> {
        self.ensure_running()?;
        ensure!(!self.run_expired(now), "run time budget expired");
        ensure!(
            self.eligibility_blocker().is_none(),
            "task policy prevents a claim"
        );
        let task = self
            .next()
            .context("no eligible task; resolve the active claim first")?;
        ensure!(
            task.task_id == requested,
            "unexpected task; eligible task is {}",
            task.task_id
        );
        self.attempts = task.attempt;
        match task.phase {
            Phase::Repair => self.repairs += 1,
            Phase::Optimize => self.optimisations += 1,
            _ => {}
        }
        self.active = Some(Claim {
            task: task.clone(),
            claimed_at: now,
        });
        self.event(now, EventKind::Claimed { task: task.clone() });
        Ok(task)
    }

    pub(super) fn claimed_task(&self, result: &Handoff, now: u64) -> Result<&Task> {
        self.ensure_running()?;
        ensure!(!self.run_expired(now), "run time budget expired");
        let active = self.active.as_ref().context("no active claim")?;
        ensure!(
            !self.task_expired(now),
            "task time budget expired; explicitly abandon the claim before retrying"
        );
        let task = &active.task;
        ensure!(
            result.schema_version == VERSION
                && result.run_id == task.run_id
                && result.task_id == task.task_id
                && result.attempt == task.attempt
                && result.role == task.role
                && result.contract_id == task.contract_id
                && result.candidate_id == task.candidate_id,
            "handoff identity does not match the active claim"
        );
        ensure!(
            !result.summary.trim().is_empty() && result.summary.len() <= 16_384,
            "handoff summary must contain 1–16384 bytes"
        );
        ensure!(
            result.evidence.len() <= 64,
            "handoff has too many evidence files"
        );
        if let Some(execution_id) = &result.execution_id {
            ensure!(
                !execution_id.trim().is_empty() && execution_id.len() <= 512,
                "invalid host execution ID"
            );
        }
        Ok(task)
    }

    pub(super) fn abandon(&mut self, reason: String, now: u64) -> Result<()> {
        self.ensure_running()?;
        ensure!(
            !reason.trim().is_empty() && reason.len() <= 4096,
            "invalid abandonment reason"
        );
        let abandoned = self.active.take().context("no active claim to abandon")?;
        self.event(
            now,
            EventKind::Abandoned {
                task_id: abandoned.task.task_id,
                attempt: abandoned.task.attempt,
                reason,
            },
        );
        Ok(())
    }

    pub(super) fn accept(
        &mut self,
        result: Handoff,
        validated: Option<Facts>,
        now: u64,
    ) -> Result<()> {
        let phase = self.claimed_task(&result, now)?.phase;
        if let Some(facts) = &validated {
            self.check_identities(phase, facts)?;
        }
        match result.status {
            Outcome::Passed => {
                let facts = validated
                    .as_ref()
                    .context("missing controller validation")?;
                self.apply_validation(phase, facts)?;
            }
            Outcome::Failed => {
                self.status = RunStatus::Failed;
                self.terminal_reason = Some(result.summary.clone());
            }
            Outcome::Blocked => {
                self.status = RunStatus::Blocked;
                self.terminal_reason = Some(result.summary.clone());
            }
        }
        self.active = None;
        self.event(
            now,
            EventKind::Submitted {
                phase,
                result,
                validated,
                next_phase: self.phase,
                status: self.status,
            },
        );
        Ok(())
    }

    fn check_identities(&self, phase: Phase, facts: &Facts) -> Result<()> {
        if let Some(contract) = &facts.contract_id {
            ensure!(
                valid_digest(contract),
                "validator returned an invalid contract identity"
            );
            if phase != Phase::Prepare {
                ensure!(
                    Some(contract) == self.contract_id.as_ref(),
                    "contract identity changed"
                );
            }
        }
        if let Some(candidate) = &facts.candidate_id {
            ensure!(
                valid_digest(candidate),
                "validator returned an invalid candidate identity"
            );
            if !matches!(phase, Phase::Implement | Phase::Repair | Phase::Optimize) {
                ensure!(
                    Some(candidate) == self.candidate_id.as_ref(),
                    "candidate identity changed"
                );
            }
        }
        Ok(())
    }

    fn apply_validation(&mut self, phase: Phase, facts: &Facts) -> Result<()> {
        if !facts.passed {
            let retry = match phase {
                Phase::Verify if self.repairs < self.config.max_repairs => Some(Phase::Repair),
                Phase::Benchmark if self.optimisations < self.config.max_optimisations => {
                    Some(Phase::Optimize)
                }
                _ => None,
            };
            if let Some(phase) = retry {
                self.counterexamples = facts.counterexamples.clone();
                if phase == Phase::Repair {
                    self.verified_candidate_id = None;
                }
                self.advance(phase)?;
            } else {
                self.status = RunStatus::Failed;
                self.counterexamples = facts.counterexamples.clone();
                self.terminal_reason = Some(format!(
                    "{} evidence failed and no retry is available",
                    phase.name()
                ));
            }
            return Ok(());
        }

        match phase {
            Phase::Analyze => self.advance(Phase::Prepare),
            Phase::Prepare => {
                let contract = facts
                    .contract_id
                    .as_ref()
                    .context("missing validated contract identity")?;
                self.contract_id = Some(contract.clone());
                self.advance(Phase::Implement)
            }
            Phase::Implement | Phase::Repair | Phase::Optimize => {
                let identity = facts
                    .candidate_id
                    .as_ref()
                    .context("missing validated candidate identity")?;
                if phase == Phase::Repair {
                    ensure!(
                        Some(identity) != self.candidate_id.as_ref(),
                        "repair returned the same candidate"
                    );
                }
                self.candidate_id = Some(identity.clone());
                self.verified_candidate_id = None;
                self.frozen_candidate_id = None;
                self.advance(if phase == Phase::Optimize {
                    Phase::Reverify
                } else {
                    Phase::Verify
                })
            }
            Phase::Verify | Phase::Reverify => {
                self.require_candidate(facts)?;
                self.verified_candidate_id.clone_from(&self.candidate_id);
                self.counterexamples.clear();
                self.advance(if phase == Phase::Verify {
                    Phase::Baseline
                } else {
                    Phase::Benchmark
                })
            }
            Phase::Baseline => {
                self.require_verified(facts)?;
                self.advance(Phase::Optimize)
            }
            Phase::Benchmark => {
                self.require_verified(facts)?;
                self.frozen_candidate_id.clone_from(&self.candidate_id);
                self.advance(Phase::Review)
            }
            Phase::Review => {
                self.require_frozen(facts)?;
                ensure!(
                    self.config.holdout_commitment.is_some(),
                    "missing holdout commitment"
                );
                self.advance(Phase::Finalize)
            }
            Phase::Finalize => {
                self.require_frozen(facts)?;
                self.status = RunStatus::Complete;
                Ok(())
            }
        }
    }

    fn require_candidate(&self, facts: &Facts) -> Result<()> {
        ensure!(
            self.candidate_id.is_some() && self.candidate_id == facts.candidate_id,
            "missing current candidate validation"
        );
        Ok(())
    }

    fn require_verified(&self, facts: &Facts) -> Result<()> {
        self.require_candidate(facts)?;
        ensure!(
            self.verified_candidate_id == self.candidate_id,
            "candidate is not verified"
        );
        Ok(())
    }

    fn require_frozen(&self, facts: &Facts) -> Result<()> {
        self.require_verified(facts)?;
        ensure!(
            self.frozen_candidate_id == self.candidate_id,
            "candidate is not frozen"
        );
        Ok(())
    }

    fn advance(&mut self, phase: Phase) -> Result<()> {
        self.ordinal = self
            .ordinal
            .checked_add(1)
            .context("task ordinal exhausted")?;
        self.phase = phase;
        self.attempts = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn run() -> Run {
        let config = toml::from_str(
            r#"
schema_version = 1
run_id = "policy"
host = "codex"
source_revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
public_config = "public.toml"
benchmark_config = "bench.toml"
minimum_speedup = 1.5
minimum_rss_reduction_pct = 25.0
max_repairs = 1
run_timeout_secs = 100
task_timeout_secs = 10
"#,
        )
        .unwrap();
        Run::new(config, PathBuf::from("/workspace"), 100)
    }

    #[test]
    fn a_deadline_and_an_expired_claim_prevent_new_work() {
        let mut run = run();
        run.reserve("analyze-001", 110).unwrap();
        assert!(run.task_expired(120));
        assert!(run.reserve("analyze-001", 120).is_err());
        run.abandon("interrupted worker".into(), 121).unwrap();
        assert!(run.reserve("analyze-001", 200).is_err());
    }

    #[test]
    fn optimisation_regression_and_exhausted_repair_are_terminal() {
        for phase in [Phase::Verify, Phase::Reverify] {
            let mut run = run();
            run.repairs = 1;
            run.apply_validation(
                phase,
                &Facts {
                    counterexamples: vec!["fixture-differed".into()],
                    ..Facts::default()
                },
            )
            .unwrap();
            assert_eq!(run.status, RunStatus::Failed);
            assert_eq!(run.counterexamples, ["fixture-differed"]);
            assert!(run.next().is_none());
        }
    }
}
