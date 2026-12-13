# Ferrify v0.2 development audit

## Release status

This document tracks the v0.2 development branch. A successful native spawn, a deterministic workflow simulation and a complete live migration are separate results. Review applies to the host wiring and Rust controller as developed from `v0.1.0`. Hosted CI and publication are pending owner review.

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

The delegated workflow and host reviewers had worked on portions of the design. They reviewed the integrated implementation without writing files or reading any held-out inputs. The target evaluator prepared and pinned 20 cases independently from the migration writers. The v0.1 audit and evidence remain under their original paths.

## Local release gates

On Ubuntu 24.04 WSL2 with Rust 1.91.1, workspace formatting, locked Clippy with warnings denied, all 39 workspace tests and the locked release build passed. The v0.1 frozen checks also replayed 48/48 `csv-diff` public cases and 22/22 disclosed holdout cases. The new build passed a fresh stdin quick-start through `init`, `record`, `verify`, `gate` and `report`. The sprint branch has no hosted CI result yet.

## Reference dependency exposure

The December 13, 2026 OSV lookup covered nine exact Python reference and bootstrap versions. It returned eight unique advisories for Soup Sieve 2.8.1. The affected paths involve user-controlled CSS selectors or selector constructs outside this scope. The pinned oracle's tested invocations accept controlled HTML fixtures and use fixed built-in selectors. User-supplied CSS and external service use are outside the evaluation. Keep this environment local to reference reproduction. Changing the pin would change the evaluated reference environment and require a new freeze and benchmark. [Soup Sieve reviewed advisories](https://github.com/facelessuser/soupsieve/security/advisories)
