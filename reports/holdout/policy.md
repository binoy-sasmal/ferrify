# Independent csv-diff evaluation policy

This suite tests behavior required by the pre-migration public compatibility contract. The original executable is the pinned csv-diff 1.2 reference configured by that contract.

Before candidate implementation, collect the reference observation for every case twice. Each observation must agree with the first under the case comparator. Freeze the config, policy, fixture bytes and reference observations under SHA-256. All cases are required. Stderr and process termination must match exactly. Exact stdout requires byte equality. Structural JSON permits object-key reordering and representation whitespace and preserves array order, multiplicity, types, values and numeric tokens.

After the candidate source revision and release binary SHA-256 have been recorded, check the freeze and run Ferrify verification once against that binary. Retain the first-pass evidence and status even when a case fails. Tool failures, mismatches and missing cases fail the run. A repair informed by a holdout failure requires a new, separately frozen holdout suite for a new independent score.

The evaluator's files are in a distinct local directory during implementation and evaluation. This provides procedural separation. The same candidate binary and reference must be used for public verification, evaluation and benchmark comparison.
