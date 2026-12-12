# v0.2 development ledger

Branch `dev/v0.2.0` starts at released v0.1.0, `92ce91f79e001a0fec20626594836048a192e308`.

| Work | Owner | Depends on | State | Acceptance evidence / next action |
| --- | --- | --- | --- | --- |
| W0 Preflight and interfaces | Root | — | done | Read the sprint plan; checked host versions and official configuration paths; branched from the release. |
| W1 Controller | Workflow worker and root | W0 | review | Integrated typed phases, bounded policy, exact claims, checkpoint store and real engine integration. Run independent review and final checks. |
| W2 Native adapters and skill | Hosts worker and root | W0 | review | Six generated configurations per host, installer tests and a completed SkillSpector scan. Check host runtime delegation separately. |
| W3 Release checks | Root and workflow reviewer | W1, W2 | in-progress | Run full locked Linux checks, retained v0.1 replay and independent release audit. |
| W4 Target and evaluation | Target worker and root | W0 | in-progress | `strip-tags` selected, original pinned and bootstrapped; freeze public and independent evaluation separately. |
| W5 Live migrations | Root and host-native roles | W1–W4 | in-progress | Claude Code reports account limit. Investigate Codex native role selection. Preserve observed metadata and report gate outcomes. |
| P1 Comparative experiment | Root | W5 | todo | Optional. Historical paired v0.1 experiment stays archived. |
