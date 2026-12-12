# strip-tags 0.6 compatibility contract

The oracle is Simon Willison’s `strip-tags` at `868072957a9502a741b1ca947a992a988f58dc2e`, exercised through the installed, hash-locked Python console entry point. Bootstrap checks relevant installed package files against the pinned source. The scoped platform is Linux with an explicit `C.UTF-8` locale.

| Area | Required behavior |
| --- | --- |
| Input | Stdin by default, explicit stdin `-i -`, and regular files via `-i` or `--input` |
| HTML | Well-formed ordinary HTML fragments and documents, ASCII or UTF-8 declared by BOM or meta charset. Include nested inline and block elements, comments, display-none elements, image alt text, character references, `pre` and `textarea` |
| Whitespace | Default upstream text extraction and `-m` / `--minify`; normalize HTML line endings as the oracle does. Preserve the final CLI newline byte |
| Diagnostics | `--help`, `--version`, unknown long option, missing `-i` value, and missing relative file |
| Deferred | CSS selectors and selector-related flags, kept tags/attributes, tables and foreign content, arbitrary malformed HTML/tree repair, alternate encodings, and other Click diagnostics |

Required cases use exact stdout and stderr plus exit status. Test fixtures cover 41 observable invocations. Timing uses three deterministic structured stdin workloads of 100, 1,000 and 10,000 elements. The primary workload is `structured-10k`. The frozen minimum improvements are 1.5× median wall-clock speedup and 25% lower median peak RSS. The same oracle and output handling apply on all workloads. Retain all samples from 3 warmups and 10 measured repetitions per side per workload. The acceptance policy requires a separate set of at least 15 held-out cases and a stable commitment before candidate implementation.

The exact diagnostic text derives from the pinned console entry point, whose basename is `strip-tags`. The Rust release executable is named `strip-tags-rs` while retaining `strip-tags` in scoped output. The port is a text extractor and its output must still be escaped before inclusion in an HTML page.
