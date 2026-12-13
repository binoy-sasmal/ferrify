# strip-tags case study

Ferrify uses Simon Willison’s `strip-tags` v0.6 as the original program for a scoped native Rust migration. The exact upstream commit is `868072957a9502a741b1ca947a992a988f58dc2e`, with Apache-2.0 attribution and a hash-locked Linux CPython 3.12 environment. The frozen public contract commitment is Git commit `035459d`. [Scope](SCOPE.md) · [Frozen public oracle](frozen/reference.json) · [Independent holdout commitment](frozen/holdout-commitment.md)

The evaluator’s manifest SHA-256 binds input bytes, oracle output and scope. The separate Ferrify configuration fingerprint `34fbadae3fa489d900f631bf63da87fefb87e59e7e3fc50ab146fffb254d4ffe` binds the same packaged inputs and the engine's exact-comparison config. The evaluator confirmed both packaging replays matched its frozen observations.

Run the reference reproduction from the repository root on Linux or WSL2. Requirements include Git, Rust 1.91.1, CPython 3.12 and GNU `time`. Bootstrap downloads the pinned source and wheels. It compares the installed package against the checked-out source.

```bash
cargo build --workspace --release --locked
cargo build --manifest-path case-studies/strip-tags/port/Cargo.toml --release --locked --target-dir target
PYTHON=python3.12 bash case-studies/strip-tags/bootstrap.sh
python3.12 case-studies/strip-tags/benchmarks/generate.py
(cd case-studies/strip-tags && sha256sum -c frozen/files.sha256)
target/release/ferrify record --config case-studies/strip-tags/public.toml
cmp case-studies/strip-tags/results/reference.json case-studies/strip-tags/frozen/reference.json
target/release/ferrify verify --config case-studies/strip-tags/public.toml
target/release/ferrify bench --config case-studies/strip-tags/benchmarks/ferrify.toml --warmups 3 --runs 10
```

`record` refuses to overwrite an existing snapshot. To use the archived oracle directly in a fresh workflow workspace, run the bootstrap, generator and freeze-hash checks above, then install it with `mkdir -p case-studies/strip-tags/results` and `cp -n case-studies/strip-tags/frozen/reference.json case-studies/strip-tags/results/reference.json`. `Prepare` checks it against freshly observed output.

The reference launcher uses the local pinned environment. Evidence binds the project wrapper, locks and selected package modules. The generated venv launcher and system Python binary are outside the identity. Reproduce in a freshly bootstrapped environment. The benchmark includes executable startup and the Python wrapper's shell launch. The engine executes 3 warmups and stores all 10 measured samples per side per workload. The three generated workload files have individual hashes in the freeze manifest. The same file input goes to both executables in each timed pair.

The contract preserves the original `--help` output, including examples for deferred selector features. “Hidden” means the original fixed element and attribute selectors. Inline CSS is outside the extraction rules. The benchmark covers controlled local documents. HTML escaping and service input limits are separate concerns.

The default port is the Codex-produced candidate using the HTML5 DOM parser. To replay the Claude Code comparison, create a fresh worktree and copy the three files from `reports/strip-tags-v0.2/claude-port/` into `case-studies/strip-tags/port/` in that worktree. Run the same commands there. Each worktree uses its own build and result directories. The follow-up measured both ports with identical release-profile overrides while retaining the original benchmark evidence. [Follow-up and matched-profile samples](../../reports/strip-tags-v0.2-followup/README.md) · [Original results](../../reports/strip-tags-v0.2/README.md)

The independent parser review found 42/46 exact matches for the DOM and 40/46 for the buffered parser on 23 supplemental probes in both whitespace modes. These probes are outside the frozen acceptance counts. The DOM handled the tested HTML5 formatting reconstruction and table reparenting examples more faithfully. It omitted text in one valid head-template probe where the buffered parser matched the oracle. Undeclared non-ASCII input and non-UTF-8 filename handling also had gaps. The DOM stays the default for its fuller tree construction and stronger observed recovery. Table and arbitrary malformed HTML parity remain outside the frozen scope.

## Independent holdout replay

The evaluator retains the original inputs and raw first-pass artifacts privately. Both candidates passed 20/20. The checked-in summaries record counts and hashes. The local evaluator capsule is under `.local-dev/v02-evaluator-source/capsule` in the sprint workspace. An evaluator with that capsule can replay the checks in a fresh worktree after building, recording the public suite and measuring the benchmarks. [Codex summary](../../reports/strip-tags-v0.2/codex-independent-evaluation.json) · [Claude Code summary](../../reports/strip-tags-v0.2/claude-independent-evaluation.json)

```bash
study=case-studies/strip-tags
evaluator_capsule=/path/to/evaluator/capsule
mkdir "$study/.evaluation" && cp -R "$evaluator_capsule/." "$study/.evaluation/"
holdout="$study/.evaluation/holdout.toml"
bench="$study/benchmarks/ferrify.toml"
target/release/ferrify workflow fingerprint --config "$holdout"
target/release/ferrify record --config "$holdout"
target/release/ferrify verify --config "$holdout"
target/release/ferrify gate --config "$study/public.toml" --holdout-config "$holdout" --benchmark-config "$bench"
target/release/ferrify report --config "$study/public.toml" --holdout-config "$holdout" --benchmark-config "$bench"
```

The expected holdout fingerprint is `34fbadae3fa489d900f631bf63da87fefb87e59e7e3fc50ab146fffb254d4ffe`. A replay is distinct from the evaluator's recorded first pass.

The follow-up used a separate private capsule and a new commitment. Its first-pass receipts are bound to the corresponding workflow checkpoints. The commands above refer to the original evaluator capsule. [Follow-up commitment](../../reports/strip-tags-v0.2-followup/independent-commitment.md) · [Controller receipts](../../reports/strip-tags-v0.2-followup/controller-runs.json)
