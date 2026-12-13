#![forbid(unsafe_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use ferrify::config::Config;
use ferrify::{benchmark, evidence, gate, record, report, setup, verify, workflow};

#[derive(Parser)]
#[command(version, about = "Record, verify and benchmark executable behavior")]
struct Cli {
    #[arg(long, global = true, default_value = "ferrify.toml")]
    config: PathBuf,
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Render or install native host roles and the portable workflow skill
    Setup(setup::SetupArgs),
    /// Coordinate a migration through native host delegation and evidence checks
    Workflow(workflow::WorkflowArgs),
    /// Create a sample config and stdin fixture
    Init,
    /// Record stable reference observations without overwriting a snapshot
    Record,
    /// Compare the candidate against the recorded observations
    Verify,
    /// Verify workloads and measure wall time and peak RSS sequentially
    Bench {
        #[arg(long, default_value_t = 3)]
        warmups: usize,
        #[arg(long, default_value_t = 10)]
        runs: usize,
    },
    /// Check current verification and optional release evidence
    Gate {
        #[arg(long, requires = "benchmark_config")]
        holdout_config: Option<PathBuf>,
        #[arg(long, requires = "holdout_config")]
        benchmark_config: Option<PathBuf>,
    },
    /// Render Markdown and JSON summaries from current evidence
    Report {
        #[arg(long)]
        holdout_config: Option<PathBuf>,
        #[arg(long)]
        benchmark_config: Option<PathBuf>,
    },
}

const EXAMPLE: &[u8] = br#"schema_version = 1
results_dir = "ferrify-results"
fixtures_dir = "ferrify-fixtures"
timeout_ms = 5000
max_output_bytes = 1048576
jobs = 1

[reference]
argv = ["/usr/bin/cat"]

[candidate]
argv = ["/usr/bin/tee"]

[[cases]]
id = "copy-stdin"
stdin = "input.txt"
stdout_mode = "exact"
required = true
"#;

fn init(path: &Path) -> Result<()> {
    let parent = path.parent().context("config path has no parent")?;
    let fixture = parent.join("ferrify-fixtures/input.txt");
    for existing in [path, fixture.as_path()] {
        ensure!(
            !existing.try_exists()?,
            "refusing to overwrite {}",
            existing.display()
        );
    }
    evidence::write_artifact(&fixture, false, |file| {
        file.write_all(b"Ferrify. Verify. Optimise.\n")?;
        Ok(())
    })?;
    evidence::write_artifact(path, false, |file| {
        file.write_all(EXAMPLE)?;
        Ok(())
    })?;
    println!("Wrote {} and {}", path.display(), fixture.display());
    Ok(())
}

fn run(cli: Cli) -> Result<i32> {
    let command = match cli.command {
        Operation::Setup(args) => return setup::command(args),
        Operation::Workflow(args) => return workflow::command(args, &cli.config),
        Operation::Init => {
            init(&cli.config)?;
            return Ok(0);
        }
        command => command,
    };
    let config = Config::load(&cli.config)?;
    match command {
        Operation::Init | Operation::Setup(_) | Operation::Workflow(_) => unreachable!(),
        Operation::Record => {
            record::record(&config)?;
            println!(
                "Recorded {} cases in {}",
                config.cases.len(),
                config.results_dir.display()
            );
            Ok(0)
        }
        Operation::Verify => {
            let result = verify::verify(&config)?;
            for case in &result.cases {
                println!("{} {:?}", case.id, case.status);
            }
            println!(
                "Evidence {}",
                config.results_dir.join("verification.json").display()
            );
            Ok(result.exit_code())
        }
        Operation::Bench { warmups, runs } => benchmark::bench(&config, warmups, runs),
        Operation::Gate {
            holdout_config,
            benchmark_config,
        } => gate::gate(
            &config,
            holdout_config.as_deref(),
            benchmark_config.as_deref(),
        ),
        Operation::Report {
            holdout_config,
            benchmark_config,
        } => report::report(
            &config,
            holdout_config.as_deref(),
            benchmark_config.as_deref(),
        ),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => ExitCode::from(u8::try_from(code).expect("CLI exit code must fit in u8")),
        Err(error) => {
            eprintln!("ferrify: {error:#}");
            ExitCode::from(2)
        }
    }
}
