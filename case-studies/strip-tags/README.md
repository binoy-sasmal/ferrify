# strip-tags case study

Ferrify uses Simon Willison’s `strip-tags` v0.6 as the original program for a scoped native Rust migration. The exact upstream commit is `868072957a9502a741b1ca947a992a988f58dc2e`, with Apache-2.0 attribution and a hash-locked Linux CPython 3.12 environment. The frozen public contract commitment is Git commit `035459d`. [Scope](SCOPE.md) · [Frozen public oracle](frozen/reference.json) · [Independent holdout commitment](frozen/holdout-commitment.md)

Run the reference reproduction from the repository root on Linux or WSL2. Requirements include Git, Rust 1.91.1, CPython 3.12 and GNU `time`. Bootstrap downloads the pinned source and wheels. It compares the installed package against the checked-out source.

```bash
cargo build --workspace --release --locked
PYTHON=python3.12 bash case-studies/strip-tags/bootstrap.sh
python3.12 case-studies/strip-tags/benchmarks/generate.py
(cd case-studies/strip-tags && sha256sum -c frozen/files.sha256)
target/release/ferrify record --config case-studies/strip-tags/public.toml
cmp case-studies/strip-tags/results/reference.json case-studies/strip-tags/frozen/reference.json
```

`record` requires a fresh results directory. The capture repeats every observation and checks for stability. The reference launcher uses the local pinned environment. The three generated workload files have individual hashes in the freeze manifest. The same file input goes to both executables in each timed pair.
