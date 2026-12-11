+++
title = "Order and cost"
description = "The same answers whatever order the data arrive in, and work proportional to the network, measured."
weight = 50

[extra]
search_title = "Order independence and cost on large utility networks"
+++

## Any order, same answer

Exports come in whatever order the database returns. utilnet's answers do not depend on it:

- the same connections, with the same basis: the strongest evidence of a pair wins, whichever end is seen first;
- the same question ids, built from your ids alone, so saved answers replay on a new import;
- the same order in every list: questions by consumers in doubt then id, sources by id, neighbours by id, candidates
  by distance then id, feeder elements by steps from the source then id, accepted ids and separations by id.

The tests shuffle invented networks and compare every answer, text for text.

## Cost

The work grows with the network, not with the length of a line or the size of the reach.

| On a street of 484,001 elements (22,000 sections) | Time on a laptop |
|---|---|
| `connect` | about 0.5 s |
| `check` | about 0.15 s |
| `accept` 22,000 saved answers, then `check` | about 0.005 s |
| `feeders` | about 0.05 s |
| `count_behind` for every element | about 0.05 s |

Run it yourself: `cargo run --release --example street -- 22000`.

The spatial grid adapts its cell to the data, so one line across the whole plane takes the memory of a short one.
Tracing and questions are worked out once per state of the network and reused until the next change: `add`, `link`,
`separate`, `set_open` and `connect` start afresh; `accept` and `reopen` do not.
