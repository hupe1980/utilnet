+++
title = "Tracing and feeders"
description = "Find the shortest path to a source, inspect each hop and identify customers who lose supply when an element is removed."
weight = 40

[extra]
search_title = "Trace supply paths, outages and feeders"
+++

## Open points

An open switch, fuse or valve (`with_open(true)`) separates the network. Tracing reaches an open point and stops:
the switch itself is fed from both sides, but nothing passes through it. A source is a source even when open: it feeds what it is joined to, in tracing, questions and feeders alike.

## Sources and paths

```rust
use utilnet::{Coord, Element, Network, Role};

fn street() -> Result<Network, utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(80.0, 0.0)]))?;
    net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)))?;
    Ok(net)
}

fn main() -> Result<(), utilnet::Error> {
    let net = street()?;
    assert_eq!(net.sources_of("H1")?, ["S1"]); // by id
    assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"])); // fewest steps, ties by id
    assert_eq!(net.elements_behind("C1")?, ["C1", "H1"]);
    let path = net.path_to_source_with_basis("H1")?.unwrap();
    assert_eq!(Some(path[0].basis), net.basis("C1", "H1")?);
    Ok(())
}
```

A line drawn through joints of a kind lines [pass through](@/docs/connections.md#lines-drawn-through-a-point) is traced
as its pieces between them: the path lists the line once per piece and each joint between, such as
`["H", "C", "M", "C", "PoP"]`, and each joint carries what lies behind it. The line keeps its id; nothing else changes.

Each hop borrows the original evidence. A recorded link carries its optional author.
Inferred joins distinguish touch, a point on a line and nearby objects or lines with
their distance in metres. A source has zero hops. An unfed element has no path.

## Whole outages

`elements_behind(id)` lists every element losing its last source, including the cut
itself if fed. A partly supplied line stays out. Sources grouped at one site count
as a single feed. Results are in id order.

## Consumers behind

`consumers_behind(id)` lists the consumers that lose every source without the element: in a ring, none. In graph
terms, the consumers the element dominates. For a line drawn through joints, that is without the whole line. `count_behind(id)` gives their number without listing them, each counted
by its weight: the end users who lose supply.

Both read an index built once per state of the network: a dominator tree over all sources
([how it works](@/docs/how-it-works.md#consumers-behind-an-element)). See [measured costs](@/docs/guarantees.md#cost). Listing
for every element would be quadratic in output alone, so colour a map with counts and list on demand.

## Feeders

A feeder is what hangs together behind its sources up to the open points: a feeder or *Abgang* in electricity, a
subnetwork in the ArcGIS Utility Network.

```rust
use utilnet::{Coord, Element, Network, Role};

fn street() -> Result<Network, utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(80.0, 0.0)]))?;
    net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)))?;
    Ok(net)
}

fn main() -> Result<(), utilnet::Error> {
    for feeder in street()?.feeders() {
        if feeder.is_complete() {
            // One source, no question: hand feeder.elements to power flow.
            assert_eq!(feeder.sources, ["S1"]);
            assert_eq!(feeder.elements, ["C1", "H1"]);
        } else {
            // Answer feeder.questions first.
        }
    }
    Ok(())
}
```

| Field | |
|---|---|
| `id` | the smallest id among its elements |
| `sources` | the sources feeding it, by id; none for an unfed part |
| `elements` | its elements nearest the source first, each after one it hangs on; then by id |
| `open_points` | the open points that bound it, by id |
| `questions` | the ids of the questions that touch it |

Sources and containers are not elements of a feeder: a station feeds several. A part no source feeds is listed too,
with no source, so nothing goes missing. A feeder is complete when a source feeds it and no open question touches it.
A power-flow solver also needs equipment and load data. Sources at several places raise a question;
[accept](@/docs/answers.md#a-meshed-part) it if the feeder runs meshed on purpose. Sources at one
[site](@/docs/connections.md#sites) are one feed.
