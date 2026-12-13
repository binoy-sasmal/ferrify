# Ferrify v0.2.0

- Add a native Rust migration workflow controller with a versioned checkpoint, task ownership, exact handoffs, bounded attempts and deterministic verification and benchmark gates.
- Ship shared canonical role definitions and a portable multi-agent skill. `ferrify setup` renders project-scoped native Codex and Claude Code configurations with conflict checks and dry-run support.
- Add the pinned `strip-tags` case study and two independently implemented native ports. The compatibility contract covers scoped HTML text extraction, whitespace minification, stdin and file handling, and selected CLI diagnostics. The HTML5 DOM port is the default based on the independent parser review.
- Preserve timeouts and first-pass checkpoints through deterministic recovery policies. Finalize validates both working evidence and archived receipts, and its attempt-scoped output permits an in-budget retry after interruption.
- On the verified 10,000-article WSL2 workload, the default HTML5 DOM port measured 55.73× speedup and 67.82% lower median peak RSS. The buffered comparison measured 213.28× speedup and 94.99% lower median peak RSS. The ports used identical release settings and separate paired measurements against Python.
- Preserve the v0.1 `csv-diff` results and single-agent skill. Existing commands remain available.

Both Codex and Claude Code completed ten controller stages with native subagents and passed all eight final gate checks. Each port passed 41 public and 20 fresh independent first-pass cases. The new bounded runs reused their original migration source trees. Earlier expired checkpoints and their separately recorded first-pass evidence remain archived. The optional comparative agent experiment remains unevaluated. [Audit](AUDIT_V0.2.md) · [Follow-up native runs and measurements](reports/strip-tags-v0.2-followup/README.md) · [Original migration evidence](reports/strip-tags-v0.2/README.md) · [Host setup](docs/hosts-v0.2.md) · [Workflow protocol](docs/workflow-v0.2.md)

These are measurements of two different ports against their own paired Python samples. The study establishes live support for both hosts and makes no controlled model-ranking claim. Compatibility remains limited to the frozen evaluation scope. [Compatibility matrix](case-studies/strip-tags/SCOPE.md)

Install from the v0.2.0 source checkout with `cargo install --locked --path crates/ferrify` on Linux x86-64 or WSL2. The CLI reports `ferrify 0.2.0`. [Quick start](README.md#quick-start) · [Architecture](README.md#architecture) · [Completed evaluations](README.md#experimental-evaluation)
