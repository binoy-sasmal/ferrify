---
name: ferrify-migration
description: Drive a Ferrify migration by delegating claimed tasks to native host subagents and submitting their verified handoffs. Use for multi-agent Rust ports with scoped compatibility and performance evidence.
license: Apache-2.0
compatibility: Requires Ferrify v0.2 on Linux or WSL2 and a host with native subagent support.
---

# Ferrify multi-agent migration

1. Confirm the selected host can launch distinct native workers. Start from the project with its host definitions loaded. Use the `ferrify-` native name for each worker role in a claim. Record which invocation method actually ran. If the host cannot delegate, report a blocker. An explicitly requested single-agent run uses the `ferrify` skill or the direct `record`, `verify`, and `bench` commands.
2. Read the migration configuration, the pinned source provenance, and the ownership boundaries. Run `ferrify workflow init --config migration.toml --run RUN_DIR`. In an existing run, inspect `ferrify workflow status --run RUN_DIR` and `ferrify workflow resume --run RUN_DIR` before claiming work.
3. Use `ferrify workflow next --run RUN_DIR` to inspect eligible tasks and `ferrify workflow claim --run RUN_DIR --task TASK_ID` to reserve one. Give the worker its full claim and canonical role instructions. Keep candidate writes exclusive to the claimed Migrator or Optimizer. Keep the public lock and the reference read-only after freeze, and keep held-out inputs in the evaluator's controlled environment until candidate freeze.
4. Require the worker to return an artifact-backed handoff for that exact claim. Record any execution ID the host actually returns. Submit the handoff with `ferrify workflow submit --run RUN_DIR --result HANDOFF_PATH`. A reported pass is a request for validation. The controller validates evidence against the current run. See [handoffs](references/handoffs.md).
5. Follow the next eligible task and the recorded attempt budgets. Keep counterexamples and earlier evidence. Verify before timing, reverify after candidate changes, and use independent evaluation only after the final candidate is frozen. If interrupted, inspect the run history, explicitly abandon the abandoned claim with a reason, and wait for any active writer before claiming replacement work.
6. Submit final evidence only after the Rust engine has checked the exact candidate and workload set. Summarize actual native invocations, verification and benchmark results, held-out exposure, limits, and terminal status. `ferrify workflow history --run RUN_DIR` gives the controller events. Treat local history as evidence of recorded transitions and host metadata as host-reported.
