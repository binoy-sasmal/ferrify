# Independent csv-diff baseline

The candidate is `target/release/csv-diff-rs`. Its SHA-256 is `3cf9b0be2a7b0a81583034eea1f9728259c8d774c6defb829080bd31e0166733`.

Implemented the CLI, tabular loading and row identity, ordered comparison, and text and JSON rendering in `src/`. The crate uses the supplied locked dependencies and forbids unsafe code. It has no Python runtime dependency. `scripts/check-public.py` is a development check. It verifies fixture checksums, runs each process under the frozen environment, and checks exits, exact stderr, and exact text or parsed JSON stdout. The contract, inputs, and oracle were preserved.

## Executed commands

All commands ran from the isolated baseline root in WSL Ubuntu. Cargo commands used `bash /mnt/d/Projects/ferrify/.local-dev/wsl-dev.sh cargo …` with the pinned Rust 1.91.1 toolchain.

| Command | Result |
| --- | --- |
| `bash scripts/bootstrap-reference.sh` | Exit 0. Pinned CPython 3.12.3 and csv-diff 1.2 verified. |
| `env LC_ALL=C.UTF-8 TZ=UTC PYTHONHASHSEED=0 PYTHONDONTWRITEBYTECODE=1 case-studies/csv-diff/.venv/bin/python -m pytest -p no:cacheprovider -q case-studies/csv-diff/.upstream/tests` | Exit 0, 24 passed. |
| `python3 -B scripts/check-public.py case-studies/csv-diff/.venv/bin/csv-diff` | Exit 0, 48/48. |
| `cargo fmt --all` and `cargo fmt --all -- --check` | Exit 0. |
| `cargo build --workspace --release --locked` | Exit 0. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0. |
| `cargo test --workspace --locked` | Exit 0, zero in-crate tests. |
| `python3 -B scripts/check-public.py` | Exit 0, 48/48 on both release builds. |
| `sha256sum target/release/csv-diff-rs` | Exit 0, checksum above. |

## Iterations and limitations

Both the initial candidate and its revision passed the public oracle. An exploratory script run via the reference Python interpreter on stdin generated 300 keyed pairs from comma, tab and semicolon dialects, LF and CRLF, and minimal or complete quoting. The first release matched 295 of the 296 pairs for which the upstream comparison returned an in-scope diff. The divergence was a semicolon CRLF file where the reference inferred its delimiter from frequency alone and disabled doubled-quote processing. The final candidate requires quote-pattern evidence before enabling double quotes in sniffed input. A targeted rerun of the divergent pair passed and exited 0. A batched shell retry lost its helper variable in the Windows-to-WSL invocation and exited 1. Direct invocations above passed on the revision.

JSON input and extra-field rendering are stretch items and remain unsupported. Show-unchanged behavior is implemented. Dialect inference targets the frozen ordinary inputs, and its quote detection is an approximation of CPython’s regular expressions. JSON uses UTF-8 directly with the specified parsed-value comparison, and multiple-column JSON array ordering follows input headings. File path arguments use UTF-8. Malformed files and unusual CLI inputs may have diagnostics that differ from Python.

The next step is independent evaluation of the candidate identified above. No evaluator material or performance workloads were opened or run.
