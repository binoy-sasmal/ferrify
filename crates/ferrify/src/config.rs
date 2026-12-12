use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::runner::RunSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Exact,
    Json,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    #[serde(default)]
    args: Vec<String>,
    pub stdout_mode: Mode,
    pub required: bool,
    stdin: Option<PathBuf>,
    timeout_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    argv: Vec<String>,
    #[serde(default)]
    inputs: Vec<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    schema_version: u32,
    results_dir: PathBuf,
    fixtures_dir: PathBuf,
    timeout_ms: u64,
    max_output_bytes: usize,
    jobs: usize,
    reference: Program,
    candidate: Program,
    #[serde(default)]
    environment: BTreeMap<String, String>,
    #[serde(default)]
    cases: Vec<Case>,
    #[serde(default)]
    workloads: Vec<Case>,
    primary_workload: Option<String>,
}

#[derive(Debug)]
pub struct Config {
    pub path: PathBuf,
    pub results_dir: PathBuf,
    pub fixtures_dir: PathBuf,
    pub cases: Vec<Case>,
    pub workloads: Vec<Case>,
    pub primary_workload: Option<String>,
    pub jobs: usize,
    pub reference_argv: Vec<OsString>,
    pub candidate_argv: Vec<OsString>,
    pub reference_inputs: Vec<PathBuf>,
    pub candidate_inputs: Vec<PathBuf>,
    pub environment: BTreeMap<OsString, OsString>,
    source: String,
    timeout: Duration,
    max_output_bytes: usize,
}

fn validate_argument(argument: &str) -> Result<()> {
    let remaining = argument.replace("{{fixtures}}", "");
    ensure!(
        !remaining.contains("{{") && !remaining.contains("}}") && !argument.contains('\0'),
        "invalid substitution or NUL in argument {argument:?}"
    );
    Ok(())
}

fn program(base: &Path, program: Program, fixtures: &str) -> Result<(Vec<OsString>, Vec<PathBuf>)> {
    let mut args = program.argv.into_iter();
    let executable = args.next().context("empty program argv")?;
    ensure!(
        !executable.is_empty() && !executable.contains('\0'),
        "invalid executable path"
    );
    ensure!(!executable.contains("{{"), "use a literal argv[0] path");
    let mut argv = vec![base.join(executable).into_os_string()];
    for arg in args {
        validate_argument(&arg)?;
        argv.push(arg.replace("{{fixtures}}", fixtures).into());
    }
    Ok((argv, program.inputs.iter().map(|p| base.join(p)).collect()))
}

