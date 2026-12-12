# Independent csv-diff holdout

The first candidate run passed **22 of 22 required cases**. Eleven compare exact stdout and eleven compare structural JSON. Every case compares exact stderr and process termination. The evaluator authored 36 fixture files separately from the port and captured the original output before the port started. The cases combine row and field ordering, duplicate keys, column changes, delimiters, labels, Unicode, quoting and usage diagnostics. [Frozen policy](policy.md) · [Compatibility contract](../../case-studies/csv-diff/COMPATIBILITY.md)

The evaluator sealed the cases, config, policy and reference observations at 17:04:19 Europe/Berlin on December 12, 2026. SHA-256 of `freeze.sha256` is `42c76eb3b1417ee550a3dc8263b7f4d336ec8b766b4c5a66c07cc9c0eb83fe90`. The original `results/reference.json` from that manifest is stored under `sealed-reference.json` so the final harness can write its replay snapshot to the operational location. The pre-migration Ferrify build used an earlier provenance digest formula. The evaluator compared every replayed stdout byte, stderr byte and termination to the original sealed observations before running the candidate. [Freeze manifest](freeze.sha256) · [Sealed reference](sealed-reference.json)

The evaluator checked the candidate Git revision and executable SHA-256 before the first run, and checked the binary again afterward. The first run was at 17:24:41 Europe/Berlin that day. Both Ferrify commands exited 0. [Run metadata](first-pass/run.json) · [Operational reference](first-pass/reference.json) · [Verification evidence](first-pass/verification.json) · [Console log](first-pass/verify.log)

Run from the root of a fresh Linux checkout with Rust and CPython 3.12. This creates local operational evidence for the release gate and preserves the archived first pass.

```bash
bash scripts/bootstrap-reference.sh
cargo build --workspace --release --locked
python3 reports/holdout/check-freeze.py
target/release/ferrify record --config reports/holdout/ferrify.toml
python3 reports/holdout/check-freeze.py --compare reports/holdout/results/reference.json
target/release/ferrify verify --config reports/holdout/ferrify.toml
```

The suite was private to the evaluator until the first pass finished. Local directories provide procedural separation. Passing this corpus measures the frozen CLI scope. A subsequent change informed by these cases needs a fresh private suite for a new independent result.

## Independent audit

The candidate uses native Rust `csv` parsing, indexes `StringRecord` values by borrowed strings or sorted whole-row fields, and writes JSON through Serde. Source and manifest inspection at the candidate revision found no original-runtime invocation, embedded Python, or `unsafe` in the owned crate. The CLI includes the original help text with attribution and explicitly rejects the stretch options for JSON input, extra fields and unchanged-field reporting. Dialect inference targets the unambiguous forms defined in the contract.

The benchmark harness validates complete output from both programs before timing and rechecks every measured output against its preflight. Both variants run sequentially with the same fixtures, argument semantics, clean environment and bounded output capture. Measurement uses monotonic elapsed time around the GNU time launch through reaping and GNU time `%M` for peak RSS. The runtime includes CLI startup, the GNU time wrapper and overlapping pipe capture. These warm-cache, keyed CSV workloads measure the selected WSL2 machine and give no evidence for whole-row key mode, every CSV dialect, cold-cache behavior or total process-tree memory. [Benchmark protocol](../../case-studies/csv-diff/benchmarks/README.md)
