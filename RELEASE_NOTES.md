# Ferrify v0.1.0

- Native Linux CLI with `init`, `record`, `verify`, `bench`, `gate` and `report`. It supports exact binary and structural JSON comparisons, bounded concurrent pipe capture, controlled subprocess environments and SHA-256 evidence validation.
- Portable `ferrify` Agent Skill used in a real, isolated Codex migration workflow. The public oracle and a separately authored holdout were sealed before implementation.
- Native Rust port of the frozen `csv-diff` 1.2 CLI scope. The port passed 48 public cases, all 22 first-pass independent holdout cases and 120 seeded cases. The reference's upstream suite passed 24 Python tests.
- Three measured workloads verified equivalent output. On the primary 100k mixed workload, median runtime was 2.93× faster and median peak RSS was 63.05% lower than the original. The `gate` command passed all recorded release checks. [Migration report](reports/migration.md) · [Raw samples](reports/benchmarks.json)

Run the CLI on Linux x86-64 or WSL2. Case matching covers the declared CSV and TSV behavior, including representative exact diagnostics. JSON input, `--show-unchanged`, `--extra`, ambiguous dialects and Python traceback parity remain outside the case study. [Compatibility contract](case-studies/csv-diff/COMPATIBILITY.md)

The project is Apache-2.0. Linux CI is configured. See the [README](README.md) for reproduction and the [migration trace](case-studies/csv-diff/MIGRATION.md) for implementation choices and repair iterations.

The clean-checkout run reproduced all gates and measured 2.93× speedup and 62.97% lower median peak RSS on the primary workload. The optional paired experiment scored both candidates at 48/48 public and 22/22 holdout. [Reproduction results](reports/reproduction.md) · [Paired experiment](reports/agent-experiment/README.md)
