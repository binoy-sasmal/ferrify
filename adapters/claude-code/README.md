# Claude Code adapter

Run `ferrify setup --host claude-code --project .` from the target project. Start a new Claude Code session at its root and invoke `/ferrify-migration`. For a claimed role such as `test-designer`, dispatch the native `Agent` tool with `subagent_type` set to `ferrify-test-designer` and the task envelope in its prompt. Use the actual host agent ID if exposed. In a headless session, keep the host's normal permission checks and capture the relevant `stream-json` events. [Host validation](../../docs/hosts-v0.2.md)
