# Paired agent experiment

This experiment measured the original assisted and baseline binaries. After the original release gate passed, a fresh Codex subagent ported the same frozen `csv-diff` 1.2 CLI scope in `.local-dev/baseline`. Both agents inherited the session's default model. Exact model build identifiers and token usage were unavailable. Both received the pinned source and dependency setup, frozen public inputs and public oracle outputs. The assisted agent used the Ferrify skill and CLI. The baseline agent used its own comparison script, upstream tests and exploratory cases. They worked in separate local directories. The evaluator kept holdout inputs outside the assigned migration workspaces before each freeze. This separation depends on the agents following their assigned workspaces.

Root provisioned both workspaces and the toolchain. Each agent wrote and repaired its own candidate. The assisted checkout creation and final trace timestamps were about 12m34s apart. The baseline launch and final trace timestamps were about 9m44s apart. These are elapsed workflow times. The runs used shared toolchain caches and differed in implementation, test activity and setup timing. [Assisted trace](../../case-studies/csv-diff/MIGRATION.md) · [Baseline trace](baseline-trace.md)

| Common evaluation | Ferrify-assisted candidate | Baseline candidate |
| --- | ---: | ---: |
| Frozen public cases | 48/48 | 48/48 |
| Independent holdout, first pass for each candidate | 22/22 | 22/22 |
| Full-output benchmark workloads | 3/3 | 3/3 |

The original executable, controlled environment, fixture hashes and workload arguments matched. The same evaluator used the same comparison and measurement protocol, including three warm-ups and 10 runs per side. The two benchmark sessions began about 25 minutes apart on the same WSL2 host. WSL reported an 8 KiB difference in guest memory between sessions. [Checked experiment metadata](run.json)

| Workload | Assisted Rust median ms / KiB | Baseline Rust median ms / KiB | Python in baseline session median ms / KiB |
| --- | ---: | ---: | ---: |
| Unchanged 1k | 22.10 / 2,688 | 24.78 / 2,896 | 493.05 / 19,772 |
| Mixed 10k | 60.31 / 8,294 | 67.28 / 9,226 | 541.88 / 33,860 |
| Mixed 100k | 454.81 / 63,994 | 576.94 / 72,432 | 1,312.69 / 173,276 |

Both candidates passed the same 70 frozen acceptance cases. At 100k rows, the assisted implementation had 21.17% lower median wall time and 11.65% lower median peak RSS in the two observed sessions. The recorded baseline window was shorter and began at a different workflow step. A single pair with different implementations, work patterns and timing boundaries cannot establish a causal effect of the tool or skill.

The baseline binary SHA-256 was `3cf9b0be2a7b0a81583034eea1f9728259c8d774c6defb829080bd31e0166733` before and after the evaluation. The assisted binary and its measurements are archived in the main report. [Baseline source diff](baseline-source.patch) · [Baseline public results](baseline-public.json) · [Baseline holdout results](baseline-holdout.json) · [Baseline raw samples](baseline-benchmarks.json) · [Assisted raw samples](../benchmarks.json)

The recorded evaluator command references the original ignored `.local-dev` workspace. The tracked source diff and artifacts support inspection and metric recomputation. [Evaluator run metadata](run.json) · [Release audit](../../AUDIT.md)
