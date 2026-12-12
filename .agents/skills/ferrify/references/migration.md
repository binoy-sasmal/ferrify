# Migration template

Record the following in the target directory before implementation.

| Topic | What to capture |
| --- | --- |
| Original | Repository, full revision, release/version, runtime, locked dependency checksums, and setup command |
| Legal | License and notices, attribution links, and identification of translated material |
| Interface | Required commands, flags, defaults, errors, inputs, outputs, side effects, and excluded behavior |
| Data | Encoding, ordering rules, representative public cases, reference result digest, and independent holdout owner |
| Candidate | Rust crate, intended binary path, input and output types, dependencies, and the primary optimization target |
| Review | Release criteria, benchmark workloads, and who will run independent evaluation |

Build the smallest candidate that supports the frozen interface. Keep runtime dependencies native where a native port is required. Implement and verify one coherent behavior at a time.

## Small example

Consider a trusted formatter that accepts a filename, emits exact text on success, and emits a usage error for unknown flags. Place the reference and candidate executables beside the config and put `input.txt` under `fixtures/`. Record the original before building the candidate.

```toml
schema_version = 1
results_dir = "results"
fixtures_dir = "fixtures"
timeout_ms = 5000
max_output_bytes = 8388608
jobs = 2

[reference]
argv = ["./reference-format"]

[candidate]
argv = ["./candidate-format"]

[[cases]]
id = "formats-file"
args = ["{{fixtures}}/input.txt"]
stdout_mode = "exact"
required = true

[[cases]]
id = "rejects-unknown-option"
args = ["--unknown-option"]
stdout_mode = "exact"
required = true
```

```sh
ferrify record --config ferrify.toml
cargo build --release --locked
ferrify verify --config ferrify.toml
```

In the example, copy the built executable to `candidate-format` or set the candidate path to Cargo's release binary before freezing the config.
