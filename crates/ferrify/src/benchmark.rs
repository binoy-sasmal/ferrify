use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::compare::{Difference, compare};
use crate::config::{Case, Config, Mode};
use crate::evidence::{Observation, Termination};
use crate::provenance::{
    config_sha256, digest, hash_file, identity_sha256, read_checked, write_checked,
};
use crate::runner::{RunSpec, run, run_timed};

const TIME: &str = "/usr/bin/time";
pub const PROTOCOL: &str = "Sequential, alternating order with warm caches. Full output is checked before timing and each sample is compared with that executable's preflight output. Monotonic wall nanoseconds span GNU time launch through reaping, including CLI startup and overlapping pipe capture. Exit polling can add up to one 1 ms polling interval plus scheduling delay. Peak RSS is GNU time %M in KiB for the command, with the Linux inherited RSS floor for small processes. The metric does not sum concurrent process-tree memory.";

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub config_sha256: String,
    pub reference_sha256: String,
    pub candidate_sha256: String,
    pub time_sha256: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub timestamp_unix_seconds: u64,
    pub os: Option<String>,
    pub kernel: String,
    pub cpu: Option<String>,
    pub logical_cpus: usize,
    pub memory_kib: Option<u64>,
    pub time_version: String,
    pub time_package_version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    Reference,
    Candidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Passed,
    Mismatch,
    InfrastructureError,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub iteration: usize,
    pub side: Side,
    pub wall_ns: u64,
    pub peak_rss_kib: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkloadResult {
    pub id: String,
    pub required: bool,
    pub stdout_mode: Mode,
    pub reference_argv: Vec<String>,
    pub candidate_argv: Vec<String>,
    pub status: Status,
    pub reference_output_sha256: Option<String>,
    pub candidate_output_sha256: Option<String>,
    pub differences: Vec<Difference>,
    pub detail: Option<String>,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkEvidence {
    pub binding: Binding,
    pub protocol: String,
    pub host: Host,
    pub warmups: usize,
    pub runs: usize,
    pub primary_workload: Option<String>,
    pub environment: BTreeMap<String, String>,
    pub fixtures: BTreeMap<String, Fixture>,
    pub workloads: Vec<WorkloadResult>,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub samples: usize,
    pub wall_median_ms: f64,
    pub wall_min_ms: f64,
    pub wall_max_ms: f64,
    pub rss_median_kib: f64,
    pub rss_max_kib: u64,
}

impl WorkloadResult {
    pub fn summary(&self, side: Side) -> Option<Summary> {
        if self.status != Status::Passed {
            return None;
        }
        let samples: Vec<_> = self
            .samples
            .iter()
            .filter(|sample| sample.side == side)
            .collect();
        let mut wall: Vec<_> = samples.iter().map(|sample| sample.wall_ns).collect();
        let mut rss: Vec<_> = samples.iter().map(|sample| sample.peak_rss_kib).collect();
        wall.sort_unstable();
        rss.sort_unstable();
        Some(Summary {
            samples: samples.len(),
            wall_median_ms: median(&wall)? / 1_000_000.0,
            wall_min_ms: *wall.first()? as f64 / 1_000_000.0,
            wall_max_ms: *wall.last()? as f64 / 1_000_000.0,
            rss_median_kib: median(&rss)?,
            rss_max_kib: *rss.last()?,
        })
    }

    pub fn improvement(&self) -> Option<(f64, f64)> {
        let reference = self.summary(Side::Reference)?;
        let candidate = self.summary(Side::Candidate)?;
        Some((
            reference.wall_median_ms / candidate.wall_median_ms,
            100.0 * (reference.rss_median_kib - candidate.rss_median_kib)
                / reference.rss_median_kib,
        ))
    }
}

impl BenchmarkEvidence {
    pub fn exit_code(&self) -> i32 {
        if self
            .workloads
            .iter()
            .any(|workload| workload.status == Status::InfrastructureError)
        {
            return 2;
        }
        i32::from(
            self.workloads
                .iter()
                .any(|workload| workload.required && workload.status != Status::Passed),
        )
    }
}

fn median(sorted: &[u64]) -> Option<f64> {
    let middle = sorted.len() / 2;
    let upper = *sorted.get(middle)? as f64;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] as f64 + upper) / 2.0
    } else {
        upper
    })
}