fn resolve_results_dir(path: &Path) -> Result<PathBuf> {
    for ancestor in path.ancestors() {
        match ancestor.canonicalize() {
            Ok(directory) => {
                let suffix = path.strip_prefix(ancestor)?;
                ensure!(directory.is_dir(), "results_dir must be a directory");
                ensure!(
                    suffix
                        .components()
                        .all(|part| matches!(part, Component::Normal(_))),
                    "results_dir has unresolved path components"
                );
                return Ok(directory.join(suffix));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match fs::symlink_metadata(ancestor) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                    Ok(_) => return Err(error.into()),
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    anyhow::bail!("results_dir has no existing ancestor")
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let path = path
            .canonicalize()
            .with_context(|| format!("resolve config {}", path.display()))?;
        ensure!(
            path.is_file(),
            "config must be a regular file: {}",
            path.display()
        );
        let source = fs::read_to_string(&path)?;
        let raw: RawConfig =
            toml::from_str(&source).with_context(|| format!("parse {}", path.display()))?;
        ensure!(
            raw.schema_version == 1,
            "unsupported schema version {}",
            raw.schema_version
        );
        ensure!((1..=16).contains(&raw.jobs), "jobs must be 1..=16");
        ensure!(
            (1..=86_400_000).contains(&raw.timeout_ms),
            "timeout_ms must be 1..=86400000"
        );
        ensure!(
            (1..=64 * 1024 * 1024).contains(&raw.max_output_bytes)
                && raw.jobs * 2 * raw.max_output_bytes <= 256 * 1024 * 1024,
            "max_output_bytes must be 1..=64 MiB per stream and at most 256 MiB across jobs"
        );
        ensure!(
            !raw.cases.is_empty() || !raw.workloads.is_empty(),
            "no cases or workloads configured"
        );
        ensure!(
            raw.primary_workload.as_ref().is_none_or(|id| {
                raw.workloads
                    .iter()
                    .any(|case| case.id == *id && case.required)
            }),
            "primary_workload must name a required workload"
        );
        let base = path
            .parent()
            .context("configuration has no parent directory")?;
        let fixtures_dir = base
            .join(raw.fixtures_dir)
            .canonicalize()
            .context("resolve fixtures_dir")?;
        ensure!(fixtures_dir.is_dir(), "fixtures_dir must be a directory");
        let fixtures = fixtures_dir.to_str().context("fixtures_dir is not UTF-8")?;
        let results_dir =
            resolve_results_dir(&base.join(raw.results_dir)).context("resolve results_dir")?;
        ensure!(
            !results_dir.starts_with(&fixtures_dir),
            "results_dir must be outside fixtures_dir"
        );

        let mut ids = BTreeSet::new();
        for case in raw.cases.iter().chain(&raw.workloads) {
            ensure!(
                !case.id.is_empty()
                    && case.id.bytes().all(|c| c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || c == b'-'
                        || c == b'_'),
                "invalid case/workload id {:?}",
                case.id
            );
            ensure!(
                ids.insert(&case.id),
                "duplicate case/workload id {}",
                case.id
            );
            ensure!(
                case.timeout_ms
                    .is_none_or(|ms| (1..=86_400_000).contains(&ms)),
                "invalid timeout in {}",
                case.id
            );
            for arg in &case.args {
                validate_argument(arg)?;
            }
            if let Some(stdin) = &case.stdin {
                ensure!(
                    !stdin.as_os_str().is_empty()
                        && stdin
                            .components()
                            .all(|c| matches!(c, Component::Normal(_))),
                    "stdin in {} must be a relative fixture path",
                    case.id
                );
            }
        }

        let mut environment: BTreeMap<OsString, OsString> = [
            ("PATH", "/usr/bin:/bin"),
            ("LC_ALL", "C.UTF-8"),
            ("TZ", "UTC"),
            ("PYTHONDONTWRITEBYTECODE", "1"),
        ]
        .into_iter()
        .map(|(key, value)| (key.into(), value.into()))
        .collect();
        for (key, value) in raw.environment {
            ensure!(
                matches!(
                    key.as_str(),
                    "PATH"
                        | "LANG"
                        | "LC_ALL"
                        | "TZ"
                        | "PYTHONHASHSEED"
                        | "PYTHONUTF8"
                        | "PYTHONDONTWRITEBYTECODE"
                        | "NO_COLOR"
                ),
                "environment variable {key} is outside the allowlist"
            );
            ensure!(
                !value.contains('\0'),
                "environment variable {key} contains NUL"
            );
            environment.insert(key.into(), value.into());
        }
        let (reference_argv, reference_inputs) = program(base, raw.reference, fixtures)?;
        let (candidate_argv, candidate_inputs) = program(base, raw.candidate, fixtures)?;
        Ok(Self {
            path,
            results_dir,
            fixtures_dir,
            cases: raw.cases,
            workloads: raw.workloads,
            primary_workload: raw.primary_workload,
            jobs: raw.jobs,
            reference_argv,
            candidate_argv,
            reference_inputs,
            candidate_inputs,
            environment,
            source,
            timeout: Duration::from_millis(raw.timeout_ms),
            max_output_bytes: raw.max_output_bytes,
        })
    }

    pub fn run_spec(&self, reference: bool, case: &Case) -> Result<RunSpec> {
        let mut argv = if reference {
            self.reference_argv.clone()
        } else {
            self.candidate_argv.clone()
        };
        let fixtures = self
            .fixtures_dir
            .to_str()
            .context("fixtures_dir is not UTF-8")?;
        argv.extend(
            case.args
                .iter()
                .map(|arg| arg.replace("{{fixtures}}", fixtures).into()),
        );
        let stdin = case.stdin.as_ref().map(|name| self.fixtures_dir.join(name));
        if let Some(path) = &stdin {
            ensure!(
                fs::symlink_metadata(path)?.is_file(),
                "stdin must be a regular file: {}",
                path.display()
            );
        }
        Ok(RunSpec {
            argv,
            env: self.environment.clone(),
            stdin,
            timeout: case
                .timeout_ms
                .map(Duration::from_millis)
                .unwrap_or(self.timeout),
            max_output_bytes: self.max_output_bytes,
        })
    }

    pub fn fingerprint_inputs(&self) -> Result<Vec<PathBuf>> {
        fn collect_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
            for entry in fs::read_dir(directory)? {
                let entry = entry?;
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    collect_files(&entry.path(), files)?;
                } else {
                    ensure!(
                        kind.is_file(),
                        "fixture is not a regular file: {}",
                        entry.path().display()
                    );
                    files.push(entry.path());
                }
            }
            Ok(())
        }
        ensure!(
            fs::read(&self.path)? == self.source.as_bytes(),
            "config changed after it was loaded: {}",
            self.path.display()
        );
        let mut files = vec![self.path.clone()];
        collect_files(&self.fixtures_dir, &mut files)?;
        files.sort();
        Ok(files)
    }
}
