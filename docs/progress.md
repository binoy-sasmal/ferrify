# Ferrify implementation ledger

| ID | Owner | Depends on | State | Acceptance and next action |
| --- | --- | --- | --- | --- |
| W0 | Root | — | done | Empty Git repository initialized. Ubuntu WSL2, pinned Rust 1.91.1, portable Zig linker, GNU time and CPython 3.12.3 available. Workspace check and initial release build passed. |
| W1 | Systems | W0 | done | Safe Linux process group and bounded output capture. Linux runner tests 9/9, targeted Clippy passed. |
| W2 | Verification | W0, W1 | done | Strict comparator, checked snapshot and verification evidence. Agent suite 18/18 and Clippy passed on Linux. Root compared 48 native oracle observations to the portable freeze byte for byte. |
| W3 | Benchmark | W2 | done | Three workload pairs verified. 60 wall/RSS samples collected sequentially. Primary 100k mixed workload measured 2.93× speedup and 63.05% lower peak RSS. Gate and generated report exited 0. |
| W4 | Skill/reference | W0 | done | csv-diff 1.2 pinned, upstream tests 24/24, public oracle replay 48/48. SkillSpector 0 LOW / SAFE with zero findings on both scans. Frozen in `02f638a`. |
| W5 | Migration | W2, W4, W6 freeze | done | Used scanned skill in `work/migration`. Standalone and integrated verification passed 48/48. Integrated candidate `12cc514`, SHA-256 `5545788018f53bef35d3e1ec729a13481b54a1c347588d7c64944a941f09bcd5`. See migration trace. |
| W6 | Evaluation | W4, W5 final | done | First pass 22/22 (11 exact, 11 JSON), seal verified and published under `reports/holdout/`. Freeze SHA-256 `42c76eb3b1417ee550a3dc8263b7f4d336ec8b766b4c5a66c07cc9c0eb83fe90`. Independent audit confirmed native port and measurement protocol. |
| W7 | Root | W1–W6 | done | Clean clone `6140a19` reproduced installation, 26 Rust and 24 upstream Python tests, 190 compatibility cases, all three workload pairs, and the full release gate. Fixed and reran an observed procfs race in a runner test during integration. Linux CI configured and its commands exercised locally. |
| P1-G | Root | W5 | done | Seed `126071` and the manifest reproduced 120 cases on CPython 3.12. Frozen integrated binary 120/120. |
| P1-B | Baseline, Evaluation | W7 | done | Both variants passed 48 public and 22 holdout cases and three workload preflights. The evaluator's separate 60 baseline samples and command statuses are archived. |
| P2 | Root | W7 | todo | Deferred extra targets, comparators and shrinking to keep the v0.1 release focused. |

Initial workspace contained only `docs/plan.md` and lacked git metadata. Windows sandbox denied access to the WSL service. Approved WSL execution enabled development without modifying shell profiles or installing system packages.