pub fn evidence_path(config: &Config) -> PathBuf {
    config.results_dir.join("benchmarks.json")
}

fn binding(config: &Config) -> Result<Binding> {
    Ok(Binding {
        config_sha256: config_sha256(config)?,
        reference_sha256: identity_sha256(&config.reference_argv, &config.reference_inputs)?,
        candidate_sha256: identity_sha256(&config.candidate_argv, &config.candidate_inputs)?,
        time_sha256: hash_file(Path::new(TIME))
            .context("benchmarking requires GNU /usr/bin/time")?,
    })
}

fn fixtures(config: &Config) -> Result<BTreeMap<String, Fixture>> {
    config
        .fingerprint_inputs()?
        .into_iter()
        .filter(|path| path.starts_with(&config.fixtures_dir))
        .map(|path| {
            let name = path
                .strip_prefix(&config.fixtures_dir)?
                .to_str()
                .context("non-UTF-8 benchmark fixture path")?;
            Ok((
                name.into(),
                Fixture {
                    bytes: path.metadata()?.len(),
                    sha256: hash_file(&path)?,
                },
            ))
        })
        .collect()
}

fn probe(argv: &[&str]) -> Result<String> {
    let observation = run(&RunSpec {
        argv: argv.iter().map(OsString::from).collect(),
        env: [(OsString::from("LC_ALL"), OsString::from("C.UTF-8"))].into(),
        stdin: None,
        timeout: Duration::from_secs(5),
        max_output_bytes: 4096,
    })
    .with_context(|| format!("running {argv:?}"))?;
    ensure!(
        observation.termination == Termination::Exit(0),
        "{argv:?} probe failed"
    );
    Ok(String::from_utf8(observation.stdout)?.trim().to_owned())
}

fn proc_field(path: &str, name: &str, delimiter: char) -> Option<String> {
    fs::read_to_string(path).ok()?.lines().find_map(|line| {
        let (key, value) = line.split_once(delimiter)?;
        (key.trim() == name).then(|| value.trim().trim_matches('"').to_owned())
    })
}

fn host() -> Result<Host> {
    let time_version = probe(&[TIME, "--version"])?;
    let time_version = time_version.lines().next().unwrap_or_default();
    ensure!(
        time_version.contains("GNU Time"),
        "benchmarking requires GNU /usr/bin/time"
    );
    Ok(Host {
        timestamp_unix_seconds: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        os: proc_field("/etc/os-release", "PRETTY_NAME", '='),
        kernel: probe(&["/usr/bin/uname", "-srm"])?,
        cpu: proc_field("/proc/cpuinfo", "model name", ':'),
        logical_cpus: std::thread::available_parallelism()?.get(),
        memory_kib: proc_field("/proc/meminfo", "MemTotal", ':')
            .and_then(|line| line.split_whitespace().next()?.parse().ok()),
        time_version: time_version.into(),
        time_package_version: probe(&["/usr/bin/dpkg-query", "-W", "-f=${Version}", "time"]).ok(),
    })
}

fn sides(iteration: usize) -> [Side; 2] {
    if iteration.is_multiple_of(2) {
        [Side::Reference, Side::Candidate]
    } else {
        [Side::Candidate, Side::Reference]
    }
}

