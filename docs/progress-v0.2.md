# v0.2 development ledger

Branch `dev/v0.2.0` starts at released v0.1.0, `92ce91f79e001a0fec20626594836048a192e308`.

| Work | Owner | Depends on | State | Acceptance evidence / next action |
| --- | --- | --- | --- | --- |
| W0 Preflight and interfaces | Root | — | done | Read the plan and checked host versions and configuration paths. Branched from v0.1.0. |
| W1 Controller | Workflow worker and root | W0 | done | Integrated typed phases, claim boundaries, checkpoint store and the audited engine. Read-only review and release checks passed after corrections. |
| W2 Native adapters and skill | Hosts worker and root | W0 | done | Six generated configurations per host, installer tests and a completed SkillSpector scan. Runtime evidence tracked in W5. |
| W3 Release checks | Root, workflow reviewer, host reviewer and docs reviewer | W1, W2 | done | Final local checks passed, including 41 workspace and 14 offline handoff tests, both candidate builds and gates, the v0.1 replays and evidence integrity. [Hosted CI tracks the exact development commit](https://github.com/binoy-sasmal/ferrify/actions/workflows/ci.yml?query=branch%3Adev%2Fv0.2.0). |
| W4 Target and evaluation | Target worker and root | W0 | done | `strip-tags` pinned. Public and independent evaluation frozen in `035459d`. Twenty private cases and their oracle matched two packaging replays. |
| W5 Live migrations | Root, host-native roles and evaluator | W1–W4 | done | Both hosts produced native candidates. Each passed 41 public and 20 independent first-pass cases and all standalone gates. The original runs expired. The follow-up reached controller completion on both hosts and retains the original records. |
| W6 Deadline and recovery follow-up | Root, deadline reviewer, parser reviewer and evaluator | W5 | done | Fixed confirmed persistence and recovery defects. Each host completed ten stages and all eight final gate checks, including 20 new independent cases. Both parsers were reviewed and benchmarked under matched release settings. See the [incident review](v0.2-deadline-review.md) and [follow-up report](../reports/strip-tags-v0.2-followup/README.md). |
| P1 Comparative experiment | Root | W5 | todo | Unevaluated. Historical paired v0.1 experiment stays archived. |
