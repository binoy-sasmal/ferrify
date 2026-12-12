# Native csv-diff migration

## Skill invocation and inputs

The Codex migration subagent explicitly opened [`ferrify`](../../.agents/skills/ferrify/SKILL.md) and its migration, verification, and optimisation references in the `work/migration` worktree on 12 December 2026. The worktree started at public freeze commit `02f638a`. The root agent provisioned Rust 1.91.1, created the worktree and locked the port dependencies. The evaluator held the independent inputs separately. The subagent used only the public suite. Model identifier and token usage were unavailable.

The subagent bootstrapped the original `csv-diff` 1.2, inspected its CLI and comparison code and the upstream tests, and replayed the frozen oracle. The Python source pin is `26903b74eefcd65be761810f51b0e55c033bde66`, checked with CPython 3.12.3 and the wheel hashes in [requirements.lock](requirements.lock). The Rust CLI preserves the original help and diagnostics within the [frozen scope](COMPATIBILITY.md), including the upstream application name displayed by `--help` and `--version`. The upstream Apache-2.0 license covers the help wording and behavior adapted here. [Pinned source and tests](https://github.com/simonw/csv-diff/tree/26903b74eefcd65be761810f51b0e55c033bde66)

## Implementation and checks

Commands below ran on Ubuntu WSL2 from the migration worktree. `ferrify` denotes the root's release verifier. The standalone port check used `--manifest-path case-studies/csv-diff/port/Cargo.toml` on Cargo commands and `--target-dir target` on build, lint and test commands.

| Step | Command | Result |
| --- | --- | --- |
| Install pinned original | `bash scripts/bootstrap-reference.sh` | Exit 0. Wheel checksums and locked source matched. |
| Replay frozen observations | `python3 scripts/check-reference-freeze.py` | Exit 0, 48 observations matched. |
| Record original before compiling candidate | `ferrify record --config case-studies/csv-diff/ferrify.toml` | Exit 0, two agreeing observations per case. |
| First compilation | `cargo build --release --locked` | Exit 1 for a Rust format-placeholder typo. Fixed the candidate source. |
| Public acceptance | `cargo build --release --locked` then `ferrify verify --config case-studies/csv-diff/ferrify.toml` | Exit 0 for each, 48/48 required cases. |
| Review and tune | Compact the order-preserving row index, align typo suggestions with Click, and add three Rust diff regressions | Rebuild and verification exited 0, 48/48 required cases. Four supplementary malformed-option probes agreed with the original. |
| Lint repair | `cargo clippy --all-targets --locked -- -D warnings` | Exit 101 on test module placement. Moved the test module, with production logic kept intact. |
| Final checks | `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --release --locked`, `ferrify verify --config case-studies/csv-diff/ferrify.toml` | All exited 0. Five Rust tests and 48/48 required public cases passed. |

The absolute worktree paths in the development reference and verification envelopes are local. The public oracle stored in Git stayed byte-identical throughout. Independent evaluation and benchmark evidence use the integrated workspace binary and have their own hashes.

## Rust design

- The `csv` crate parses records into compact `StringRecord` values. Automatic detection samples each file independently and checks comma, tab and semicolon candidates against record width. A small reader adapter preserves quoted and embedded line breaks while handling the consistent initial-space dialect. Explicit CSV/TSV selection uses the selected delimiter directly.
- Row indexes borrow key strings and records. An ordered vector preserves the first position of a duplicate key and points to its last record. For omitted keys, canonical column/value pairs give full-row identity regardless of column order. The post-acceptance change reduced each ordered index slot from two references to one and removed spare capacity from stored whole-row identity lists.
- The comparison computes shared column positions once. Output borrows field values and serializes JSON directly into buffered stdout, with the original four-space indentation. UTF-8 output can encode non-ASCII characters directly where the Python version uses escapes. Structural JSON comparison checks decoded values and array order.
- Input paths, unsupported options and invalid data produce explicit diagnostics. Data errors outside the frozen scope use native Rust errors. JSON input, `--show-unchanged`, `--extra`, ambiguous auto-detection and Python traceback compatibility are outside this migration's scope.

The subagent did not run performance measurements. The index representation change was verified for behavior, and its individual effect on runtime and peak RSS was unmeasured.
