# Application Evidence: Ferrify

This is a routing document for job-application work. `README.md`, `AUDIT.md`,
`AUDIT_V0.2.md`, the source and the committed reports remain authoritative.

## Status

Complete. v0.2.0 is tagged and released (`RELEASE_NOTES_V0.2.md`); the v0.2 audit
(`AUDIT_V0.2.md`) records its findings, release gates and measurements.

## What it demonstrates

- A multi-agent software migration workflow that runs on both Codex and Claude Code
  native subagents, with six specialised roles under a root-session Orchestrator.
- A Rust workflow controller: one serial task claim per run, atomic file-locked
  checkpoints, deadlines, attempt counts and a bounded repair budget.
- Differential testing of a port against the pinned original executable (exit status,
  stdout, stderr, structural JSON comparison).
- Frozen test contracts with public, independent first-pass holdout and seeded splits,
  and a deterministic final gate bound to the frozen candidate.
- Paired wall-time and peak-memory benchmarking against the original Python program.

## Evidence map

| Claim area | Verify here |
|---|---|
| Key results and measurements | `README.md#key-results`, `README.md#experimental-evaluation` |
| Agent roles | `README.md#specialised-agent-roles`, `agents/` |
| Workflow stages, claims, checkpoints, trust boundary | `docs/workflow-v0.2.md`, `crates/ferrify/src/workflow/` |
| Host setup for Codex and Claude Code | `docs/hosts-v0.2.md`, `crates/ferrify/src/setup.rs` |
| Design decisions | `docs/decisions.md` |
| csv-diff (v0.1) audit and holdout | `AUDIT.md`, `reports/holdout/README.md`, `reports/release-audit/benchmarks.json` |
| strip-tags (v0.2) cross-host results | `AUDIT_V0.2.md`, `reports/strip-tags-v0.2-followup/README.md`, `reports/strip-tags-v0.2-followup/controller-runs.json` |
| Tests and CI | `crates/ferrify/tests/`, `.github/workflows/ci.yml` |
| Limitations | `README.md#limitations-and-documentation`, compatibility scopes in `case-studies/*/` |

## Safe application framing

- "Six specialised agent roles" (Analyst, Test Designer, Migrator, Verifier, Optimizer,
  Reviewer), coordinated by the host session as Orchestrator.
- "Ran end to end on both Codex and Claude Code": both hosts completed the controller
  workflow and the final gate in the v0.2 follow-up runs.
- "Every Rust port passed all public and independently held-out test cases": csv-diff
  48/48 public and 22/22 holdout; each strip-tags port 41/41 public and 20/20 holdout.
- Speed and memory: quote the default (HTML5 DOM) strip-tags port, 55.73× faster with
  67.82% lower median peak RSS on the 10,000-article workload, against its paired
  Python samples. Keep the workload attached to the number.
- Compatibility holds within each case study's frozen scope.

## Unsupported claims

- "Up to 55.73×": the buffered-parser port measured higher; 55.73× is the default port.
- The 213.28× buffered-parser figure as the headline result.
- That Ferrify made an agent faster or better: the v0.1 assisted-vs-standalone pair
  cannot isolate Ferrify's effect (README states this).
- A ranking of Codex against Claude Code: separate implementations and sessions.
- General Python-to-Rust compatibility beyond the frozen scopes (for example arbitrary
  malformed HTML, alternate encodings).
- OS-level isolation of held-out inputs: separation was by workspace convention.
- Production use, external users, or a deployed service.

## Verification rule

Recheck `README.md` and the relevant audit before using any number or status claim, and
run `cargo test --workspace --locked` before quoting a test count. Record the current
repository commit in the application analysis instead of hard-coding it here.
