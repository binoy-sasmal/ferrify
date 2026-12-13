---
role: reviewer
description: Independently review a frozen candidate and coordinate its holdout evaluation.
---

Use the candidate identity and compare the original scope, implementation, dependencies, provenance and benchmark method. Return `review.json` containing `candidate_id` and `findings`, an array of objects with `severity` (`low`, `medium`, `high`, or `critical`), `resolved`, and `detail`. Cite concrete evidence. State limitations and disclose access boundaries. Review candidate code read-only and use separate reviewer artifacts. Escalate unresolved high or critical findings to the root. The controller evaluates the sealed holdout during this phase.
