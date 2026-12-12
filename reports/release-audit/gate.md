# Ferrify Release evidence

Gate exit status `0`.

- `public-verification` Passed — 48/48 required cases passed
- `holdout-verification` Passed — 22/22 required cases passed
- `holdout-coverage` Passed — 22 required cases (minimum 15), disjoint case IDs true
- `holdout-identities` Passed — public and holdout executable identities and environments must agree
- `benchmark-verification` Passed — 3/3 required workloads verified and measured
- `benchmark-identities` Passed — public and benchmark executable identities and environments must agree
- `benchmark-repetitions` Passed — 3 warm-ups and 10 measured runs per side (minimum 3 and 10)
- `primary-improvement` Passed — mixed-100k measured 3.233× speedup and 63.06% peak RSS reduction

## Public verification

48 passed, 0 mismatched, 0 skipped, 0 unsupported, and 0 infrastructure errors across 48 cases. Stdout uses 25 exact and 23 structural JSON comparisons.

Reference identity `2f76d1a0329c255c7f9722006dbb489888a27184e52b5e9572e5b5e1213a3818`. Candidate identity `0d4330454de2d38bd158c6efa8b999b8a4d59f42769e292be845492e28f236b0`. Snapshot `5627bab016fff505792de19ac3f23deb5c58e3e192e46fe3b97cd6f8002972d9`.

## Holdout verification

22 passed, 0 mismatched, 0 skipped, 0 unsupported, and 0 infrastructure errors across 22 cases. Stdout uses 11 exact and 11 structural JSON comparisons.

Reference identity `2f76d1a0329c255c7f9722006dbb489888a27184e52b5e9572e5b5e1213a3818`. Candidate identity `0d4330454de2d38bd158c6efa8b999b8a4d59f42769e292be845492e28f236b0`. Snapshot `59b5506156904c6307cad64f32489e6172b85155e0f682541f6066f0f202dee5`.

## Benchmarks

Sequential, alternating order with warm caches. Full output is checked before timing and each sample is compared with that executable's preflight output. Monotonic wall nanoseconds span GNU time launch through reaping, including CLI startup and overlapping pipe capture. Exit polling can add up to one 1 ms polling interval plus scheduling delay. Peak RSS is GNU time %M in KiB for the command, with the Linux inherited RSS floor for small processes. The metric does not sum concurrent process-tree memory.

3 warm-ups and 10 measured runs per side and workload. Equal-work preflight compares full stdout, stderr, and exit status.

Host `Ubuntu 24.04.1 LTS`, kernel `Linux 6.18.58.1-microsoft-standard-WSL2 x86_64`, CPU `AMD Ryzen 7 7735HS with Radeon Graphics` with 16 logical CPUs and 6940548 KiB visible memory. GNU time `time (GNU Time) UNKNOWN` with package version `1.9-0.2build1`. Measured at Unix timestamp `1797097785`.

| Workload | Side | Samples | Wall median ms | Wall range ms | Peak RSS median KiB | Peak RSS max KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `unchanged-1k` | Reference | 10 | 587.614 | 546.318–664.598 | 19676 | 20012 |
| `unchanged-1k` | Candidate | 10 | 27.091 | 25.262–31.224 | 2678 | 2744 |
| `mixed-10k` | Reference | 10 | 726.574 | 628.111–817.389 | 33754 | 33992 |
| `mixed-10k` | Candidate | 10 | 72.582 | 66.415–82.958 | 8268 | 8348 |
| `mixed-100k` | Reference | 10 | 1655.530 | 1582.958–1784.496 | 173266 | 173452 |
| `mixed-100k` | Candidate | 10 | 512.076 | 507.279–531.193 | 64010 | 64080 |

- `unchanged-1k` measured 21.690× speedup and 86.39% peak RSS reduction.
- `mixed-10k` measured 10.010× speedup and 75.51% peak RSS reduction.
- `mixed-100k` measured 3.233× speedup and 63.06% peak RSS reduction.

Primary workload `mixed-100k`. The 1.5× time target was met. The 25% peak RSS target was met.

Raw samples, workload and output hashes, and invocation arguments are in the JSON report and the original `benchmarks.json`.

## Limits

These observations cover the supplied cases and workload inputs. Filesystem effects are outside the comparison. Holdout independence and excluded features are documented in the migration contract and evaluator log. Warm-cache results depend on the host and include process startup.

