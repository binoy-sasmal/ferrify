# Ferrify v0.1.0 release audit

**Review date** 12 December 2026. **Published baseline** `4c08075d96bec7a0048d919679a7d4a5c03cb2aa`. Finding line numbers refer to that revision. Six specialized reviewers inspected independent areas in read-only mode. Fixes and reruns were performed separately. The frozen public oracle, holdout seal, first-pass results and historical benchmark samples remain byte-identical.

## Findings and disposition

No critical defect was confirmed. High findings affect the v0.1 execution, freshness or compatibility contract.

| ID | Severity | Evidence and impact | Disposition |
| --- | --- | --- | --- |
| R1 | High | `crates/ferrify/src/runner.rs:117,127–128,202–215` killed the original group and then waited. A direct child that joins another group in the same session could keep the wait alive after a timeout. | On capture failure, signal the direct child as well as the original group before reaping. Added a deadline regression. Detached descendants remain outside group cleanup. [Linux process group semantics](https://man7.org/linux/man-pages/man2/setpgid.2.html) |
| R2 | High | `crates/ferrify/src/config.rs:146–156` compared a canonical fixture path with a lexical results path. `crates/ferrify/src/report.rs:264–269` could overwrite a fixture through a results symlink. | Resolve the existing path or its nearest existing ancestor before checking containment. Added a regression that rejects the alias and preserves `report.md` in the fixture directory. |
| R3 | High | `crates/ferrify/src/provenance.rs:83–93`, `crates/ferrify/src/verify.rs:150–159` and `crates/ferrify/src/benchmark.rs:180–186` verified hashes even after execute permission changed. An unchanged executable could become unusable while prior evidence still passed. | Validate effective Linux execute permission when loading current reference, candidate and GNU time evidence. Added a gate regression. |
| R4 | High | `case-studies/csv-diff/port/src/table.rs:34–38` let the CSV library strip a leading U+FEFF. A BOM-only header difference yielded an empty Rust diff even though Python reported a column and row change. The compatibility contract at line 22 covers UTF-8 data without normalization. | Preserve U+FEFF in the first header, including the case where a literal quote follows it. Added parser regressions and compared original and audited binaries against the pinned Python reference. |
| R5 | High | `case-studies/csv-diff/port/src/table.rs:64–78` counted separators inside quoted headers while inferring initial spaces. Ordinary rows such as `id, "last,first"` could produce incorrect columns and field values. Both Rust and behavioral reviewers found variants. | Count separators outside quotes in the first logical record using the same quoting transitions as the space filter. Added parser regressions and differential checks. |
| D1 | Medium, remediated | `scripts/bootstrap-reference.sh:45–67` used pip 25.3. OSV returned five unique advisories for that version. GitHub’s reviewed entries rate the relevant issues low or moderate, while CVE-2026-8643 also has a high CVSS v3 vector. The bootstrap uses hash-pinned wheels and isolated pip. | Use a separate hash-pinned pip 26.2 wheel for current bootstrap. Preserve the historical installer pin in `upstream.lock` as part of the oracle seal. [CVE-2026-8643](https://github.com/advisories/GHSA-wf93-45jw-7689) · [pip 26.2 release](https://pypi.org/project/pip/26.2/) |
| D2 | Medium, documented | `case-studies/csv-diff/requirements.lock:6` pins pytest 8.3.5, affected by a Unix temporary-directory advisory. The hosted workflow installs pytest during reference setup and runs no pytest command. | The historical lock remains sealed. A separate hash-checked test environment using patched pytest 9.0.3 passed all 24 pinned upstream tests. See [release exposure](#pytest-advisory-and-release-exposure). [pytest advisory](https://github.com/advisories/GHSA-6w46-j5rx-g56g) |
| V1 | Medium, deferred | `crates/ferrify/src/gate.rs:192–217` checks disjoint case IDs and matching identities, so renamed public cases could satisfy generic holdout coverage. | The case study uses a separate verified seal and evaluator records. The generic gate establishes structural coverage. Independence depends on how the suite was authored and kept apart. |
| V2 | Medium, deferred | `crates/ferrify/src/config.rs:281–302` fingerprints regular file paths and bytes. A case that tests for an empty fixture directory can change after one is added while its evidence remains current. | Document the regular-file scope. |
| B1 | Medium, deferred | `crates/ferrify/src/provenance.rs:51–80` fingerprints fixture paths relative to their root. `crates/ferrify/src/benchmark.rs:444–476` does not compare the saved absolute workload arguments against the currently expanded arguments. A relocated generic case can retain evidence while path-sensitive operands change. | Document relocation limits. The recorded case study uses a Python launcher that changes identity on relocation. |
| B2 | Low, deferred | `crates/ferrify/src/benchmark.rs:477–485` checks output digests for presence on an exact-mode pass. It can accept digest inequality if an already edited envelope is rehashed. | The producer compares exact bytes and the case-study workloads use structural JSON. A future validation check can reject inconsistent exact-mode digests. |
| S1 | Medium, documented | `.agents/skills/ferrify/SKILL.md:11,14,16` and `.agents/skills/ferrify/references/migration.md:9` do not make the file-output boundary explicit for standalone users. | The README now specifies that filesystem effects need separate verification. The scanned skill files retain their evaluated contents. |
| E1 | Medium, documented | `reports/agent-experiment/run.json:8–65` records the historical evaluator’s `.local-dev` paths. | The tracked source diff and archives allow code inspection and recomputation. An exact one-command experiment replay needs the original local evaluator workspace. |
| D3 | Low, corrected | `reports/reproduction.md:19` still described hosted CI as unrun after the first hosted workflow succeeded. | Cite the run and its exact published SHA. |

### Optional improvements

- Add aggregate recording storage limits. The per-stream cap and concurrency validation at `crates/ferrify/src/config.rs:126–133` limit live captures. `crates/ferrify/src/record.rs:43–48` retains the full suite in memory until writing the snapshot. The architecture notes document that distinction.
- Extend the standalone skill’s optimization example with `[[workloads]]`, GNU time prerequisites, and both supplemental gate flags. `.agents/skills/ferrify/references/optimisation.md:3–9` is currently conceptual. Its JSON guidance could also specify duplicate-key rejection and exact numeric spellings. `.agents/skills/ferrify/references/verification.md:6`.
- Package a portable evaluator recipe for future paired experiments. A single observed pair cannot establish a causal effect. Collect comparable timing windows if repeating the experiment.

## Independent checks

- The systems reviewer inspected process lifecycle, output bounds, fixture safety, provenance, port parsing and error paths. The behavioral reviewer independently ran differential probes and verified the committed 48 public, 22 first-pass holdout and 120 seeded results and their digests.
- The benchmark reviewer recomputed 120 historical samples across the original and clean-checkout repeats, verified all six workload hashes, and independently reconstructed the preflight output digests. The historical primary results recompute to **2.93340× and 63.04898% lower median peak RSS**, and **2.93062× and 62.97170% lower** for the repeat.
- The skill reviewer checked metadata, references and the configuration example against the CLI and the Agent Skills format. The skill is target-neutral and was exercised end-to-end on `csv-diff`. [Agent Skills specification](https://agentskills.io/specification)
- The experiment reviewer checked all 70 matching observation digests across the two original candidates, both reference observations, source and binary identities, and matching benchmark parameters. The documentation reviewer independently recomputed claims and checked Markdown links, notices, the upstream license, dependency advisories and CI permissions. The preserved Apache-2.0 text matches the pinned upstream license. The pinned release has no separate `NOTICE`. [Third-party notices](THIRD_PARTY_NOTICES.md)

## Paired experiment

These are historical results for the original assisted and baseline binaries. Both passed **48/48 public**, **22/22 first-pass holdout**, and **3/3 workload preflights**. The same evaluator used the same reference, workload bytes and protocol in two sessions 24m54s apart. The experiment was a single pair with different implementations, work patterns and timing boundaries.

| Workload | Assisted Rust median ms / KiB | Baseline Rust median ms / KiB |
| --- | ---: | ---: |
| Unchanged 1k | 22.10 / 2,688 | 24.78 / 2,896 |
| Mixed 10k | 60.31 / 8,294 | 67.28 / 9,226 |
| Mixed 100k | 454.81 / 63,994 | 576.94 / 72,432 |

At 100k, the assisted binary’s observed median wall time was **21.17% lower** and peak RSS was **11.65% lower** than the baseline binary’s. The recorded elapsed windows were about 12m34s from assisted checkout creation and 9m44s from baseline launch, each ending at its final trace. Treat these as different workflow intervals. [Experiment metadata and raw artifacts](reports/agent-experiment/README.md)

## Audited release candidate

**Local release gate passed.** The rebuilt `csv-diff-rs` binary has SHA-256 `66e7879d494e908ac61e76c2a272d904633b243f5998a9725c9283986dc917f4`. The fresh verification and benchmark envelopes bind to that binary. The public oracle observations, including stdout, stderr and exit status, match the frozen bytes. The disclosed holdout replay serves as a regression check. The original independent first pass remains archived. [Audit run identity](reports/release-audit/run.json) · [First-pass holdout](reports/holdout/README.md)

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --workspace --locked` | Exit 0, 31 tests passed, including five audit regressions |
| `cargo build --workspace --release --locked` | Exit 0 |
| Pinned bootstrap, `pip check`, and upstream pytest | Exit 0, 24 upstream tests passed using a private temporary directory |
| Differential CSV probes | Four differences reproduced on the original binary. All four outputs and exit statuses matched Python on the audited build. |
| Independent stdin example | `init`, `record`, `verify`, `gate` and `report` exited 0 |
| Frozen public verification | 48/48 required, plus 48 frozen oracle observations replayed. [Evidence](reports/release-audit/public-verification.json) |
| Disclosed holdout replay | 22/22 required. The seal check confirmed 39 file digests and 22 observations. [Evidence](reports/release-audit/holdout-replay-verification.json) |
| Seeded verification | 120/120 required, seed `126071`. [Evidence](reports/release-audit/generated-verification.json) |
| Benchmark and gate | 3/3 workload comparisons passed, 60 measured samples. `bench`, `gate` and `report` exited 0. [Gate report](reports/release-audit/gate.md) |
| Hosted Linux CI | Passed on the audited code and evidence commit `89afe436bc50bbf3ee89b22c8cc3d236c93a0aa7`. The release entry links the separate hosted run on the exact tagged commit. [Audit commit CI](https://github.com/binoy-sasmal/ferrify/actions/runs/49006654798) |

The audit queried OSV for **73 exact active dependency versions** from the Cargo lock, Python requirements lock and bootstrap pin. The final query reported the one pytest advisory under two aliases, `GHSA-6w46-j5rx-g56g` and `PYSEC-2026-1845`. The audited pip version and the other queried versions returned no entries at audit time. [OSV query documentation](https://google.github.io/osv.dev/api/)

### Pytest advisory and release exposure

`CVE-2025-71176` affects the default Unix temporary-directory handling in pytest through 9.0.2. Another local user with access to the shared temporary directory can cause a denial of service or potentially gain privileges. GitHub rates the advisory moderate (CVSS 6.8), and pytest 9.0.3 contains the fix. Ferrify’s Rust binaries, the Python CLI reference, the benchmark and the hosted oracle replay do not invoke pytest. Exposure is limited to optional upstream test execution under the affected runner. [Reviewed advisory](https://github.com/advisories/GHSA-6w46-j5rx-g56g) · [Pytest 9.0.3 release](https://github.com/pytest-dev/pytest/releases/tag/9.0.3)

The audit ran the historical pytest pin with an explicit `--basetemp` beneath a freshly created private directory, avoiding the default shared path. During release preparation, a separate CPython 3.12 environment used hash-checked wheels with pytest 9.0.3 and Pygments 2.20.0. Its dependency check passed and **24/24 upstream tests passed** from the same pinned `csv-diff` checkout. That provides a patched testing path independent of the frozen oracle and lock. The historical pin remains for reproduction, so the advisory stays documented and does not block the release. [Pytest temporary-directory behavior](https://docs.pytest.org/en/stable/how-to/tmp_path.html#temporary-directory-location-and-retention)

### Audited benchmark

The audit regenerated the workload pairs and checked their hashes and output digests against the historical run. It sampled the release binary on the same configured Ubuntu 24.04.1 WSL2 host, with an AMD Ryzen 7 7735HS, 16 logical CPUs, Rust 1.91.1, CPython 3.12.3, and GNU time `1.9-0.2build1`. Measurements used warm caches, `/mnt/d` files, structural JSON comparison, three warm-ups and ten measured runs per side for each workload. Both executable medians vary between sessions. [Raw audit samples](reports/release-audit/benchmarks.json) · [Historical results](reports/README.md)

| Workload | Median wall time, Python → Rust | Median peak RSS, Python → Rust | Speedup |
| --- | ---: | ---: | ---: |
| Unchanged 1k | 587.61 → 27.09 ms | 19,676 → 2,678 KiB | 21.69× |
| Mixed 10k | 726.57 → 72.58 ms | 33,754 → 8,268 KiB | 10.01× |
| Mixed 100k | 1,655.53 → 512.08 ms | 173,266 → 64,010 KiB | 3.23× |

The primary workload used **63.06% lower median peak RSS** than the pinned Python reference in this run. The separate paired experiment applies to the original builds. [Release notes](RELEASE_NOTES.md)

### Résumé bullets

- Built a Rust differential-verification CLI and reusable migration skill with bounded Linux subprocess execution and SHA-256 evidence validation.
- Ported `csv-diff` to native Rust, passed 190 scoped compatibility cases, and measured 3.23× speedup and 63.06% lower median peak RSS on a verified 100k-row workload.
- Designed a sealed holdout evaluation and Linux CI pipeline, preserving first-pass evidence and raw benchmark samples for independent audit.
