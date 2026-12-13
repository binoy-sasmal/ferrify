# Independent holdout commitment

Before a migration worker wrote candidate code, a dedicated evaluator prepared 20 fresh required cases in a separate workspace directory and ran the pinned Python reference twice. Both executions produced identical stdout, stderr and exit status for every case.

SHA-256 of the evaluator commitment manifest `freeze.json`

```text
82233eb028e4d9905fe84a3a7a7a236b1fac1662111c8e6513511b75a9a42aca
```

The manifest binds the evaluation inputs, exact observations, compatibility scope and reference dependency lock. Inputs stay with the evaluator until the candidate is frozen. The separation is by convention on a shared filesystem. This commitment precedes candidate evaluation and conveys no candidate pass results.
