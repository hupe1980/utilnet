+++
title = "Order and cost"
description = "Order independence, measured performance and how to evaluate a reach policy against held-out labels."
weight = 50

[extra]
search_title = "Order independence and cost on large utility networks"
+++

## Any order, same answer

For the same network state, utilnet returns consistent results regardless of
element insertion order. Apply history edits in their recorded order.

- Each pair keeps its strongest evidence.
- Stable question ids let you review saved answers after an import.
- Questions sort by consumers in doubt, candidates by distance and feeder members by steps from the source. Element ids break ties.

`elements()` follows insertion order. `record_edits()` sorts each group by id without running inference.

Tests compare shuffled imports and edited networks against independent searches.

The isolation tests enumerate all 1,024 edge subsets of a seven-element fixture in both insertion orders. They compare joint losses against plain searches and actual switch changes. The model cannot determine physical operability.

## Cost

Work depends on network size and the density of nearby features. Large reaches and
crowded cells can increase the number of candidate pairs. The eight-item display cap
limits retained details, while inference still considers all eligible candidates.

For paged review, `cargo run --release --example review_pages -- 150000` measures cold preparation separately from 101 warm reads. Unanswered queues index directly into the stored order. Accepted questions require filtering. Mesh decisions can also require selecting by current exposure across the queue. Only the requested rows are copied.

Isolation performs two iterative traversals over tracing pieces and their links plus ordering of controls, sources and results. Scratch space grows linearly with the graph and request.

| On a street of 484,001 elements (22,000 sections) | Median of three release runs on Apple M4 Pro |
|---|---|
| `survey` every line end within 5 m | 607 ms |
| infer the connections (first read after `set_reach`) | 470 ms |
| `check` | 95 ms |
| `accept` 22,000 saved answers, then `check` | 4.5 ms |
| `feeders` | 30 ms |
| `count_behind` for every element | 36 ms |

Construction is timed separately. To reproduce, run `cargo run --release --example street -- 22000`.

The grid adjusts cell size to the extent of the drawing. A search measures candidate segments in nearby cells. Many vertices in one cell can still make a search expensive.

Inference, tracing and questions are worked out on the first read after a change and kept until the next one:

| Call | Inference | Tracing and questions |
|---|---|---|
| `add`, `link`, `link_by`, `link_ends`, `link_ends_by`, `separate`, `set_reach` | again | again |
| `name_end`, `clear_names` when candidates change | again | again |
| `set_open` | kept | again |
| `accept`, `reopen`, `place` | kept | kept |

Direct routes use a pair lookup and skip building the trace index. With no
open elements the bypass query skips inference entirely. Longer routes use breadth-first search
with linear worst-case time and space in the piece graph. Closed endpoints in
different parts return immediately. Ring detection builds a spanning forest and
walks each independent cycle. Its cost includes ordering and the total size of
the witnesses, which can exceed the number of connections in a dense mesh.
The review pass skips cycle detection in parts with fewer than two feeds.

After inference, `connection_count()` takes constant time. The first nonempty
connection window sorts one index per connection by endpoint rank. For E pairs
this costs O(E log E) time and retains one machine word per pair. Subsequent
pages jump straight to the offset and visit only the rows returned. Switch
changes preserve the order. The owned `connections()` call copies all rows.

The first `neighbours` call builds sorted adjacency from recorded and inferred links.
Later calls look up just the incident pairs. Tracing and schematic layout reuse this
adjacency. Switch changes preserve it. Review finds a saved question by id and compares
its facts without cloning and sorting the full question list.

## Testing a reach policy

Use the same held-out drawing for both calls. The reference pairs stay outside
the drawing. Adding them with `link` would remove them from evaluation.

```rust
use utilnet::{Coord, Element, LineEnd, Network, Reach, Role};

let mut net = Network::new();
net.add(Element::line("L", "cable", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
net.add(Element::point("K", Role::Device, "joint", Coord::new(11., 0.)))?;
let positives = [("L", "K")];
let ends = [("L", LineEnd::End)];
let touch = net.score(&positives, &[], &ends)?;
assert_eq!((touch.missed, touch.loose, touch.precision()), (1, 1, None));
net.set_reach(Reach::new().object("joint", 2.));
let reach = net.score(&positives, &[], &ends)?;
assert_eq!((reach.tp, reach.loose, reach.negatives), (1, 0, 0));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The second argument holds independently confirmed non-joins. Each unordered
pair counts once. Contradictions fail even for recorded or unmapped pairs.
Missing ids, self-pairs, containers, ineligible recorded-only inputs and ends on non-lines contribute to
`excluded`. An empty end list skips end evaluation. An ambiguous end and a
missed pair can describe the same event, so keep those counts separate.

Score each held-out group before accepting or separating. Remove feeder
labels first. Pool disjoint groups by adding counts before computing rates.
Review small groups for disclosure risk before sharing aggregate results.

Run `cargo run --release --example score` in the repository. The invented example
compares touch alone with a fixed reach on separate evaluation groups. Touch finds
one of three known joins. Reach finds two, adds one known wrong join and makes
one prediction without a label. Only three of four predictions can be judged.
Precision on judged predictions is 2/3. Recall on known joins is also 2/3.

Freeze the coordinate system, mapping, groups and policy before opening withheld labels.
Keep recorded links separate. Count loose and ambiguous ends over eligible ends.
A missing label cannot establish a wrong join. Rates with no denominator are unavailable.
Positive-only labels cannot establish general precision. Review wrong joins alongside
coverage before changing a policy. These invented scores say nothing about field accuracy.

## Stacked points

The survey needs one nearest point per kind. For points of the same kind at
exactly the same coordinates it measures only the one with the smallest id.
Positive and negative zero represent the same coordinate. Inference still sees
every candidate, so a stack can still raise a question.
