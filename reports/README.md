# Ferrify v0.1 evidence

The original measured Rust candidate at `12cc514efd74e847653eb4a128ea6dec8dbaf045` has binary SHA-256 `5545788018f53bef35d3e1ec729a13481b54a1c347588d7c64944a941f09bcd5`. The Python reference is `csv-diff` 1.2 at `26903b74eefcd65be761810f51b0e55c033bde66`. The release audit preserves these historical artifacts and has a fresh set for the rebuilt binary. [Audit and release candidate evidence](../AUDIT.md)

| Evidence | Contents |
| --- | --- |
| [Migration report](migration.md) · [JSON](migration.json) | Generated release checks, per-split evidence and timing summaries |
| [Raw benchmark samples](benchmarks.json) | 60 wall-time and RSS measurements, workload hashes, commands and host metadata |
| [Public verification](public-verification.json) | 48 required cases against the pre-implementation oracle |
| [Independent holdout](holdout/README.md) | Seal and first-pass record for 22 required cases |
| [Seeded verification](generated-verification.json) | 120 required cases from deterministic seed `126071` |
| [Clean checkout reproduction](reproduction.md) | Installation, quality checks, repeated compatibility and second benchmark run |
| [Paired agent experiment](agent-experiment/README.md) | Same public and holdout evaluation for the assisted and baseline ports |
| [Audited release candidate](release-audit/run.json) | Rebuilt binary identity, replayed compatibility evidence, benchmark samples and gate report |

The benchmark ran on 12 December 2026 on Ubuntu 24.04.1 LTS, Microsoft WSL2 kernel `6.18.58.1` x86-64, AMD Ryzen 7 7735HS, 16 logical CPUs and 6,940,548 KiB guest memory. Inputs and binaries lived on `/mnt/d`. Compiler versions were Rust and Cargo 1.91.1, with Zig 0.15.2 as the linker driver for glibc 2.39. It used the standard Cargo release profile. The reference used CPython 3.12.3, the checked-in dependency lock and GNU time package `1.9-0.2build1`. Hyperfine was unavailable in the guest.

The Linux monotonic interval starts at GNU time launch and includes candidate or reference startup, parsing, comparison, output and overlapping pipe capture. Peak RSS is GNU time `%M` in KiB. Small-process readings can include an inherited RSS floor. Three warm-ups precede ten measured runs per side per workload, with alternating order and warm caches. The release gate checks for positive improvements on the primary workload. The project targets 1.5× wall-time speedup and 25% median peak RSS reduction. [Workload protocol and generator](../case-studies/csv-diff/benchmarks/README.md)

These archives record the measured build. A fresh checkout may produce different binary identities and a different reference launcher path. Follow the [reproduction commands](../README.md#reproduce-the-case-study) to create and validate fresh evidence.
