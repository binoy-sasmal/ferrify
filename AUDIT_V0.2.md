# Ferrify v0.2 development audit

## Release status

The v0.2 development branch has an audited controller, two install-tested adapters and native migration evidence from both hosts. Both case-study binaries cleared standalone acceptance. The live controller envelopes expired before finalization. Hosted CI and publication are pending owner review. [Run evidence](reports/strip-tags-v0.2/runs.json) · [Native host records](reports/strip-tags-v0.2/host-validation.json)

| Severity | Finding and evidence | Disposition |
| --- | --- | --- |
| High | An interrupted Review could reexecute the holdout before its state transition was saved. Evidence archives could be overwritten by the same attempt. `crates/ferrify/src/workflow/evidence.rs` and `workflow/mod.rs`. | Review writes a no-overwrite start marker before candidate execution. Existing first-pass results are rejected, and archives are no-overwrite. The simulation tests refusal to replace pre-existing holdout evidence. |
| High | A different project agent file could declare a reserved role name and compete with the installed configuration. `crates/ferrify/src/setup.rs`. | The installer preflights reserved names in selected host agent directories and rejects common duplicate declarations before writing. Tests cover a nested Claude role and another Codex file. Native discovery order still applies to host-level definitions outside the project. |
| Medium | A command waiting on the run lock could reserve a task with its pre-lock timestamp. `crates/ferrify/src/workflow/mod.rs`. | The clock is read after acquiring the lock and before reserving work. |
| Medium | The installer followed a symlink explicitly supplied as the project path. `crates/ferrify/src/setup.rs`. | Reject symlinks in project path ancestors and managed destinations. The installer assumes trusted local paths during the operation. |
| Medium | The controller hashes the candidate executable and declared files. Build language and source ownership still require an independent review of the build and program. `crates/ferrify/src/workflow/evidence.rs`; simulation in `crates/ferrify/tests/workflow.rs`. | Documented as manual provenance review. The synthetic acceptance test uses fixture programs to exercise the real engine. |
| Medium | Any actor sharing the local workspace can inspect run metadata. A separate worktree alone cannot protect held-out inputs. `crates/ferrify/src/workflow/state.rs`. | The contract binds a withheld commitment before public freeze and validation requires matching input bytes at Review. The study keeps the source capsule in an evaluator-owned ignored directory until candidate freeze. OS-level isolation was unavailable. |
| Medium | The frozen `strip-tags` reference identity hashes the portable wrapper, locks and selected package modules. It excludes the generated venv console launcher and system CPython binary. `case-studies/strip-tags/public.toml`, `benchmarks/ferrify.toml` and `reference.sh`. | Kept the frozen contract. The study requires fresh bootstrap and checks source equality and oracle replay. Timing includes the reference shell launcher. |
| Medium | The benchmark engine executes warmups and retains measured samples only. The frozen scope wording could imply both are retained. `case-studies/strip-tags/SCOPE.md` and `crates/ferrify/src/benchmark.rs`. | Documented measured samples separately in the study protocol while preserving the original freeze. |
| Medium | The end-to-end simulation exercises real benchmark gates with deliberate delay and allocation differences. Scheduler noise can still affect a timing-dependent test. `crates/ferrify/tests/workflow.rs`. | Kept broad synthetic margins to exercise the real controller. The `strip-tags` timing acceptance runs separately from CI. |

The delegated workflow and host reviewers had worked on portions of the design. They reviewed the integrated implementation without writing files or reading any held-out inputs. The target evaluator prepared and pinned 20 cases independently from the migration writers. The v0.1 audit and evidence remain under their original paths.

## Local release gates

On Ubuntu 24.04 WSL2 with Rust 1.91.1, workspace formatting, locked Clippy with warnings denied, all 39 workspace tests and the locked release build passed. Both preserved ports passed separate formatting, Clippy, test and locked release-build checks. The default port passed eight unit tests and the comparison port passed six. The integrated default port replayed 41/41 public cases. The v0.1 frozen checks also replayed 48/48 `csv-diff` public cases and 22/22 disclosed holdout cases. The new build passed a fresh stdin quick-start through `init`, `record`, `verify`, `gate` and `report`. The sprint branch has no hosted CI result yet.

## Independent evaluation and measurements

Each frozen executable passed **41/41 public cases, 20/20 independent first-pass holdout cases, and all eight standalone checks**. Both executables kept their original SHA-256 across the holdout runs. The evaluator compared the original's output against its pre-implementation commitment and retained the raw first passes. Access to the withheld corpus was separated by workspace convention. Public evidence includes aggregate results and raw-artifact hashes. [Codex independent evaluation](reports/strip-tags-v0.2/codex-independent-evaluation.json) · [Claude Code independent evaluation](reports/strip-tags-v0.2/claude-independent-evaluation.json)

Codex measured 57.09× speedup and 67.85% lower median peak RSS. Claude Code measured 218.32× speedup and 94.99% lower median peak RSS. These results apply to the paired 10,000-article WSL2 workload. Each candidate's final samples used its own paired Python measurements. Both sets preserve 60 measured observations and matching output fingerprints across three workloads. The standalone benchmark supplied the final Claude measurements after its controller run expired. [Measurements and environment](reports/strip-tags-v0.2/README.md)

The live Codex run expired at Review after a host quota error. Claude Code's run expired after the native re-verification handoff and before its controller could validate that handoff. The unchanged native artifacts completed the case-study evaluation through the standalone CLI. Full live controller completion remains a release-readiness gap. The optional comparative experiment remains unevaluated.

## Reference dependency exposure

The December 13, 2026 OSV lookup covered nine exact Python reference and bootstrap versions. It returned eight unique advisories for Soup Sieve 2.8.1. The affected paths involve user-controlled CSS selectors or selector constructs outside this scope. The pinned oracle's tested invocations accept controlled HTML fixtures and use fixed built-in selectors. User-supplied CSS and external service use are outside the evaluation. Keep this environment local to reference reproduction. Changing the pin would change the evaluated reference environment and require a new freeze and benchmark. [Soup Sieve reviewed advisories](https://github.com/facelessuser/soupsieve/security/advisories)

## Independent candidate source review

The read-only candidate reviewer cleared the critical and high-severity checks within the exercised scope. Both application crates forbid unsafe code and keep the input, parsing and output path inside the native process. The December 13, 2026 OSV query returned zero matches across the 40 locked registry versions in the Codex build and the single locked registry version in the Claude Code build.

- **Medium.** Both candidates buffer input and output. The Codex implementation also retains a DOM. The Claude Code implementation traverses a buffered document incrementally with an element stack. The measurements cover controlled local inputs.
- **Medium.** The Claude Code candidate converts arguments with `to_string_lossy()` before opening file operands. A Linux filename containing non-UTF-8 bytes may change during conversion. The frozen fixtures use readable UTF-8 filenames. This known limitation applies to the Claude Code candidate.
- **Low.** Upstream help shows deferred selector options. Maintaining byte-exact help preserves those examples. The compatibility matrix describes supported execution paths.

## Engineering review provenance

- The workflow and host workers designed the controller and adapter components, then reviewed the integrated code read-only and identified the first-pass overwrite and role-name collision defects. The integrated controller and adapters are in `4a1d35e`.
- The separate target/evaluation worker selected and pinned the reference, independently committed the private corpus and ran both first-pass evaluations. The pre-implementation freeze is `035459d`.
- Independent documentation and candidate reviews checked the 43-entry public freeze, observed license and provenance, and read both native source trees for scoped behavior and operational gaps. Audit corrections and policy tests are in `0dcc702`. The exact candidate sources and Linux CI replay are in `56b2809`.
