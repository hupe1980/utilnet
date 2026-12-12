+++
title = "Tracing and feeders"
description = "Network tracing in Rust: which sources feed an element, the shortest way to one through every joint passed, the end users that lose supply without it, and feeders for power flow."
weight = 40

[extra]
search_title = "Tracing, consumers behind an element and feeders for power flow"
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
    Ok(())
}
```

A line drawn through joints of a kind lines [pass through](@/docs/connections.md#lines-drawn-through-a-point) is traced
as its pieces between them: the path lists the line once per piece and each joint between, such as
`["H", "C", "M", "C", "PoP"]`, and each joint carries what lies behind it. The line keeps its id; nothing else changes.

## Consumers behind

`consumers_behind(id)` lists the consumers that lose every source without the element: in a ring, none. In graph
terms, the consumers the element dominates. For a line drawn through joints, that is without the whole line. `count_behind(id)` gives their number without listing them, each counted
by its weight: the end users who lose supply.

Both read an index built once per state of the network: a dominator tree over all sources
([how it works](@/docs/how-it-works.md#consumers-behind-an-element)). Counting for every element is near-linear; on a street of 480,000 elements, counting behind every one takes about a twentieth of a second. Listing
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
with no source, so nothing goes missing. A feeder is complete when a source feeds it and no open question touches it:
what a power-flow tool can take as it is. Sources at several places raise a question;
[accept](@/docs/answers.md#a-meshed-part) it if the feeder runs meshed on purpose. Sources at one
[site](@/docs/connections.md#sites) are one feed.
