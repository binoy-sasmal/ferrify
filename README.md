# Ferrify

**Ferrify. Verify. Optimise.**

Ferrify is a Linux CLI and portable agent skill for verifying native Rust migrations. It records observable behavior from the original executable, finds differences in a candidate and measures runtime and peak RSS on workloads whose outputs match. The [csv-diff case study](case-studies/csv-diff/COMPATIBILITY.md) ports a scoped subset of Simon Willison's Python CLI.

## Install and try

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

The pinned original is `csv-diff` 1.2 at `26903b74eefcd65be761810f51b0e55c033bde66`. The 48 public cases cover CSV, TSV, scoped delimiter inference, keys and duplicate handling, text and structured JSON, schema changes, help, version and usage errors. Read the matrix for traceback exclusions and stretch options. [Compatibility contract](case-studies/csv-diff/COMPATIBILITY.md) · [Benchmark protocol](case-studies/csv-diff/benchmarks/README.md)

The original independent holdout run remains archived with its seal. The commands above replay the now-disclosed suite and generate fresh operational evidence for a new build. [Holdout evidence](reports/holdout/README.md)

Reproduce the supplemental seeded split from the same checkout with the original already set up.

```bash
python3 case-studies/csv-diff/generated/generate.py
generated=case-studies/csv-diff/generated/ferrify.toml
target/release/ferrify record --config "$generated"
target/release/ferrify verify --config "$generated"
```

## Results

The audited release candidate passed **48/48 public**, **22/22 disclosed holdout replay** and **120/120 seeded** cases. Its release gate passed with full structural JSON comparison and 10 measured runs per side on all three workloads. The original candidate’s independent first pass remains archived. [Release audit](AUDIT.md) · [Original holdout](reports/holdout/README.md)

| Workload | Median wall time, Python → Rust | Median peak RSS, Python → Rust | Speedup |
| --- | ---: | ---: | ---: |
| 1k rows, unchanged | 587.6 → 27.1 ms | 19,676 → 2,678 KiB | 21.69× |
| 10k rows, mixed | 726.6 → 72.6 ms | 33,754 → 8,268 KiB | 10.01× |
| **100k rows, mixed** | **1,655.5 → 512.1 ms** | **173,266 → 64,010 KiB** | **3.23×** |

The primary workload used **63.06% lower median peak RSS**. These measurements include startup and structurally equivalent full JSON output. They describe keyed CSV workloads on one warm-cache Ubuntu WSL2 machine with files on the Windows-mounted drive. [Audited gate report](reports/release-audit/gate.md) · [Audited raw samples](reports/release-audit/benchmarks.json) · [Historical results](reports/README.md) · [Release notes](RELEASE_NOTES.md)

## Architecture and limitations

The runner launches explicit argument vectors, clears its environment, drains both output pipes and enforces a deadline and per-stream limits. It uses safe Linux process-group APIs for cleanup. Run trusted programs. SHA-256 binds evidence to the config, fixture files, executables and declared inputs. Re-record after relocating path-sensitive fixtures or changing empty directories used by tests. A finite corpus supports the cases it exercises. [Architecture decisions](docs/decisions.md) · [Third-party notices](THIRD_PARTY_NOTICES.md) · [Release audit](AUDIT.md)
