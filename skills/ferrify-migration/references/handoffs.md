# Task handoffs

Preserve `schema_version`, `run_id`, `task_id`, `attempt`, `role`, `contract_id`, and `candidate_id` from the claim. Use `null` for claim identities that are not established. The controller computes each new candidate or contract identity from verified inputs.

Set `status` to `passed`, `failed`, or `blocked`. Use `summary` to describe the actual result and limitations. List the task artifacts requested in the claim under `evidence`. Each entry has a workspace-relative `path` and a `sha256` for the file bytes. Add an `execution_id` only if the host exposes one. Submit once per attempt. A later claim can reject the interrupted attempt's result.

Give Verifier the locked public configuration and current executable. Give Reviewer the final frozen identity and evaluator report. Keep independent cases separate from the candidate author's workspace. Worktree-based separation depends on host permissions. Label it as procedural if permissions cannot enforce access restrictions.

Keep the verification fixtures and command arguments unchanged when repairing a failure. Record counterexamples and infrastructure failures distinctly. Qualify runtime and peak RSS claims by the measured workload and environment.
