# Third-party notices and research

## csv-diff case study

Simon Willison's `csv-diff` 1.2 is the behavioral reference at commit `26903b74eefcd65be761810f51b0e55c033bde66`. The bootstrap checks out that release and verifies the installed wheel's core source files against it. The original code and tests stay in the local reference checkout. The Rust port follows the original algorithms and adapts CLI help and diagnostics from the original output. The upstream release includes an Apache-2.0 license and has no separate `NOTICE`. The release license is preserved alongside the [case study](case-studies/csv-diff/licenses/csv-diff-1.2.txt). [Pinned upstream source](https://github.com/simonw/csv-diff/tree/26903b74eefcd65be761810f51b0e55c033bde66)

Rust dependencies are listed and checksummed in [Cargo.lock](Cargo.lock). The Python reference and upstream test dependencies are listed with wheel checksums in the [case study lock](case-studies/csv-diff/requirements.lock).

The current reference bootstrap uses the checksum-pinned pip wheel in [bootstrap.lock](case-studies/csv-diff/bootstrap.lock). The original installer pin in `upstream.lock` is preserved with the frozen oracle. The upstream pytest dependency is test-only. [Dependency audit](AUDIT.md)

## Workflow research

The Ferrify skill uses the open Agent Skills format. The reference agent reviewed Rust Anything (MIT) and the rewrite-rs skills (BSD-3-Clause). Ferrify includes original workflow prose and implementation. [Agent Skills specification](https://agentskills.io/specification) · [Rust Anything](https://github.com/erkamyaman/rust-anything) · [rewrite-rs skills](https://github.com/rewrite-rs/skills)
