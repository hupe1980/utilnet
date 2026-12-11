# Changelog

## 0.1.0 (2026-12-11)

First release.

- Sources, devices, consumers, lines and containers with the ids of the source data.
- Recorded connections, and connections inferred at line ends by touch, near an object (reach per kind) or near
  another line, each with its basis; questions for ends with several candidates or none.
- Open points; lines placed in ducts and trenches.
- Tracing: sources of an element, the shortest way to a source, the consumers behind an element.
- Checks: parts without a source, parts with several sources, recorded lengths shorter than the ends allow.
- Optional `serde`.
