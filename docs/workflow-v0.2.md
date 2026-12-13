# Workflow controller

The host runs the orchestration skill and native workers. The Rust controller manages the durable task protocol, invokes the local verification and benchmark engine, and accepts a candidate when its final gate passes. The host talks to the controller through the CLI and submits artifact-backed results for its claims. [Architecture overview](../README.md#architecture)

```mermaid
flowchart LR
    Host[Codex or Claude Code root] -->|Native delegation| Worker[Specialised host subagent]
    Worker -->|Artifact-backed handoff| Host
    Host -->|Claim and submit| Controller[Rust workflow controller]
    Controller -->|Record, verify, benchmark, gate| Engine[Audited execution engine]
    Controller -->|Atomic checkpoint and events| Evidence[Run directory]
```

For `migration.toml`, use workspace-relative paths for the engine configs. The existing [verification config](../case-studies/strip-tags/public.toml) and [benchmark config](../case-studies/strip-tags/benchmarks/ferrify.toml) illustrate the engine schemas. Before implementation, ask an independent evaluator to prepare its own required cases, and record its commitment with `ferrify workflow fingerprint --config evaluator/holdout.toml`. Run this from the workspace that will own the evidence, or its evaluator-controlled equivalent.

For `strip-tags`, follow the [case study setup](../case-studies/strip-tags/README.md) to bootstrap the original, generate workloads, check the frozen hashes and install the archived public oracle before `init`. The controller replays the archived observations during `Prepare`.

```toml
schema_version = 1
run_id = "example-codex"
host = "codex"  # or claude-code
source_revision = "868072957a9502a741b1ca947a992a988f58dc2e"
public_config = "case-studies/strip-tags/public.toml"
benchmark_config = "case-studies/strip-tags/benchmarks/ferrify.toml"
# Set both holdout_config and holdout_commitment for final acceptance.
minimum_speedup = 1.5
minimum_rss_reduction_pct = 25.0
max_repairs = 3
max_optimisations = 2
```

```bash
mkdir -p local-runs
ferrify workflow init --config migration.toml --run local-runs/demo
ferrify workflow next --run local-runs/demo
ferrify workflow claim --run local-runs/demo --task analyze-001
ferrify workflow submit --run local-runs/demo --result handoffs/analyze-001.json
ferrify workflow status --run local-runs/demo
ferrify workflow history --run local-runs/demo
```

Pass the claimed JSON to the matching worker with only its allowed scope. The `submit` result is a versioned handoff with a hash for each referenced artifact. The analyst's handoff references a separate `analysis.json` with `source_revision`, `scope`, `license`, and `plan` strings. A reviewer’s `review.json` carries the frozen `candidate_id` and `findings` array. Findings carry `severity`, `resolved`, and `detail`. A `passed` handoff requests validation. The controller performs the acceptance commands and records its own evidence. [Handoff contract](../skills/ferrify-migration/references/handoffs.md)

Only one task can claim a run at a time. The checkpoint uses an exclusive OS file lock and atomic replacement. An interrupted writer must stop before `ferrify workflow resume --run local-runs/demo --abandon 'host session stopped'` frees the claim. The controller enforces its own deadlines and attempt counts. The host controls worker termination. Keep the failed run and its first-pass evidence if the evaluation has started. A disclosed holdout needs a fresh evaluator commitment for a new independent attempt.

Submit each completed native handoff in the same orchestration pass that collects it. A native spawn receipt establishes that the host launched a worker. Require a successful terminal host event and a result for the exact active claim before submission. A run that has exhausted its wall-clock budget stays terminal. An unexpired abandoned attempt has a new attempt number, which prevents a delayed handoff from the former attempt from advancing state. Final gate receipts are attempt-scoped, so a failed checkpoint write can leave a receipt intact while a later eligible attempt recomputes the gate. [Deadline incident and regression tests](v0.2-deadline-review.md)

The contract hashes the pinned public cases, comparator, oracle observations and workload inputs. It records the evaluator's commitment even when the evaluator keeps the files outside the candidate workspace. Deliver the committed holdout to its configured path only after candidate freeze. Review and finalization check it against that commitment. Candidate identity covers the configured executable and declared inputs. A trusted orchestrator and independent reviewer still inspect the declared provenance, dependencies and native build. Paths, locks, hashes and role instructions enforce workflow checks within the local trust boundary. Separate worktrees keep working files apart. Use OS-level isolation or separately controlled environments for stronger holdout access control, and disclose when a holdout is private by convention.

## Design choices

- The controller runs one serial claim at a time per run. This keeps candidate writers exclusive, checks and state transitions together, and recovery explicit. Assign concurrent migrations separate worktrees. A host may delegate unrelated analysis outside a claimed run with its normal tools.
- Baseline uses the audited engine immediately after the first public pass. This measures the pinned reference and the initial compatible candidate under the same output checks and sample protocol used for the final candidate.
- A failed optimisation re-verification ends the run and retains its previous evidence. Restoring a compatible version requires a fresh recorded run. Interrupted holdout execution also preserves first-pass state and requires a separately committed evaluation before another independent attempt.
- The case-study target keeps native migration code and its dependencies in a standalone manifest. Core Ferrify has no provider dependencies and retains its v0.1 runner, comparators and evidence schemas.
