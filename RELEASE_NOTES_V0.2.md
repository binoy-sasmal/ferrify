# Ferrify v0.2.0 draft

- Add a native Rust migration workflow controller with a versioned checkpoint, task ownership, exact handoffs, bounded attempts and deterministic verification and benchmark gates.
- Ship shared canonical role definitions and a portable multi-agent skill. `ferrify setup` renders project-scoped native Codex and Claude Code configurations with conflict checks and dry-run support.
- Add the pinned `strip-tags` case study and two separately implemented native ports. Each passed all 41 public cases and all 20 independent first-pass holdout cases. On the primary 10,000-article WSL2 workload, the default Codex port measured 57.09× speedup and 67.85% lower median peak RSS. The Claude Code comparison measured 218.32× speedup and 94.99% lower median peak RSS against its own paired Python samples.
- Preserve the v0.1 `csv-diff` results and single-agent skill. Existing commands remain available.

Both hosts exercised real native delegation. The live controller runs expired before finalization. The standalone acceptance gates passed all eight checks on each build. Hosted CI on the development commit is pending. The optional comparative agent experiment remains unevaluated. [Audit](AUDIT_V0.2.md) · [Native runs and measurements](reports/strip-tags-v0.2/README.md) · [Host setup](docs/hosts-v0.2.md) · [Workflow protocol](docs/workflow-v0.2.md)
