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

The tests shuffle invented networks and compare every answer, text for text. Thousands of generated networks (rings,
sites, switches on cables, open sources, recorded links) are also built in shuffled orders, changed step by step, and
compared with plain searches: sources, the way to a source, consumers behind, feeders, part questions and the survey.

## Cost

The work grows with the network, not with the length of a line or the size of the reach.

| On a street of 484,001 elements (22,000 sections) | Time on a laptop |
|---|---|
| `survey` every line end within 5 m | about 0.6 s |
| infer the connections (first read after `set_reach`) | about 0.6 s |
| `check` | about 0.1 s |
| `accept` 22,000 saved answers, then `check` | about 0.005 s |
| `feeders` | about 0.05 s |
| `count_behind` for every element | about 0.05 s |

Run it yourself: `cargo run --release --example street -- 22000`.

The spatial grid adapts its cell to the data, so one line across the whole plane takes the memory of a short one, and
a search near a line measures only the segments nearby, however many vertices the line has.

Inference, tracing and questions are worked out on the first read after a change and kept until the next one:

| Call | Inference | Tracing and questions |
|---|---|---|
| `add`, `link`, `link_by`, `separate`, `set_reach` | again | again |
| `set_open` | kept | again |
| `accept`, `reopen`, `place` | kept | kept |
