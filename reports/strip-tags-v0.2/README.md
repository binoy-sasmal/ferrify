# strip-tags v0.2 migration evidence

Both host runs used the pinned Python `strip-tags` 0.6 oracle at `868072957a9502a741b1ca947a992a988f58dc2e`, the 41-case public contract and the same three workloads frozen in `035459d`. The source and declared inputs of each Rust executable were hashed separately. The independent evaluator committed 20 cases before either candidate was written. [Scope and reproduction](../../case-studies/strip-tags/README.md) · [Evaluation commitment](../../case-studies/strip-tags/frozen/holdout-commitment.md)

## Native workflow

Codex 0.177.3 selected project roles in a read-only or workspace-write native session with `multi_agent_v2` enabled. Its first run, `strip-tags-codex-v02-01`, met an account usage limit after its native Migrator wrote a port. That run expired during the pause. The second run, `strip-tags-codex-v02-02`, retained the native artifact in the same isolated Codex worktree. Initial verification returned 40/41. The controller reproduced the single `--help` mismatch and delegated a repair. The native Migrator inserted one blank line. The unchanged frozen suite then passed 41/41. [Codex first public result](codex-initial-public-verification.json)

Claude Code 2.1.346 initially reported an account usage limit with zero native workers spawned. A smoke invocation succeeded after reset. `strip-tags-claude-v02-01` started from a fresh worktree and produced a separate native port using the same scope and frozen outputs. Its first public replay passed 41/41. Claude Code reported `claude-opus-5-5` for its native workers.

Actual role launches ran in the native hosts. The orchestrator submitted their handoffs and ran locked builds and the deterministic gates under WSL. It created both Cargo lockfiles and formatted both ports. One Claude unit test used `expect_err` after the initial Clippy finding. The Optimizers retained their compatible binaries after reviewing baseline measurements. The final timing runs use those retained builds.

Both live controller runs reached their four-hour deadlines during separate pauses. The recovered Codex run froze the candidate at `benchmark-010` and reached `review-011`, where the host reported a usage limit. Claude Code completed its native `reverify-007` handoff before the pause. The expired controller checkpoints remain blocked. Claude's final public replay and benchmark, and the final holdout and release evidence gates for both candidates, use standalone Ferrify commands. [Run and artifact bindings](runs.json) · [Native host events](host-validation.json)

## Compatibility and independent evaluation

| Candidate | Final public | Independent first pass | Workload output checks | Standalone gate |
| --- | ---: | ---: | ---: | ---: |
| Codex | 41/41 | 20/20 | 3/3 | 8/8 |
| Claude Code | 41/41 | 20/20 | 3/3 | 8/8 |

The evaluator prepared the required cases separately before candidate implementation and delivered them after both executable hashes were fixed. Access separation was procedural on a shared filesystem. The evaluator confirmed both recorded oracle snapshots against its sealed observations, ran each candidate against the holdout once, checked that the executable hashes stayed fixed and verified the report bindings. There were zero mismatches, skips or infrastructure errors on either first pass. The evaluator retains case inputs and raw holdout evidence privately. Standalone gates and reports both exited `0`. The study used 41 frozen public cases and 20 independent cases per candidate, with zero supplemental generated compatibility cases. Workload generation supplied three benchmark inputs. [Codex first-pass summary](codex-independent-evaluation.json) · [Claude Code first-pass summary](claude-independent-evaluation.json)

## Final benchmark measurements

| Candidate | Workload | Median wall time, Python → Rust | Median peak RSS, Python → Rust | Speedup | Lower RSS |
| --- | --- | ---: | ---: | ---: | ---: |
| Codex | 100 articles | 1,309.258 → 19.874 ms | 27,668 → 2,956 KiB | 65.88× | 89.32% |
| Codex | 1,000 articles | 1,691.163 → 30.805 ms | 34,696 → 5,870 KiB | 54.90× | 83.08% |
| **Codex** | **10,000 articles** | **7,338.599 → 128.553 ms** | **105,444 → 33,904 KiB** | **57.09×** | **67.85%** |
| Claude Code | 100 articles | 965.537 → 10.233 ms | 27,800 → 2,222 KiB | 94.36× | 92.01% |
| Claude Code | 1,000 articles | 1,352.509 → 12.446 ms | 34,704 → 2,450 KiB | 108.67× | 92.94% |
| **Claude Code** | **10,000 articles** | **5,932.605 → 27.174 ms** | **105,504 → 5,286 KiB** | **218.32×** | **94.99%** |

Each final set contains 60 measured samples and three passing exact-output workload checks. Both primary workloads clear the frozen 1.5× wall-time and 25% peak-RSS thresholds. These are end-to-end CLI results on Ubuntu 24.04.1 WSL2, Linux `6.18.58.1` x86-64, a Ryzen 7 7735HS with 16 logical CPUs and files on the Windows-mounted drive. The Python side used CPython 3.12.3, the Rust side used 1.91.1, and measurement used GNU `time` from package `1.9-0.2build1`. The final sessions occurred several hours apart, and each binary was paired with its own reference samples. [Codex baseline](codex-baseline.json) · [Claude baseline](claude-baseline.json) · [Codex final samples](codex-benchmarks.json) · [Claude final samples](claude-benchmarks.json)

The default case-study port uses `html5ever` and a DOM, with the Cargo default release profile. The Claude Code comparison build uses the `entities` character-reference table, an iterative parser over buffered input, and release LTO with one codegen unit. Its build inputs are preserved alongside the evidence. [Default port](../../case-studies/strip-tags/port/) · [Comparison build](claude-port/)

## Measurement protocol

The audited Linux benchmark ran Python and Rust on identical stdin bytes and checked complete stdout, stderr and process termination. It alternated the executables sequentially. Every workload had three warmups and ten measured runs per side. Raw evidence retains the measured trials, fixture hashes, matching output hashes, engine binding and the measurement environment. Wall time includes startup and the wrapper for the reference. RSS is GNU `time` maximum resident set size in KiB. The results describe these binaries, this workload shape and this WSL2 machine. Cross-host differences reflect separate implementations, release settings and benchmark sessions.
