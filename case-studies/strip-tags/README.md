# strip-tags case study

Ferrify uses Simon Willison’s `strip-tags` v0.6 as the original program for a scoped native Rust migration. The exact upstream commit is `868072957a9502a741b1ca947a992a988f58dc2e`, with Apache-2.0 attribution and a hash-locked Linux CPython 3.12 environment. The frozen public contract commitment is Git commit `035459d`. [Scope](SCOPE.md) · [Frozen public oracle](frozen/reference.json) · [Independent holdout commitment](frozen/holdout-commitment.md)

The evaluator’s manifest SHA-256 binds input bytes, oracle output and scope. The separate Ferrify configuration fingerprint `34fbadae3fa489d900f631bf63da87fefb87e59e7e3fc50ab146fffb254d4ffe` binds the same packaged inputs and the engine's exact-comparison config. The evaluator confirmed both packaging replays matched its frozen observations.

Run the reference reproduction from the repository root on Linux or WSL2. Requirements include Git, Rust 1.91.1, CPython 3.12 and GNU `time`. Bootstrap downloads the pinned source and wheels. It compares the installed package against the checked-out source.

```bash
cargo build --workspace --release --locked
PYTHON=python3.12 bash case-studies/strip-tags/bootstrap.sh
python3.12 case-studies/strip-tags/benchmarks/generate.py
(cd case-studies/strip-tags && sha256sum -c frozen/files.sha256)
target/release/ferrify record --config case-studies/strip-tags/public.toml
cmp case-studies/strip-tags/results/reference.json case-studies/strip-tags/frozen/reference.json
```

`record` refuses to overwrite an existing snapshot. To use the archived oracle directly in a fresh workflow workspace, run the bootstrap, generator and freeze-hash checks above, then install it with `mkdir -p case-studies/strip-tags/results` and `cp -n case-studies/strip-tags/frozen/reference.json case-studies/strip-tags/results/reference.json`. `Prepare` checks it against freshly observed output.

The reference launcher uses the local pinned environment. Evidence binds the project wrapper, locks and selected package modules. The generated venv launcher and system Python binary are outside the identity. Reproduce in a freshly bootstrapped environment. The benchmark includes executable startup and the Python wrapper's shell launch. The engine executes 3 warmups and stores all 10 measured samples per side per workload. The three generated workload files have individual hashes in the freeze manifest. The same file input goes to both executables in each timed pair.

The contract preserves the original `--help` output, including examples for deferred selector features. “Hidden” means the original fixed element and attribute selectors. Inline CSS is outside the extraction rules. The benchmark covers controlled local documents. HTML escaping and service input limits are separate concerns.