fn take_sample(spec: &RunSpec, side: Side, iteration: usize) -> Result<(Sample, Observation)> {
    let rss_file = tempfile::NamedTempFile::new().context("creating GNU time result file")?;
    let mut argv = vec![
        TIME.into(),
        "-q".into(),
        "-f".into(),
        "%M".into(),
        "-o".into(),
        std::path::absolute(rss_file.path())?.into_os_string(),
        "--".into(),
    ];
    argv.extend(spec.argv.iter().cloned());
    let timed = RunSpec {
        argv,
        env: spec.env.clone(),
        stdin: spec.stdin.clone(),
        timeout: spec.timeout,
        max_output_bytes: spec.max_output_bytes,
    };
    let (output, elapsed) =
        run_timed(&timed).with_context(|| format!("running {side:?} under GNU time"))?;
    let wall_ns = u64::try_from(elapsed.as_nanos())?;
    ensure!(
        output.termination == Termination::Exit(0),
        "{side:?} timing command terminated as {:?}",
        output.termination
    );
    let peak_rss_kib = fs::read_to_string(rss_file.path())?
        .trim()
        .parse()
        .context("invalid or missing GNU time peak RSS in KiB")?;
    ensure!(
        wall_ns > 0 && peak_rss_kib > 0,
        "wall time and peak RSS must both be positive"
    );
    Ok((
        Sample {
            iteration,
            side,
            wall_ns,
            peak_rss_kib,
        },
        output,
    ))
}

