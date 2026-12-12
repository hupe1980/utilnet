+++
title = "Security"
description = "The threats to a network model fed with data from elsewhere, and how utilnet answers each."
weight = 60

[extra]
search_title = "Security of a network model fed with untrusted GIS data"
+++

utilnet works on data from elsewhere: exports, other teams' GIS, files of unknown origin. A panic, an endless loop, or
time and memory out of proportion to the input is a bug.

| Threat | Answer |
|---|---|
| A wrong join that looks right | no guesses: several candidates or none is a question; a crossing is not a joint |
| An answer that does not show yet | inference follows every change; nothing has to be run again |
| Stacked duplicates joined silently as a site | sites are off unless set; more than eight points are a crowd and stay a question; two sites in reach ask |
| Points chained into a site far wider than its distance | the same eight-point limit; `sites()` lists every site for review |
| Two separate feeds read as one site, hiding a several-sources question | only the sources of one site count as one feed; a source anywhere else in the part still asks |
| A path or count through a joint that disagrees with the sources | the pieces of a line exist only for tracing; an open point does not cut it; tested against lines cut by hand |
| An inference replacing what the data state | recorded connections are never replaced |
| Answers that change with the order of the data | every answer is ordered by id; the strongest evidence of a pair wins; shuffled and generated networks are tested |
| Check and tracing that disagree | an open source feeds in both; every answer is compared with plain searches on generated networks |
| A survey that misreports or stalls | its distance is clamped to 1 mm … 100 m; it reads the drawing only and is compared with measuring every element |
| Question ids that drift between imports | ids are built from your ids alone; part ids from the smallest id |
| A question hidden by an acceptance nobody sees | `accepted()` lists every acceptance; accepted and asked together are every question |
| A forged or stale answer replayed | `accept` refuses ids the current check does not ask, naming them escaped |
| A wrong join coming back on the next import | a separated pair is never inferred at any step; the later of `link` and `separate` wins |
| Replaying thousands of answers | questions are worked out once per state; 10,000 acceptances are tested against a time bound |
| One long line exhausting memory | the grid adapts its cell; a line across the whole plane is tested |
| Stacked duplicate points or crowded ends | at most eight candidates per question; more than eight meeting ends is a question, not a joint |
| NaN, infinite or huge coordinates and reaches | coordinates beyond 100,000 km or not finite are refused; reach is clamped, NaN is zero |
| Huge weights overflowing a count | every sum of weights is 64-bit and saturating, also on 32-bit WebAssembly |
| A line of a million vertices near many points | searches measure only the segments in nearby cells |
| Quadratic tracing | one index per state of the network, a dominator tree; `count_behind` in constant time |
| Ids that rewrite a terminal or forge a log line | control characters are escaped in every message |
| Real network data in the repository | tests use invented networks only |

utilnet does no I/O, has no required dependency and builds for WebAssembly. Report vulnerabilities privately through
[GitHub security advisories](https://github.com/hupe1980/utilnet/security/advisories/new). Do not attach real network
data to public issues: an invented example that shows the problem is enough.
