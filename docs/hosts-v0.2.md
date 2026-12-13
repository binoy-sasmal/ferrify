# Ferrify host setup

The host runs the model and creates native subagent sessions. Ferrify's Rust controller holds workflow state and runs acceptance checks on Linux. For Windows hosts, run the Ferrify commands and candidate builds in WSL2 from the corresponding project directory.

Install the CLI from the v0.2.0 release checkout, then point it at the existing migration project. Review the skill source under your local installation policy before enabling it in the target project. [Release installation](../README.md#quick-start) · [Workflow configuration](workflow-v0.2.md)

```bash
cargo install --locked --path crates/ferrify
ferrify --version
ferrify setup --host all --project /path/to/project --dry-run
ferrify setup --host codex --project /path/to/project
# Or use ferrify setup --host claude-code --project /path/to/project
```

The installer writes only project-local files and refuses divergent destinations or symlink paths. It leaves each host's account, trust and approval settings under the host's control. Start a fresh session in the project after installation. Review the installed files and use your usual host trust procedure for a project you trust.

| Host | Configuration | Skill | Native dispatch |
| --- | --- | --- | --- |
| Codex | `.codex/agents/ferrify-*.toml` | `.agents/skills/ferrify-migration/` | Select `ferrify-<role>` as the custom agent type in the native subagent tool. Use a fresh context. |
| Claude Code | `.claude/agents/ferrify-*.md` | `.claude/skills/ferrify-migration/` | Use `Agent` (called `Task` in some tool lists) with `subagent_type` set to `ferrify-<role>`. |

Role and skill installation passed both host rendering and conflict tests. Codex 0.177.3 spawned a native custom Ferrify role with trusted project configuration and `--enable multi_agent_v2`. Initial smoke attempts without that configuration exposed no custom type selector. Claude Code 2.1.346 discovered all six roles. Its first call met an account usage limit and its retry after the reset completed one native `ferrify-analyst` invocation. The worker read the exact installed `ferrify-migration` skill. A native-spawn smoke test establishes host dispatch capability. A completed migration also requires the recorded acceptance gates. [Codex subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents) · [Claude Code subagents](https://code.claude.com/docs/en/sub-agents)

Both hosts produced separate `strip-tags` candidates using specialised subagents. The original controller runs stopped at their deadlines, and both resulting binaries cleared standalone acceptance. The follow-up started new bounded workflows with those same candidate sources and a new evaluator-held corpus. Codex 0.177.3 and Claude Code 2.1.346 are live-validated through all ten stages, including the controller's deterministic final gate. [Original migration evidence](../reports/strip-tags-v0.2/README.md) · [Follow-up receipts](../reports/strip-tags-v0.2-followup/controller-runs.json)

For a one-session read-only smoke check on Codex 0.177.3, start in an inspected project, follow the host's project trust procedure and run `codex exec --sandbox read-only --enable multi_agent_v2 --json 'Open .agents/skills/ferrify-migration/SKILL.md. Use the native ferrify-analyst agent in a fresh context and ask it to confirm that exact skill path. Make no changes.'` Capture its `spawn_agent` and completion events. A write-enabled migration can use the normal project sandbox with exclusive ownership for candidate writers.

In a new host session, ask “Use `ferrify-migration` and its native subagents to migrate the pinned CLI in `migration.toml`. Record real delegation and stop if a required gate blocks.” An explicitly selected single-agent run can use the original `ferrify` skill and direct verification commands. That run supplies no native multi-agent evidence.

The shipped `ferrify-migration` skill was scanned before addition with NVIDIA SkillSpector 2.12 (`--no-llm --format json`). The complete scan exited 0 with score 0, LOW/SAFE, recommendation safe, and no findings. The source is [skills/ferrify-migration](../skills/ferrify-migration/).
