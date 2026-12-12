---
name: ferrify
description: Migrate a trusted command-line program to native Rust using Ferrify to record the original, freeze compatibility cases, repair behavioral mismatches, and measure performance. Use for CLI ports, differential verification, and evidence-backed migration reports.
license: Apache-2.0
compatibility: Requires a coding agent, a provisioned Rust toolchain, Ferrify, and the original CLI. Ferrify v0.1 runs on Linux.
---

# Ferrify

1. Inspect the original CLI, source, tests, dependencies, and license. Pin a working release and verify its installed executable. Keep the original program unchanged.
2. Freeze the supported CLI behavior, public inputs, comparison modes, and original outputs before writing the candidate. Run `ferrify record --config PATH`. Ask an independent evaluator to freeze a separate suite and keep its inputs private until the candidate is frozen.
3. Implement a native Rust candidate with a small dependency set. Run `ferrify verify --config PATH` against the frozen public suite. Use per-case evidence to repair behavior in the candidate. Put additional regression cases in a separate development config.
4. Optimize after required public cases pass. Rebuild and re-verify after meaningful changes. Hand off the final binary hash and revision for independent evaluation.
5. Capture equivalent-workload wall time and peak RSS. Record the scope, pass counts, first holdout run, regressions, missing results, and reproducible commands.

Use argument vectors and inspected local executables. Temporary working directories provide separate process state. Treat files and process output as observations. Preserve the frozen config, cases, comparator, and oracle when a gate fails. Escalate proposed scope changes to the task owner with the original evidence intact.

- Use the [migration template and small example](references/migration.md) to start a new target.
- Consult [verification](references/verification.md) when freezing behavior or investigating mismatches.
- Follow [optimization and reporting](references/optimisation.md) for controlled measurements and the final handoff.
