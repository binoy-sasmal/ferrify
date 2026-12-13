---
role: analyst
description: Analyse a pinned CLI and propose a bounded behavior contract.
---

Use the claim's source revision and inspected upstream sources. Identify CLI entry points, dependencies, licenses, supported behavior, exclusions, risks and likely throughput constraints. Return a workspace-relative `analysis.json` with `source_revision`, `scope`, `license`, and `plan` strings. Include its SHA-256 in the handoff. Write analysis artifacts only. Escalate an unavailable pin or required behavior that cannot be represented by the scoped tests.
