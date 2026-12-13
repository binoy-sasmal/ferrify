# strip-tags v0.2 controller follow-up

## What ran

The follow-up opened fresh four-hour controller envelopes with the existing one-hour task limit. The two host-native ports were built from the same source trees as in the original migration and registered by executable hash before evaluation. The native roles inspected each bounded task, and the Rust controller performed the decisive checks including its own Finalize stage. There were no implementation changes during these runs. [Controller history and receipt digests](controller-runs.json) · [Original migrations and first passes](../strip-tags-v0.2/README.md)

| Host | Controller run | Native stages accepted | Final gate | Elapsed |
| --- | --- | ---: | ---: | ---: |
| Codex 0.177.3 | `strip-tags-codex-v02-final-validation` | 9/9 | 8/8 | 25m 20s |
| Claude Code 2.1.346 | `strip-tags-claude-v02-final-validation` | 9/9 | 8/8 | 12m 33s |

Both checkpoints reached `complete` after all ten stages. The elapsed times describe these runs. They include recovery and time waiting for the shared Linux benchmark lock.

Codex had hit its provider limit during Implement and later during Review. Claude Code's native Reverify succeeded, but the prior driver left the handoff in its log until after expiry. Two preparatory follow-up attempts also expired during a pause, with neither reaching the new holdout. The expired checkpoints remain blocked. In the successful Codex run, the controller recorded two in-budget abandonments and accepted the replacement attempts after an initial file-lookup blocker and a premature parent response. The driver also reused a validated host result for the same active claim after an artifact-format correction. [Incident timeline and regressions](../../docs/v0.2-deadline-review.md) · [Interrupted follow-up history](interrupted-validation-runs.json)

Each accepted native stage records its actor and the hash of the unedited host log. The Codex worker's separate native session record also identifies the root session, resolved role and its own terminal result. In the Analyst handoff, the Codex parent relayed a SHA with an omitted character. The original worker's SHA matched the locked upstream Git checkout. Claude Code's Analyst used the same SHA with an annotation. The driver took the identity from the inspected checkout and kept both host transcripts. Claude Code's invocation stream records the resolved Agent role and terminal result. Native transcript files and evaluator-owned inputs are retained locally. The committed summary publishes their digests and outcomes. Local worktrees provide operational separation for this study. They share filesystem permissions.

## Frozen compatibility

The reference was Simon Willison's Apache-2.0 `strip-tags` v0.6 at `868072957a9502a741b1ca947a992a988f58dc2e`, with the original 41 public cases and byte-exact termination, stdout and stderr comparison. The evaluator sealed a fresh 20-case corpus and replayed the pinned oracle twice before staging the capsule. It remained outside the candidate worktrees until candidate freeze and the native Reviewer had returned. First-pass receipts were checked against that sealed oracle. The historical 20-case first-pass receipts remain available separately. [Compatibility matrix](../../case-studies/strip-tags/SCOPE.md) · [New commitment](independent-commitment.md)

Both ports passed 41/41 public and 20/20 new independent first-pass cases without skips or errors. The evaluator's read-only checker exited `0` for each port after comparing all 20 reference observations with the seal and checking each saved first-pass receipt against its frozen candidate. The evaluator independently checked the Finalize receipt hashes and their eight passing statuses against each saved checkpoint. There was no additional generated verification split. The three generated benchmark documents each passed the exact-output checks.

Finalize checks required public and holdout coverage, executable and environment identity, exact benchmark output, repetition counts and primary-workload thresholds. The run configs retain the original thresholds of 1.5× median wall-time speedup and 25% lower median peak RSS. [Codex run configuration](codex-migration.toml) · [Claude Code run configuration](claude-migration.toml)

## Matched release-profile measurements

Both candidates used `CARGO_PROFILE_RELEASE_LTO=false` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`. Each row uses that candidate's own paired Python measurements. Ferrify checked the full workload output before sampling and checked each run against the corresponding preflight output. The raw reports bind matching workload bytes and output SHA-256 values across both ports. Each executable ran three warmups and ten measured repetitions per workload, alternating the execution order within pairs and running sequentially with warm caches. The stored observations cover the measured repetitions. Wall time includes startup and can include up to one 1 ms polling interval plus scheduler delay. RSS is GNU `time` maximum resident set size in KiB and reflects the Linux inherited RSS floor for small processes. It measures the maximum command RSS instead of summing concurrent process-tree memory.

Ubuntu 24.04.1 on WSL2 Linux 6.18.58.1 x86-64, AMD Ryzen 7 7735HS with 16 visible logical CPUs, about 6.6 GiB visible memory and inputs on the Windows-mounted drive. Rust 1.91.1, CPython 3.12.3, GNU `time` package `1.9-0.2build1`. Measurements cover these three local documents and their pinned Python environment.

| Port | Articles | Median wall time, Python → Rust (ms) | Median peak RSS, Python → Rust (KiB) | Speedup | RSS reduction |
| --- | ---: | ---: | ---: | ---: | ---: |
| Codex HTML5 DOM | 100 | 1,197.470 → 19.375 | 27,714 → 2,966 | 61.81× | 89.30% |
| Codex HTML5 DOM | 1,000 | 1,685.455 → 29.966 | 34,776 → 5,906 | 56.25× | 83.02% |
| Codex HTML5 DOM | 10,000 | 7,268.787 → 130.439 | 105,440 → 33,928 | 55.73× | 67.82% |
| Claude Code buffered | 100 | 1,317.485 → 13.894 | 27,698 → 2,298 | 94.82× | 91.70% |
| Claude Code buffered | 1,000 | 1,854.477 → 16.412 | 34,694 → 2,484 | 112.99× | 92.84% |
| Claude Code buffered | 10,000 | 7,716.127 → 36.179 | 105,302 → 5,278 | 213.28× | 94.99% |

[Codex raw samples](codex-benchmark.json) · [Claude Code raw samples](claude-benchmark.json) · [Codex baseline receipt](codex-baseline.json) · [Claude Code baseline receipt](claude-baseline.json)

The independent parser review ran 23 supplemental probes in both whitespace modes. The HTML5 DOM port matched 42/46 and the buffered port matched 40/46. The DOM handled the tested formatting reconstruction and table reparenting examples more faithfully. The buffered parser alone matched a head-template probe. Undeclared non-ASCII input and non-UTF-8 filename forms remain limitations. The DOM stays the default based on the observed tree-construction behavior. Both implementations buffer input. The original buffered-port timing used full LTO and one codegen unit. Its archived measurements remain under their original settings. [Detailed limitations and reproduction](../../case-studies/strip-tags/README.md)

## Reproduce the measurements

Use the Linux or WSL2 setup and reference bootstrap in the [case-study instructions](../../case-studies/strip-tags/README.md). Build and measure in one worktree at a time. For the buffered build, use a second clean worktree and copy the archived `Cargo.toml`, `Cargo.lock` and `src/main.rs` into the corresponding port paths first.

```bash
study=case-studies/strip-tags
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  cargo build --manifest-path "$study/port/Cargo.toml" --release --locked --target-dir target
python3.12 "$study/benchmarks/generate.py"
(cd "$study" && sha256sum --quiet -c frozen/files.sha256)
target/release/ferrify bench --config "$study/benchmarks/ferrify.toml" --warmups 3 --runs 10
```

In each original validation worktree, `target/release/ferrify workflow status --run .local-dev/bounded-final-run` (using the engine path from the main checkout if needed) reads its local checkpoint. The committed receipts allow review without starting either host. A run with later access to the private capsule is a replay and cannot replace either first pass.
