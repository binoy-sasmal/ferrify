# Ferrify

**Ferrify. Verify. Optimise.**

Ferrify is an **agent-agnostic multi-agent software migration framework** for producing and verifying native Rust ports. Its portable orchestration skill delegates work to native Codex or Claude Code subagents. A shared Rust controller tracks each migration, verifies behavior against the pinned original executable, and measures runtime and peak memory on matching outputs.

## Key Results

| Completed evaluation | Key result |
| --- | --- |
| `csv-diff` Python → Rust, v0.1 audit | **3.23× speedup** and **63.06% lower median peak RSS** on 100k mixed rows. **48/48 public**, **22/22 disclosed holdout replay**, **120/120 seeded**. |
| `csv-diff` standalone vs. Ferrify-assisted agent, v0.1 | Both original ports passed **48/48 public** and **22/22 independent first-pass holdout** cases. On 100k rows the assisted port measured **454.81 ms / 63,994 KiB**, and the standalone port **576.94 ms / 72,432 KiB**. |
| `strip-tags` Codex and Claude Code migrations, v0.2 | Both completed the controller workflow and passed **41/41 public** and **20/20 fresh independent first-pass** cases. On 10k articles, the Codex DOM port measured **55.73× speedup** and **67.82% lower RSS** against its paired Python samples. The Claude Code buffered port measured **213.28×** and **94.99% lower RSS** against its paired samples. |

