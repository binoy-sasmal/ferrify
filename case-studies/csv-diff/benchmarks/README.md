# Reproduce the csv-diff benchmarks

Build the candidate in release mode on Linux, bootstrap the original with the pinned Python dependencies, and generate the fixed CSV pairs from the repository root.

```bash
bash scripts/bootstrap-reference.sh
cargo build --workspace --release --locked
python3 case-studies/csv-diff/benchmarks/generate.py
target/release/ferrify bench --config case-studies/csv-diff/benchmarks/ferrify.toml --warmups 3 --runs 10
```

The generator checks each file against [workloads.lock.json](workloads.lock.json). Each dataset has eight columns and uses seed `8021`. The 1k pair has no changes. Mixed pairs update 2% of rows and have 1% removals and 1% additions. `mixed-100k` is the primary workload. [Workload configuration](ferrify.toml)

Run without concurrent builds or evaluations. Ferrify checks the complete output of both binaries before timing a workload. It runs both executables sequentially, alternates run order, buffers stdout and stderr with the same cap, and checks each sample's output against that executable's preflight output. All reported measurements include CLI startup and run with warm caches. The monotonic timer spans GNU `/usr/bin/time` launch through reaping and includes overlapping output capture. Exit polling can add one 1 ms polling interval plus scheduling delay. Fixture generation, environment setup, and the runner's temporary directory setup and cleanup happen outside the interval. Harness overhead matters most on the 1k dataset.

Peak RSS is GNU time's `%M` metric in KiB. Linux can report an inherited RSS floor for smaller programs. The metric does not sum the simultaneous RSS of a process tree. GNU time 1.9 in Ubuntu identifies itself as `UNKNOWN` in `--version`; evidence stores the Debian package version when available and the time binary's SHA-256. A successful sample needs a positive RSS reading.

Raw evidence is in `case-studies/csv-diff/benchmarks/results/benchmarks.json`. It records measured wall nanoseconds, peak RSS, actual args, executable identities, and fixture and output hashes. Reports compute medians and ranges from those samples. Relative runtime is reference median divided by candidate median. Peak RSS reduction is the difference of the two medians divided by the reference median.
