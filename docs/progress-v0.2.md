# v0.2 development ledger

Branch `dev/v0.2.0` starts at released v0.1.0, `92ce91f79e001a0fec20626594836048a192e308`.

| Work | Owner | Depends on | State | Acceptance evidence / next action |
| --- | --- | --- | --- | --- |
| W0 Preflight and interfaces | Root | — | done | Read the plan and checked host versions and configuration paths. Branched from v0.1.0. |
| W1 Controller | Workflow worker and root | W0 | done | Integrated typed phases, claim boundaries, checkpoint store and the audited engine. Read-only review and release checks passed after corrections. |
| W2 Native adapters and skill | Hosts worker and root | W0 | done | Six generated configurations per host, installer tests and a completed SkillSpector scan. Runtime evidence tracked in W5. |
| W3 Release checks | Root, workflow reviewer, host reviewer and docs reviewer | W1, W2 | review | All local locked checks passed. The default and comparison ports pass eight and six unit tests respectively. The v0.1 replay, standalone candidate gates and independent source review passed. Hosted CI pending. |
| W4 Target and evaluation | Target worker and root | W0 | done | `strip-tags` pinned. Public and independent evaluation frozen in `035459d`. Twenty private cases and their oracle matched two packaging replays. |
| W5 Live migrations | Root, host-native roles and evaluator | W1–W4 | blocked | Both hosts produced native candidates. Both passed 41 public and 20 independent first-pass cases and all standalone gates. The live controller deadlines expired before finalization. See the run report. |
| P1 Comparative experiment | Root | W5 | todo | Unevaluated. Historical paired v0.1 experiment stays archived. |
