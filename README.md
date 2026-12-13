# Ferrify

**Ferrify. Verify. Optimise.**

Ferrify is a Linux CLI and portable agent skill for verifying native Rust migrations. It records observable behavior from the original executable, finds differences in a candidate and measures runtime and peak RSS on workloads whose outputs match.

## Multi-agent workflow (v0.2 development)

Ferrify assigns and tracks tasks, freezes the evaluation contract, runs the audited verification and benchmark engine, and evaluates the final gate. Codex and Claude Code supply native subagents for analysis, test design, implementation, verification, optimisation and review. A host invokes each role and submits its handoff. The Rust controller runs without provider credentials.

```bash
cargo install --locked --path crates/ferrify
ferrify setup --host all --dry-run
ferrify setup --host codex          # or --host claude-code
```

Start a new host session at the project root and invoke `ferrify-migration` with a pinned CLI and a compatibility scope. Check the host validation status and workflow examples before use. [Host setup](docs/hosts-v0.2.md) · [Workflow protocol](docs/workflow-v0.2.md) · [New strip-tags scope](case-studies/strip-tags/SCOPE.md)

The v0.2 case study pins Simon Willison's `strip-tags` 0.6. Its two Rust ports cover scoped HTML text extraction, whitespace minification, stdin and regular files, and selected CLI diagnostics. The HTML5 DOM port is the default. Arbitrary malformed HTML, alternate encodings and custom CSS selectors are outside the frozen scope. [Full strip-tags compatibility matrix](case-studies/strip-tags/SCOPE.md)

Codex and Claude Code both completed the ten-stage controller workflow with native subagents and passed all eight deterministic acceptance checks. Each port passed **41/41 public cases** and **20/20 fresh independent first-pass cases**. The follow-up reused the original native candidate sources and preserved the original deadline-limited runs and first-pass evidence. [Controller receipts](reports/strip-tags-v0.2-followup/controller-runs.json)

On the verified 10,000-article WSL2 workload, the default Codex port measured **55.73× speedup** and **67.82% lower median peak RSS**. The Claude Code buffered port measured **213.28× speedup** and **94.99% lower median peak RSS**. Both used the same Rust release settings and each was measured against its own paired run of the pinned Python reference. [Case-study results, raw samples and limitations](reports/strip-tags-v0.2-followup/README.md) · [Audit](AUDIT_V0.2.md)

## Audited v0.1 results

On the verified **100k-row mixed workload**, the Rust port ran **3.23× faster** and used **63.06% less median peak RSS** than the pinned Python reference.

| Workload | Median wall time, Python → Rust | Median peak RSS, Python → Rust | Speedup |
| --- | ---: | ---: | ---: |
| 1k rows, unchanged | 587.6 → 27.1 ms | 19,676 → 2,678 KiB | 21.69× |
| 10k rows, mixed | 726.6 → 72.6 ms | 33,754 → 8,268 KiB | 10.01× |
| **100k rows, mixed** | **1,655.5 → 512.1 ms** | **173,266 → 64,010 KiB** | **3.23×** |

The audited build passed **48/48 public**, **22/22 disclosed holdout replay**, and **120/120 seeded** cases. The original candidate’s independent first pass remains archived. The benchmark includes startup and verifies structurally equivalent full JSON output. It covers keyed CSV on one warm-cache Ubuntu WSL2 machine, with files on the Windows-mounted drive and ten measured runs per side per workload. [Release audit](AUDIT.md) · [Raw samples](reports/release-audit/benchmarks.json) · [Original holdout](reports/holdout/README.md)

## Compatibility scope

The Python reference is `csv-diff` 1.2 at `26903b74eefcd65be761810f51b0e55c033bde66`. The port covers CSV and TSV, scoped delimiter inference, keys and duplicate handling, row and column changes, exact text, structural JSON and selected help, version and usage diagnostics. JSON input, `--show-unchanged`, `--extra`, ambiguous dialects and Python traceback parity are outside the frozen scope. [Full compatibility matrix](case-studies/csv-diff/COMPATIBILITY.md)

## Quick start

Use Linux x86-64 or WSL2 with a C linker and Rustup. The repository pins Rust 1.91.1. Run these commands from the repository root.

```bash
cargo install --locked --path crates/ferrify
demo=$(mktemp -d)
ferrify init --config "$demo/ferrify.toml"
ferrify record --config "$demo/ferrify.toml"
ferrify verify --config "$demo/ferrify.toml"
ferrify gate --config "$demo/ferrify.toml"
ferrify report --config "$demo/ferrify.toml"
```