Compatibility claims are limited to the frozen case-study scopes. The cross-host study establishes workflow support on both hosts. Its two implementations and separate measurement sessions cannot establish a controlled model ranking. [Experimental Evaluation](#experimental-evaluation)

![Python-to-Rust migration results. csv-diff measured 3.23× speedup and 63.06% lower median peak RSS. The strip-tags Codex HTML5 DOM port measured 55.73× and 67.82%, and the Claude buffered parser measured 213.28× and 94.99%. Each comparison uses its original Python implementation.](docs/assets/python-to-rust-migration-results.svg)

The **`strip-tags` — Codex / HTML5 DOM** port ships by default because it matched more supplemental behavioural probes. The **`strip-tags` — Claude / buffered parser** port is retained as the faster comparison implementation. [Matched-profile results and parser review](reports/strip-tags-v0.2-followup/README.md#matched-release-profile-measurements)

## Architecture

![Ferrify system architecture. A migration runs on either Codex or Claude Code. The orchestrator delegates worker claims to a matching native role. The Rust controller runs verification and benchmarking, records evidence and accepts a port only after the final gate passes.](docs/assets/architecture.svg)

*System architecture.* A single coding-agent host runs the orchestration skill and supplies native worker sessions. The Rust controller owns task claims, runs deterministic checks and binds acceptance to the frozen candidate and its evidence. Each migration run has one active claim at a time. `ferrify report` generates the migration reports from saved evidence. [Workflow and trust boundary](docs/workflow-v0.2.md)

## Specialised Agent Roles

| Native role | Responsibility |
| --- | --- |
| Analyst | Inspects the pinned source and proposes the compatibility scope and migration plan. |
| Test Designer | Prepares public cases, reference observations and workloads for the frozen test contract. |
| Migrator | Implements and repairs the native Rust candidate in the assigned worktree. |
| Verifier | Checks the scoped behaviour, records counterexamples and prepares verification and measurement handoffs for the controller. |
| Optimizer | Profiles the verified candidate and may change or retain it based on runtime and memory evidence. |
| Reviewer | Independently reviews the frozen candidate and coordinates holdout delivery. The controller runs the committed holdout. |

The host's root session acts as Orchestrator. Only the claimed Migrator or Optimizer may change the candidate. [Canonical agent definitions](agents/)

## Migration Workflow

![Ten-stage Ferrify workflow from Analyze to Finalize. A public compatibility failure can enter a bounded Migrator repair and return to Verify. Only a passing deterministic final gate reaches Verified Migration Completed.](docs/assets/migration-workflow.svg)

*Migration workflow.* The numbered stages show the successful path. A failed public Verify can enter a separate `Repair` claim while budget remains. The Migrator submits a changed candidate, then the controller returns to Verify. Finalize reaches completion only when the deterministic gate passes. [Stage and recovery rules](docs/workflow-v0.2.md)

## Quick Start

Use Linux x86-64 or WSL2 with Git, Rustup and a C linker. The release pins Rust 1.91.1. Install the CLI from the release checkout.

```bash
git clone --branch v0.2.0 https://github.com/binoy-sasmal/ferrify.git
cd ferrify
cargo install --locked --path crates/ferrify
ferrify --version
```

For a multi-agent migration, prepare a project with a pinned original, a compatibility contract and `migration.toml`. Preview the project-local files, review the skill under your local installation policy, and set up your host.

```bash
ferrify setup --host all --project /path/to/project --dry-run
ferrify setup --host codex --project /path/to/project
# For Claude Code, use --host claude-code.
```

Start a fresh session in that project with the request “Use `ferrify-migration` and its native subagents to migrate the pinned CLI in `migration.toml`.” The direct verification CLI and the original single-agent `ferrify` skill remain available. [Host setup](docs/hosts-v0.2.md) · [Workflow config and handoffs](docs/workflow-v0.2.md) · [Single-agent skill](.agents/skills/ferrify/SKILL.md)

Try the verification engine without a coding-agent host.

```bash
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

## Experimental Evaluation

### `csv-diff` Python to Rust · v0.1 release audit

The audited Rust port of `csv-diff` 1.2 passed **48/48 public**, **22/22 disclosed holdout replay**, and **120/120 seeded** cases. The scope covers keyed CSV and TSV, row and column changes, text, structural JSON output and selected diagnostics. The benchmark checked complete, structurally equivalent JSON output on all three workloads. The medians include startup and use ten measured repetitions per side with warm caches on one Ubuntu WSL2 machine. The original candidate's independent first pass is archived separately. [Compatibility matrix](case-studies/csv-diff/COMPATIBILITY.md) · [Audit](AUDIT.md) · [Raw measurements](reports/release-audit/benchmarks.json) · [Original holdout](reports/holdout/README.md) · [Reproduction](#reproduce-csv-diff)

| Workload | Median wall time, Python → Rust | Median peak RSS, Python → Rust | Speedup |
| --- | ---: | ---: | ---: |
| 1k rows, unchanged | 587.61 → 27.09 ms | 19,676 → 2,678 KiB | 21.69× |
| 10k rows, mixed | 726.57 → 72.58 ms | 33,754 → 8,268 KiB | 10.01× |
| 100k rows, mixed | 1,655.53 → 512.08 ms | 173,266 → 64,010 KiB | 3.23× |

### Standalone agent vs. Ferrify-assisted agent · v0.1 paired experiment

Two Codex agents implemented the same frozen `csv-diff` scope. The assisted agent used Ferrify's skill and CLI. The standalone agent used its own comparison script, upstream tests and exploratory cases. Both original binaries passed **48/48 public**, **22/22 independent first-pass holdout**, and **3/3 workload output checks**.

| Workload | Assisted Rust median ms / KiB | Standalone Rust median ms / KiB |
| --- | ---: | ---: |
| 1k rows, unchanged | 22.10 / 2,688 | 24.78 / 2,896 |
| 10k rows, mixed | 60.31 / 8,294 | 67.28 / 9,226 |
| 100k rows, mixed | 454.81 / 63,994 | 576.94 / 72,432 |

On 100k rows the assisted binary measured **21.17% lower median wall time** and **11.65% lower median peak RSS** in this single pair. The implementations, workflows and timing boundaries differed, and benchmark sessions began about 25 minutes apart. Exact model builds and token counts were unavailable. The observed difference cannot isolate Ferrify's effect or establish faster agent completion. [Experiment archive and traces](reports/agent-experiment/README.md) · [Assisted raw samples](reports/benchmarks.json) · [Standalone raw samples](reports/agent-experiment/baseline-benchmarks.json)

![Standalone and Ferrify-assisted Codex agent results for csv-diff at 100k mixed rows. The standalone Rust binary measured 576.94 ms and 72,432 KiB. The assisted Rust binary measured 454.81 ms and 63,994 KiB, 21.17% lower execution time and 11.65% lower RSS. Both passed 70 of 70 compatibility cases.](docs/assets/standalone-vs-ferrify-assisted-agent.svg)

Both implementations passed **70/70 compatibility cases**. This was one paired experiment measured in separate sessions. The results describe these binaries, and causal effects of Ferrify or multi-agent execution remain unmeasured.

### Codex and Claude Code · v0.2 cross-host multi-agent migration

Both hosts produced separate `strip-tags` 0.6 ports. Follow-up controller runs reused those source trees, completed nine native stages and deterministic Finalize, and passed all **8/8** final checks per port. Each port passed **41/41 public** and **20/20 fresh independent first-pass** cases. The earlier expired runs and their first-pass results remain archived. The evaluator kept holdout inputs separate by workspace convention on a shared filesystem. [Compatibility matrix](case-studies/strip-tags/SCOPE.md) · [Original migrations](reports/strip-tags-v0.2/README.md) · [Follow-up receipts](reports/strip-tags-v0.2-followup/controller-runs.json) · [Audit](AUDIT_V0.2.md)

| Port on 10k articles | Median wall time, Python → Rust | Median peak RSS, Python → Rust | Speedup | Lower RSS |
| --- | ---: | ---: | ---: | ---: |
| Codex HTML5 DOM (default) | 7,268.787 → 130.439 ms | 105,440 → 33,928 KiB | 55.73× | 67.82% |
| Claude Code buffered parser | 7,716.127 → 36.179 ms | 105,302 → 5,278 KiB | 213.28× | 94.99% |

All three generated benchmark workloads matched the Python output exactly for both ports. Both Rust builds used identical release settings. Timings come from separate sessions on the same WSL2 host, with each port compared to its own paired Python samples. The DOM remains the default based on the independent parser review. Scope excludes arbitrary malformed HTML, alternate encodings and custom CSS selectors. [All workloads and reproduction](reports/strip-tags-v0.2-followup/README.md) · [Codex raw samples](reports/strip-tags-v0.2-followup/codex-benchmark.json) · [Claude Code raw samples](reports/strip-tags-v0.2-followup/claude-benchmark.json)

### Deferred evaluation

The optional v0.2 comparison of standalone, single-agent Ferrify and multi-agent Ferrify was deferred. The v0.1 paired study and the v0.2 cross-host study are the completed agent evaluations.

## Reproducibility and Evidence

Regenerate both result charts directly from the archived JSON with `python3 docs/assets/generate-results-charts.py`. Add `--check` to verify the committed SVGs. [Chart generator](docs/assets/generate-results-charts.py)

### Reproduce `csv-diff`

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

### Reproduce `strip-tags`

Follow the pinned reference and benchmark instructions in the case study. [strip-tags setup and reproduction](case-studies/strip-tags/README.md) · [Ferrify v0.2.0 release notes](RELEASE_NOTES_V0.2.md) · [Ferrify v0.1.0 release notes](RELEASE_NOTES.md)

## Limitations and Documentation

The Linux runner uses explicit argument vectors, bounded output capture and process-group deadlines. The final gate ties verification and timing to the frozen candidate and inputs, including the evaluator's holdout commitment. Verify filesystem effects separately when the contract includes them. Separate worktrees provide procedural separation within a shared filesystem. [Workflow and trust boundary](docs/workflow-v0.2.md) · [Execution architecture decisions](docs/decisions.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)
