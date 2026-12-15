+++
title = "Security"
description = "Check input limits, review ambiguous geometry and learn how to report a security issue privately."
weight = 60

[extra]
search_title = "Handling untrusted GIS data"
+++

The Rust core runs in memory and performs no I/O. Your importer controls file
sizes, coordinate conversion and access to network records.

## Validate GIS input

- Use projected metres. Coordinates must be finite and within ±100,000 km on
  each axis. A survey radius is limited to 1 mm through 100 m.
- Bound feature and vertex counts before import. Dense geometry can increase
  the number of nearby segments even when the result list is short.
- Treat IDs, field names and attribution as untrusted text. Escape them for your display
  or logging format. A recorded link states what the caller supplied.
- Serialized proximity distances must be finite and within the model range.
  A recorded connection cannot also carry inferred evidence.

## Review uncertain connections

Inspect [ambiguous ends](@/docs/questions.md) before relying on a trace.
A question shows at most eight candidates. Check the total and whether the
impact estimate is complete. A site with more than eight points stays unresolved.

Save accepted IDs and separated pairs with the drawing. After reimport,
[compare saved evidence](@/docs/answers.md) before reapplying a decision.
A stable question ID can refer to changed geometry.

## Report a vulnerability

Use [GitHub security advisories](https://github.com/hupe1980/utilnet/security/advisories/new)
for private reports. Reproduce the issue with invented geometry. Keep real network
data out of public issues.
