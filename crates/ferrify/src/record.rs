use std::path::{Path, PathBuf};
use std::thread;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::compare::compare;
use crate::config::{Case, Config};
use crate::evidence::Observation;
use crate::provenance::{
    config_sha256, identity_sha256, read_checked, require_executable, write_checked,
};
use crate::runner::run;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedCase {
    pub id: String,
    pub observation: Observation,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceEvidence {
    pub config_sha256: String,
    pub reference_sha256: String,
    pub cases: Vec<RecordedCase>,
}

pub fn snapshot_path(config: &Config) -> PathBuf {
    config.results_dir.join("reference.json")
}

pub fn record(config: &Config) -> Result<()> {
    ensure!(
        !config.cases.is_empty(),
        "no cases configured for recording"
    );
    let path = snapshot_path(config);
    ensure!(
        !path.try_exists()?,
        "reference snapshot already exists: {}",
        path.display()
    );
    let config_hash = config_sha256(config)?;
    let reference_hash = identity_sha256(&config.reference_argv, &config.reference_inputs)?;
    let cases = map_cases(config, |case| record_case(config, case))
        .into_iter()
        .collect::<Result<_>>()?;
    let evidence = ReferenceEvidence {
        config_sha256: config_hash,
        reference_sha256: reference_hash,
        cases,
    };
    validate(config, &evidence)?;
    write_checked(&path, &evidence, false)
}

fn record_case(config: &Config, case: &Case) -> Result<RecordedCase> {
    let spec = config.run_spec(true, case)?;
    let first = run(&spec).with_context(|| format!("recording reference case {}", case.id))?;
    let second = run(&spec).with_context(|| format!("repeating reference case {}", case.id))?;
    let differences = compare(&first, &second, case.stdout_mode);
    ensure!(
        differences.is_empty(),
        "reference case {} is unstable or invalid under its comparator: {}",
        case.id,
        serde_json::to_string(&differences)?
    );
    Ok(RecordedCase {
        id: case.id.clone(),
        observation: first,
    })
}

pub fn load_current(config: &Config) -> Result<ReferenceEvidence> {
    ensure!(
        !config.cases.is_empty(),
        "no cases configured for verification"
    );
    require_executable(Path::new(&config.reference_argv[0]))?;
    let evidence = read_checked(&snapshot_path(config))?;
    validate(config, &evidence)?;
    Ok(evidence)
}

fn validate(config: &Config, evidence: &ReferenceEvidence) -> Result<()> {
    ensure!(
        evidence.config_sha256 == config_sha256(config)?,
        "stale reference snapshot: config or fixtures changed"
    );
    ensure!(
        evidence.reference_sha256
            == identity_sha256(&config.reference_argv, &config.reference_inputs)?,
        "stale reference snapshot: reference executable or declared source inputs changed"
    );
    ensure!(
        evidence
            .cases
            .iter()
            .map(|case| case.id.as_str())
            .eq(config.cases.iter().map(|case| case.id.as_str())),
        "reference snapshot does not contain exactly the configured cases in order"
    );
    Ok(())
}

pub(crate) fn map_cases<T, F>(config: &Config, process: F) -> Vec<T>
where
    T: Send,
    F: Fn(&Case) -> T + Sync,
{
    let chunk_size = config.cases.len().div_ceil(config.jobs.max(1)).max(1);
    thread::scope(|scope| {
        let process = &process;
        let workers: Vec<_> = config
            .cases
            .chunks(chunk_size)
            .map(|chunk| scope.spawn(move || chunk.iter().map(process).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("case worker panicked"))
            .collect()
    })
}
