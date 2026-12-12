# Freezing and repairing behavior

Inspect the versioned documentation and test the actual CLI. Start with a useful successful invocation, a no-change case where appropriate, and representative failures. Add ordering, escaping, non-ASCII text, empty values, and boundary cases relevant to the target.

- Compare exit status and stderr exactly. Compare stdout bytes by default. Choose structural JSON only for cases whose complete stdout is valid JSON.
- Structural JSON permits object-key reordering. Preserve array positions, duplicates, types, and values. Document any excluded behavior in the contract before recording.
- Pin the working directory assumptions, locale, explicit environment, and dependency versions. Repeat the original and investigate instability before declaring the suite frozen.
- Capture original results, corpus identity, and comparator settings together. Reproduce independently from the lock when necessary and compare reproduced observations with the frozen outputs.
- Check the verifier against a deliberate mismatch, invalid JSON if applicable, and a subprocess failure. Require actionable evidence and the expected nonzero status.

Triage setup errors separately from behavioral mismatches. Reproduce a mismatch on the smallest public invocation you can derive, fix the candidate, then rerun the full suite. Record each repair with the failing case, change, command, status, and elapsed time if measured. Keep candidate-generated development cases separate from the frozen suites.

Keep the implementer away from the held-out inputs. Ordinary local workspaces depend on role separation and trust. Preserve the first evaluation after the candidate hash is frozen. Disclosed cases can become development regressions. Use fresh independent cases for a subsequent independent score.
