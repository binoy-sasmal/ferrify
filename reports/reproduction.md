# Clean checkout reproduction

On 12 December 2026 a fresh local clone at `6140a1900a6f0691ff53d6a7951ba41355c9928f` reproduced the [README commands](../README.md#reproduce-the-case-study) on the documented Ubuntu WSL2 host. It started with a clean Git worktree and a new Python virtual environment. The rebuilt candidate SHA-256 was again `5545788018f53bef35d3e1ec729a13481b54a1c347588d7c64944a941f09bcd5`.

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --workspace --locked` | Exit 0, 26 tests passed |
| `cargo build --workspace --release --locked` | Exit 0 |
| `cargo install --locked --path crates/ferrify --root target/install` | Exit 0 |
| Installed CLI stdin example | `init`, `record`, `verify`, `gate` and `report` exited 0 |
| Invalid config file type | Named pipe rejected with exit 2 within a three-second deadline |
| Upstream bootstrap and tests | Pinned source and wheel hashes matched. 24 tests passed |
| Public oracle and port | 48 original observations replayed. Candidate passed 48/48 |
| Disclosed holdout replay | 39 digests and 22 frozen observations matched. Candidate passed 22/22 |
| Seeded corpus | Seed and 240 fixture files reproduced. Candidate passed 120/120 |
| Full benchmark and release gate | All three workloads passed output verification. Three warm-ups, 10 measured runs per side and workload. `gate` and `report` exited 0 |
| GitHub Actions | Published `main` at `4c08075d96bec7a0048d919679a7d4a5c03cb2aa` subsequently passed [Linux CI](https://github.com/binoy-sasmal/ferrify/actions/runs/49000588820). |

The benchmark fixture hashes were identical across checkouts. The rebuilt Python launcher has a different absolute virtual environment path, so each checkout records its own executable identity and evidence. The repeat measured 2.931× speedup and 62.97% lower median peak RSS on the primary 100k workload. See the [second run's 60 raw samples](reproduction-benchmarks.json).
