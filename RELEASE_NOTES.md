# Ferrify v0.1.0

- Native Linux CLI with `init`, `record`, `verify`, `bench`, `gate` and `report`. It supports exact binary and structural JSON comparisons, bounded concurrent pipe capture, controlled subprocess environments and SHA-256 evidence validation.
- Portable `ferrify` Agent Skill used in a real, isolated Codex migration workflow. The public oracle and a separately authored holdout were sealed before implementation.
- Native Rust port of the frozen `csv-diff` 1.2 CLI scope. The audited candidate passed 48 public cases, 22 disclosed holdout replay cases and 120 seeded cases. The original candidate’s independent 22-case first pass remains archived. The reference’s upstream suite passed 24 Python tests. [Holdout record](reports/holdout/README.md) · [Release audit](AUDIT.md)
- Three measured workloads verified structurally equivalent output. On the primary 100k mixed workload, audited median wall time went from 1,655.53 ms to 512.08 ms, a 3.23× speedup. Median peak RSS went from 173,266 KiB to 64,010 KiB, a 63.06% reduction. The audited `gate` command passed all checks. [Gate report](reports/release-audit/gate.md) · [Raw samples](reports/release-audit/benchmarks.json)

The audit fixed timeout handling when a direct child changes process groups, rejected results-directory aliases into fixture directories, and invalidated saved evidence after loss of execute permission. The port now preserves a leading UTF-8 BOM as header data and counts separators outside quoted headers when inferring initial spaces. The reference bootstrap uses a checksum-pinned pip 26.2 wheel.

Run the CLI on Linux x86-64 or WSL2. Case matching covers the declared CSV and TSV behavior, including representative exact diagnostics. JSON input, `--show-unchanged`, `--extra`, ambiguous dialects and Python traceback parity remain outside the case study. [Compatibility contract](case-studies/csv-diff/COMPATIBILITY.md)

The project is Apache-2.0. All 31 Rust tests, formatting, Clippy, and the locked release build passed on the audited candidate. [Reproduction commands](README.md) · [Migration trace](case-studies/csv-diff/MIGRATION.md)

The frozen lock records pytest 8.3.5 for optional upstream tests. The Rust binaries, oracle replay and benchmarks run without invoking pytest. The upstream suite also passed 24/24 with patched pytest 9.0.3 in a separate environment. [Security disposition](AUDIT.md#pytest-advisory-and-release-exposure) · [Reviewed advisory](https://github.com/advisories/GHSA-6w46-j5rx-g56g)

The original clean-checkout run reproduced all gates and measured a 2.93× speedup and 62.97% lower median peak RSS on the primary workload. The historical paired experiment scored both original implementations at 48/48 public and 22/22 holdout. [Original reproduction results](reports/reproduction.md) · [Paired experiment](reports/agent-experiment/README.md)