fn arg_display(argv: &[OsString]) -> Vec<String> {
    argv.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

pub(crate) fn environment(config: &Config) -> BTreeMap<String, String> {
    config
        .environment
        .iter()
        .map(|(key, value)| {
            (
                key.to_string_lossy().into_owned(),
                value.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

fn measure(config: &Config, workload: &Case, warmups: usize, runs: usize) -> WorkloadResult {
    let mut result = WorkloadResult {
        id: workload.id.clone(),
        required: workload.required,
        stdout_mode: workload.stdout_mode,
        reference_argv: Vec::new(),
        candidate_argv: Vec::new(),
        status: Status::InfrastructureError,
        reference_output_sha256: None,
        candidate_output_sha256: None,
        differences: Vec::new(),
        detail: None,
        samples: Vec::with_capacity(runs * 2),
    };
    if let Err(error) = collect_samples(config, workload, warmups, runs, &mut result) {
        result.detail = Some(format!("{error:#}"));
    }
    result
}

fn collect_samples(
    config: &Config,
    workload: &Case,
    warmups: usize,
    runs: usize,
    result: &mut WorkloadResult,
) -> Result<()> {
    let reference_spec = config.run_spec(true, workload)?;
    let candidate_spec = config.run_spec(false, workload)?;
    result.reference_argv = arg_display(&reference_spec.argv);
    result.candidate_argv = arg_display(&candidate_spec.argv);
    let reference = run(&reference_spec).context("running reference workload preflight")?;
    let candidate = run(&candidate_spec).context("running candidate workload preflight")?;
    result.reference_output_sha256 = Some(digest(&reference)?);
    result.candidate_output_sha256 = Some(digest(&candidate)?);
    result.differences = compare(&reference, &candidate, workload.stdout_mode);
    if !result.differences.is_empty() {
        result.status = Status::Mismatch;
        return Ok(());
    }
    ensure!(
        reference.termination == Termination::Exit(0),
        "workload preflight must complete successfully"
    );
    for (count, record) in [(warmups, false), (runs, true)] {
        for iteration in 0..count {
            for side in sides(iteration) {
                let (spec, expected) = match side {
                    Side::Reference => (&reference_spec, &reference),
                    Side::Candidate => (&candidate_spec, &candidate),
                };
                let (sample, output) = take_sample(spec, side, iteration + 1)?;
                let differences = compare(expected, &output, workload.stdout_mode);
                ensure!(
                    differences.is_empty(),
                    "{side:?} output changed during measurement: {}",
                    serde_json::to_string(&differences)?
                );
                if record {
                    result.samples.push(sample);
                }
            }
        }
    }
    result.status = Status::Passed;
    Ok(())
}

pub fn bench(config: &Config, warmups: usize, runs: usize) -> Result<i32> {
    run_bench(config, warmups, runs, true)
}

pub(crate) fn run_bench(
    config: &Config,
    warmups: usize,
    runs: usize,
    progress: bool,
) -> Result<i32> {
    ensure!(cfg!(target_os = "linux"), "benchmarking requires Linux");
    ensure!(
        !config.workloads.is_empty(),
        "no benchmark workloads configured"
    );
    ensure!(
        warmups <= 100 && (1..=1000).contains(&runs),
        "use 0..=100 warmups and 1..=1000 measured runs"
    );
    let identity = binding(config)?;
    let host = host()?;
    let fixtures = fixtures(config)?;
    let workloads = config
        .workloads
        .iter()
        .map(|workload| {
            let result = measure(config, workload, warmups, runs);
            if progress {
                println!("Benchmark {} {:?}", result.id, result.status);
                if let Some(detail) = &result.detail {
                    eprintln!("{}: {detail}", result.id);
                }
            }
            result
        })
        .collect();
    let evidence = BenchmarkEvidence {
        binding: identity,
        protocol: PROTOCOL.into(),
        host,
        warmups,
        runs,
        primary_workload: config.primary_workload.clone(),
        environment: environment(config),
        fixtures,
        workloads,
    };
    validate(config, &evidence)?;
    let path = evidence_path(config);
    write_checked(&path, &evidence, true)?;
    if progress {
        println!("Benchmark evidence {}", path.display());
    }
    Ok(evidence.exit_code())
}

pub fn load_current(config: &Config) -> Result<BenchmarkEvidence> {
    for executable in [
        Path::new(&config.reference_argv[0]),
        Path::new(&config.candidate_argv[0]),
        Path::new(TIME),
    ] {
        crate::provenance::require_executable(executable)?;
    }
    let evidence = read_checked(&evidence_path(config))?;
    validate(config, &evidence)?;
    Ok(evidence)
}

fn validate(config: &Config, evidence: &BenchmarkEvidence) -> Result<()> {
    ensure!(
        evidence.binding == binding(config)?,
        "stale benchmark config, fixtures, program, or GNU time identity"
    );
    ensure!(
        evidence.fixtures == fixtures(config)?,
        "benchmark fixture manifest changed"
    );
    ensure!(
        evidence.environment == environment(config),
        "benchmark environment changed"
    );
    ensure!(
        evidence.protocol == PROTOCOL && evidence.primary_workload == config.primary_workload,
        "benchmark protocol or primary workload changed"
    );
    ensure!(
        evidence.warmups <= 100 && (1..=1000).contains(&evidence.runs),
        "invalid benchmark repetition counts"
    );
    ensure!(
        !evidence.workloads.is_empty()
            && evidence
                .workloads
                .iter()
                .map(|w| (&w.id, w.required, w.stdout_mode))
                .eq(config
                    .workloads
                    .iter()
                    .map(|w| (&w.id, w.required, w.stdout_mode))),
        "benchmark evidence does not cover every configured workload and comparator exactly"
    );
    for result in &evidence.workloads {
        let outputs =
            result.reference_output_sha256.is_some() && result.candidate_output_sha256.is_some();
        let consistent = match result.status {
            Status::Passed => {
                outputs
                    && result.detail.is_none()
                    && result.differences.is_empty()
                    && result.samples.len() == evidence.runs * 2
            }
            Status::Mismatch => {
                outputs
                    && result.detail.is_none()
                    && !result.differences.is_empty()
                    && result.samples.is_empty()
            }
            Status::InfrastructureError => {
                result.detail.is_some()
                    && result.differences.is_empty()
                    && (outputs || result.samples.is_empty())
            }
        };
        ensure!(
            consistent && result.samples.len() <= evidence.runs * 2,
            "inconsistent benchmark evidence for {}",
            result.id
        );
        for (index, sample) in result.samples.iter().enumerate() {
            let iteration = index / 2;
            ensure!(
                sample.side == sides(iteration)[index % 2]
                    && sample.iteration == iteration + 1
                    && sample.wall_ns > 0
                    && sample.peak_rss_kib > 0,
                "invalid benchmark sample for {}",
                result.id
            );
        }
    }
    Ok(())
}
