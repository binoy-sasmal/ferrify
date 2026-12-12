# Ferrify architecture decisions

## Linux execution and scope

v0.1 targets Linux x86-64, including WSL2. The CLI launches explicit argument vectors in clean temporary working directories. It supports a single `{{fixtures}}` substitution, controlled locale and environment, binary-safe pipes and an optional fixture file on stdin. The config must describe trusted tools and immutable input files. On capture failure the runner signals the original process group and the direct child. Descendants that explicitly leave the group are outside teardown coverage. Filesystem effects are outside differential comparison.

The build machine uses WSL2 Ubuntu 24.04 with Rust 1.91.1. Rust and the linker were provisioned in a dedicated WSL user cache because the distribution lacked a C compiler. Linux contributors and CI can use their regular system linker. No global settings or system packages were changed on the host.

## Differential evidence

Each observation contains stdout, stderr and either an exit status or a Unix signal. Text and stderr use exact bytes. JSON ignores object member order while retaining array order, JSON types and numeric token distinctions. Input path, executable and snapshot identities are SHA-256 fingerprints of declared artifacts. They detect stale or accidentally modified evidence. The hashes provide integrity checks for a trusted local workflow. Users list interpreter dependencies or wrapper inputs in `inputs` when they need those files included in provenance.

Fixture fingerprints describe regular files. Cases that depend on the fixture directory's absolute path or on empty directory topology need fresh evidence after relocation or topology changes. Generic holdout coverage checks case IDs and tool identities. The case study checks the separately authored corpus against its seal.

Each captured stream has a configured byte limit and the number of concurrent jobs is bounded. Reference recording keeps its complete case observations in memory until the snapshot is written. Keep suites and output caps small enough to fit the machine.

The case study keeps frozen, portable oracle observations in Git. A local Ferrify recording also binds evidence to the installed reference launcher and explicitly declared installed source files. Reproduce such a recording locally because Python virtual-environment entry points include an absolute interpreter path. The candidate must meet the pre-frozen oracle observations and the independent holdout before release.

## Agent workflow and project naming

The portable skill drives the migration. The Rust executable provides record, comparison and measurement tools. Worker ownership is disjoint. The implementation uses a separate worktree and the evaluator retains the holdout locally until the candidate is frozen. This arrangement provides procedural separation.

Ferrify remains the display and executable name. Cargo packages set `publish = false`. The existing Ferrify family includes an unrelated `ferrify-application` crate. [Crate documentation](https://docs.rs/crate/ferrify-application/latest)

The skill follows the open Agent Skills specification. SkillSpector 2.12.0 completed all four draft files, scored the project-authored `ferrify` skill 0 LOW / SAFE and reported zero findings before placement in `.agents/skills/ferrify`. The project is Apache-2.0, matching the pinned `csv-diff` upstream license. [Agent Skills specification](https://agentskills.io/specification)

## Measurement

Hyperfine was unavailable in the WSL guest. Ferrify uses GNU time for peak RSS and measures monotonic elapsed time via its runner. The same launch, bounded output capture and preflight checks apply to both variants. The benchmark generator fixes input sizes, changes and file hashes before sampling. The target metrics describe the measured host and workloads. [Benchmark protocol](../case-studies/csv-diff/benchmarks/README.md)
