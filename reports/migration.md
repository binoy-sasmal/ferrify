# Ferrify Release evidence

Gate exit status `0`.

- `public-verification` Passed — 48/48 required cases passed
- `holdout-verification` Passed — 22/22 required cases passed
- `holdout-coverage` Passed — 22 required cases (minimum 15), disjoint case IDs true
- `holdout-identities` Passed — public and holdout executable identities and environments must agree
- `benchmark-verification` Passed — 3/3 required workloads verified and measured
- `benchmark-identities` Passed — public and benchmark executable identities and environments must agree
- `benchmark-repetitions` Passed — 3 warm-ups and 10 measured runs per side (minimum 3 and 10)
- `primary-improvement` Passed — mixed-100k measured 2.933× speedup and 63.05% peak RSS reduction

## Public verification

48 passed, 0 mismatched, 0 skipped, 0 unsupported, and 0 infrastructure errors across 48 cases. Stdout uses 25 exact and 23 structural JSON comparisons.

Reference identity `b46c1a50dd2b311c3c3bda12a28f105a39d7a707adf6a25390e1cdd5fa557386`. Candidate identity `2e4b3c3cf358c6ba505af39c2814fc222f49cf5f7e860b5ef01be09ea849a773`. Snapshot `a1e64425db70ab7eec3c1ca05f30382111a2d27b22a29e3f71994988bf48c9ca`.

## Holdout verification

22 passed, 0 mismatched, 0 skipped, 0 unsupported, and 0 infrastructure errors across 22 cases. Stdout uses 11 exact and 11 structural JSON comparisons.

Reference identity `b46c1a50dd2b311c3c3bda12a28f105a39d7a707adf6a25390e1cdd5fa557386`. Candidate identity `2e4b3c3cf358c6ba505af39c2814fc222f49cf5f7e860b5ef01be09ea849a773`. Snapshot `8c6b0201d042cc444e4cd8f9e915f3fff25ab164b5883a51524092df9d493872`.

## Benchmarks

Sequential, alternating order with warm caches. Full output is checked before timing and each sample is compared with that executable's preflight output. Monotonic wall nanoseconds span GNU time launch through reaping, including CLI startup and overlapping pipe capture. Exit polling can add up to one 1 ms polling interval plus scheduling delay. Peak RSS is GNU time %M in KiB for the command, with the Linux inherited RSS floor for small processes. The metric does not sum concurrent process-tree memory.

3 warm-ups and 10 measured runs per side and workload. Equal-work preflight compares full stdout, stderr, and exit status.

Host `Ubuntu 24.04.1 LTS`, kernel `Linux 6.18.58.1-microsoft-standard-WSL2 x86_64`, CPU `AMD Ryzen 7 7735HS with Radeon Graphics` with 16 logical CPUs and 6940548 KiB visible memory. GNU time `time (GNU Time) UNKNOWN` with package version `1.9-0.2build1`. Measured at Unix timestamp `1797092743`.

| Workload | Side | Samples | Wall median ms | Wall range ms | Peak RSS median KiB | Peak RSS max KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `unchanged-1k` | Reference | 10 | 474.893 | 460.263–538.402 | 19544 | 19984 |
| `unchanged-1k` | Candidate | 10 | 22.097 | 20.730–28.506 | 2688 | 2724 |
| `mixed-10k` | Reference | 10 | 564.106 | 535.232–587.016 | 33686 | 34016 |
| `mixed-10k` | Candidate | 10 | 60.310 | 56.461–62.518 | 8294 | 8436 |
| `mixed-100k` | Reference | 10 | 1334.130 | 1302.960–1494.867 | 173186 | 173340 |
| `mixed-100k` | Candidate | 10 | 454.807 | 445.503–510.713 | 63994 | 64144 |

- `unchanged-1k` measured 21.491× speedup and 86.25% peak RSS reduction.
- `mixed-10k` measured 9.353× speedup and 75.38% peak RSS reduction.
- `mixed-100k` measured 2.933× speedup and 63.05% peak RSS reduction.

Primary workload `mixed-100k`. The 1.5× time target was met. The 25% peak RSS target was met.

Raw samples, workload and output hashes, and invocation arguments are in the JSON report and the original `benchmarks.json`.

## Limits

These observations cover the supplied cases and workload inputs. Filesystem effects are outside the comparison. Holdout independence and excluded features are documented in the migration contract and evaluator log. Warm-cache results depend on the host and include process startup.

