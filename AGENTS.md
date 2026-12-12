# Working on Ferrify

Read `docs/plan.md` for release priorities and `docs/progress.md` for current ownership. Rust crates forbid unsafe code. For local checks, use the pinned toolchain and `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `cargo build --workspace --release --locked` on Linux.

Coordinate shared manifests and the lockfile with the root orchestrator. Each worker returns changed paths, actual checks and failures, remaining limitations and the next step. Keep the public compatibility contract and its reference observations frozen during migration. Keep independent holdout inputs with the evaluator until the candidate is frozen. A local worktree or temporary directory provides organizational separation; execute only inspected, trusted code.

The portable migration skill lives at `.agents/skills/ferrify/SKILL.md`. Before adding, enabling or updating any agent skill, scan its staged source with the owner's NVIDIA SkillSpector rules, including `--no-llm --format json`. Record the result before adding it to a discovery directory.

Keep benchmark runs sequential on equivalent inputs and preserve observed results. External publication requires explicit owner approval.
