# Ferrify implementation ledger

| ID | Owner | Depends on | State | Acceptance and next action |
| --- | --- | --- | --- | --- |
| W0 | Root | — | done | Empty Git repository initialized. Ubuntu WSL2, pinned Rust 1.91.1, portable Zig linker, GNU time and CPython 3.12.3 available. Workspace check and initial release build passed. |
| W1 | Systems | W0 | review | Linux subprocess runner and negative tests implemented. Root reviewing teardown and running integration checks. |
| W2 | Verification | W0, W1 | review | Comparator, snapshot, verify and provenance implemented and wired. Negative and stale-evidence tests in progress. |
| W3 | Benchmark | W2 | todo | Verified workloads, raw wall/RSS samples, gate and generated reports. |
| W4 | Skill/reference | W0 | review | csv-diff 1.2 pinned. Upstream tests 24/24. Frozen oracle replay 48/48. SkillSpector 0 LOW / SAFE, zero findings. Awaiting Ferrify-native recording and local freeze commit. |
| W5 | Migration | W2, W4, W6 freeze | todo | Native release binary, public verification and repair trace. |
| W6 | Evaluation | W4, W5 final | in-progress | Independent agent preparing confidential holdout before candidate work starts. |
| W7 | Root | W1–W6 | todo | Review, quality checks, CI, reproduction, local history and release notes. |

Initial workspace contained only `docs/plan.md` and lacked git metadata. Windows sandbox denied access to the WSL service. Approved WSL execution enabled development without modifying shell profiles or installing system packages.
