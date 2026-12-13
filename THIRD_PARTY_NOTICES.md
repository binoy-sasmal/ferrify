# Third-party notices and research

## strip-tags case study

Simon Willison’s `strip-tags` 0.6 is the Python behavioral oracle at `868072957a9502a741b1ca947a992a988f58dc2e`. Ferrify retains the upstream Apache-2.0 license and checks installed package source against the pinned checkout. The Python dependencies are local, hash-locked reference wheels. [License](case-studies/strip-tags/licenses/strip-tags-0.6.txt) · [Requirements](case-studies/strip-tags/requirements.lock) · [Upstream](https://github.com/simonw/strip-tags/tree/868072957a9502a741b1ca947a992a988f58dc2e)

The default `strip-tags` port directly depends on `html5ever` 0.35.0 and `markup5ever_rcdom` 0.35.0+unofficial, each offered under MIT or Apache-2.0. The comparison port uses `entities` 1.0.1 under MIT. The two Cargo lockfiles bind their respective registry packages. [Default lockfile](case-studies/strip-tags/port/Cargo.lock) · [Comparison lockfile](reports/strip-tags-v0.2/claude-port/Cargo.lock)

## csv-diff case study

Simon Willison's `csv-diff` 1.2 is the behavioral reference at commit `26903b74eefcd65be761810f51b0e55c033bde66`. The bootstrap checks out that release and verifies the installed wheel's core source files against it. The original code and tests stay in the local reference checkout. The Rust port follows the original algorithms and adapts CLI help and diagnostics from the original output. The upstream release includes an Apache-2.0 license and has no separate `NOTICE`. The release license is preserved alongside the [case study](case-studies/csv-diff/licenses/csv-diff-1.2.txt). [Pinned upstream source](https://github.com/simonw/csv-diff/tree/26903b74eefcd65be761810f51b0e55c033bde66)

Rust dependencies are listed and checksummed in [Cargo.lock](Cargo.lock). The Python reference and upstream test dependencies are listed with wheel checksums in the [case study lock](case-studies/csv-diff/requirements.lock).

The current reference bootstrap uses the checksum-pinned pip wheel in [bootstrap.lock](case-studies/csv-diff/bootstrap.lock). The original installer pin in `upstream.lock` is preserved with the frozen oracle. The upstream pytest dependency is test-only. [Dependency audit](AUDIT.md)

## Workflow research

The Ferrify skill uses the open Agent Skills format. The reference agent reviewed Rust Anything (MIT) and the rewrite-rs skills (BSD-3-Clause). Ferrify includes original workflow prose and implementation. [Agent Skills specification](https://agentskills.io/specification) · [Rust Anything](https://github.com/erkamyaman/rust-anything) · [rewrite-rs skills](https://github.com/rewrite-rs/skills)
