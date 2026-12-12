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

The delegated workflow and host reviewers had worked on portions of the design. They reviewed the integrated implementation without writing files or reading any held-out inputs. The target evaluator prepared and pinned 20 cases independently from the migration writers. The v0.1 audit and evidence remain under their original paths.
