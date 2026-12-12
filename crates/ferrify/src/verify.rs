use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::compare::{Difference, compare};
use crate::config::{Case, Config};
use crate::evidence::Observation;
use crate::provenance::{digest, identity_sha256, read_checked, require_executable, write_checked};
use crate::record::{self, map_cases};
use crate::runner::run;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Passed,
    Mismatch,
    Timeout,
    OutputLimit,
    SpawnError,
    ExecutionError,
    Unsupported,
    Skipped,
}

impl Status {
    pub fn is_infrastructure(self) -> bool {
        matches!(
            self,
            Self::Timeout
                | Self::OutputLimit
                | Self::SpawnError
                | Self::ExecutionError
                | Self::Unsupported
        )
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseResult {
    pub id: String,
    pub required: bool,
    pub status: Status,
    pub observed_sha256: Option<String>,
    pub differences: Vec<Difference>,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifyEvidence {
    pub snapshot_sha256: String,
    pub candidate_sha256: String,
    pub cases: Vec<CaseResult>,
}

impl VerifyEvidence {
    pub fn exit_code(&self) -> i32 {
        if self
            .cases
            .iter()
            .any(|case| case.status.is_infrastructure())
        {
            return 2;
        }
        i32::from(
            self.cases
                .iter()
                .any(|case| case.required && case.status != Status::Passed),
        )
    }
}

pub fn verification_path(config: &Config) -> PathBuf {
    config.results_dir.join("verification.json")
}

pub fn verify(config: &Config) -> Result<VerifyEvidence> {
    let snapshot = record::load_current(config)?;
    let snapshot_sha256 = digest(&snapshot)?;
    let candidate_sha256 = identity_sha256(&config.candidate_argv, &config.candidate_inputs)?;
    let expected: BTreeMap<_, _> = snapshot
        .cases
        .iter()
        .map(|case| (case.id.as_str(), &case.observation))
        .collect();
    let cases = map_cases(config, |case| {
        verify_case(config, case, expected[case.id.as_str()])
    })
    .into_iter()
    .collect::<Result<_>>()?;
    let evidence = VerifyEvidence {
        snapshot_sha256,
        candidate_sha256,
        cases,
    };
    validate(config, &evidence)?;
    write_checked(&verification_path(config), &evidence, true)?;
    Ok(evidence)
}

fn verify_case(config: &Config, case: &Case, expected: &Observation) -> Result<CaseResult> {
    let mut result = CaseResult {
        id: case.id.clone(),
        required: case.required,
        status: Status::ExecutionError,
        observed_sha256: None,
        differences: Vec::new(),
        detail: None,
    };
    let spec = match config.run_spec(false, case) {
        Ok(spec) => spec,
        Err(error) => {
            result.detail = Some(format!("{error:#}"));
            return Ok(result);
        }
    };
    match run(&spec) {
        Ok(observed) => {
            result.observed_sha256 = Some(digest(&observed)?);
            result.differences = compare(expected, &observed, case.stdout_mode);
            result.status = if result.differences.is_empty() {
                Status::Passed
            } else {
                Status::Mismatch
            };
        }
        Err(error) => {
            result.status = match error.kind() {
                "timeout" => Status::Timeout,
                "output-limit" => Status::OutputLimit,
                "spawn" => Status::SpawnError,
                "unsupported" => Status::Unsupported,
                _ => Status::ExecutionError,
            };
            result.detail = Some(error.to_string());
        }
    }
    Ok(result)
}

pub fn load_current(config: &Config) -> Result<VerifyEvidence> {
    require_executable(Path::new(&config.candidate_argv[0]))?;
    let evidence = read_checked(&verification_path(config))?;
    validate(config, &evidence)?;
    Ok(evidence)
}

fn validate(config: &Config, evidence: &VerifyEvidence) -> Result<()> {
    ensure!(
        evidence.snapshot_sha256 == digest(&record::load_current(config)?)?,
        "stale verification evidence: reference snapshot changed"
    );
    ensure!(
        evidence.candidate_sha256
            == identity_sha256(&config.candidate_argv, &config.candidate_inputs)?,
        "stale verification evidence: candidate executable or declared source inputs changed"
    );
    ensure!(
        evidence
            .cases
            .iter()
            .map(|case| (&case.id, case.required))
            .eq(config.cases.iter().map(|case| (&case.id, case.required))),
        "verification evidence does not contain exactly the configured cases in order"
    );
    for case in &evidence.cases {
        let valid = match case.status {
            Status::Passed => {
                case.observed_sha256.is_some()
                    && case.differences.is_empty()
                    && case.detail.is_none()
            }
            Status::Mismatch => {
                case.observed_sha256.is_some()
                    && !case.differences.is_empty()
                    && case.detail.is_none()
            }
            _ => {
                case.observed_sha256.is_none()
                    && case.differences.is_empty()
                    && case.detail.is_some()
            }
        };
        ensure!(
            valid,
            "inconsistent verification evidence for case {}",
            case.id
        );
    }
    Ok(())
}