The example sends identical stdin to `/usr/bin/cat` and `/usr/bin/tee`. Results appear under `$demo/ferrify-results`. For your own migration, replace the explicit executable paths and case arguments. Use `{{fixtures}}` for file operands. Keep one fixture directory per split. `record` refuses to overwrite an existing snapshot. Use a fresh results directory for a new contract.

| Command | Behavior |
| --- | --- |
| `init` | Write a sample config and stdin case |
| `record` | Capture the original twice per case and reject unstable outputs |
| `verify` | Compare exit or signal, stdout and stderr. Write per-case JSON evidence |
| `bench` | Verify each workload, then sample wall time and peak RSS sequentially |
| `gate` | Validate current required evidence. Supply both supplemental configs for the case study release gate |
| `report` | Generate Markdown and JSON summaries from current evidence |

Exit statuses are `0` for success, `1` for a failed comparison or gate, and `2` for invalid input, stale or missing evidence, unsupported platform or an infrastructure failure. The [case-study config](case-studies/csv-diff/ferrify.toml) shows both comparator modes. Text and stderr use exact bytes. JSON comparison ignores object key order, preserves array order and rejects duplicate keys or malformed JSON.

## Architecture

Ferrify records the original executable as a reference, compares the candidate’s termination and output, then benchmarks matching workloads. The gate checks the saved evidence, which SHA-256 binds to the config, fixture files, executables and declared inputs. The Linux runner launches explicit argument vectors, clears its environment, drains both output pipes and enforces a deadline and per-stream limits using safe process-group APIs. Run trusted programs. Re-record after relocating path-sensitive fixtures or changing empty directories used by tests. [Architecture decisions](docs/decisions.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)

## Use the agent skill

In Codex, invoke `$ferrify` from this repository or explicitly ask the agent to read and follow `.agents/skills/ferrify/SKILL.md`. Agents that use the Agent Skills format can load that directory. The skill has a migration template and verification and benchmarking references. Ferrify compares termination, stdout, and stderr. Verify file outputs and other side effects separately when your contract includes them. Apply your local skill review before installing it in another discovery directory. [Ferrify skill](.agents/skills/ferrify/SKILL.md)

## Reproduce the case study

Install CPython 3.12 and use GNU `/usr/bin/time` for benchmarks. The original CLI bootstraps into a local virtual environment with hash-locked wheels. Set `PYTHON=python3.12` for the bootstrap if `python3` points to another version. Start from a fresh checkout.

```bash
cargo build --workspace --release --locked
bash scripts/bootstrap-reference.sh
python3 scripts/check-reference-freeze.py
public=case-studies/csv-diff/ferrify.toml
holdout=reports/holdout/ferrify.toml
bench=case-studies/csv-diff/benchmarks/ferrify.toml
target/release/ferrify record --config "$public"
target/release/ferrify verify --config "$public"
target/release/ferrify record --config "$holdout"
python3 reports/holdout/check-freeze.py --compare reports/holdout/results/reference.json
target/release/ferrify verify --config "$holdout"
python3 case-studies/csv-diff/benchmarks/generate.py
target/release/ferrify bench --config "$bench" --warmups 3 --runs 10
target/release/ferrify gate --config "$public" --holdout-config "$holdout" --benchmark-config "$bench"
target/release/ferrify report --config "$public" --holdout-config "$holdout" --benchmark-config "$bench"
```

The commands above replay the now-disclosed holdout and generate fresh evidence for a new build. [Holdout seal](reports/holdout/README.md) · [Benchmark protocol](case-studies/csv-diff/benchmarks/README.md)

Reproduce the supplemental seeded split from the same checkout with the original already set up.

```bash
python3 case-studies/csv-diff/generated/generate.py
generated=case-studies/csv-diff/generated/ferrify.toml
target/release/ferrify record --config "$generated"
target/release/ferrify verify --config "$generated"
```

## Paired agent experiment

The original Ferrify-assisted and baseline agents produced separate Rust ports. Both passed the same 48 public and 22 holdout cases. On the 100k workload, the original assisted binary measured 454.81 ms and 63,994 KiB, and the baseline measured 576.94 ms and 72,432 KiB. These were separate benchmark sessions for one pair, with different implementations, workflows and timing boundaries. The measurements describe the two binaries and cannot isolate the effect of using Ferrify. [Experiment report](reports/agent-experiment/README.md) · [Release notes](RELEASE_NOTES.md)
