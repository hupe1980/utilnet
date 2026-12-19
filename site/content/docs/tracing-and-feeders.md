+++
title = "Tracing and feeders"
description = "Trace supply paths, find bypassed switches and preview which valves or switches isolate a line and which customers lose supply."
weight = 40

[extra]
search_title = "Utility network tracing, isolation and feeder analysis"
+++

## Open points

A trace can reach an open switch, fuse or valve (`with_open(true)`) from either side.
It stops there. A separate route can still connect the two sides. Use `bypassed_open_points()`
to find those openings. An open source still feeds its neighbours.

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
Inferred joins distinguish named fields, touch, a point on a line and nearby objects or lines with
their distance in metres. A source has zero hops. An unfed element has no path.

## Point-to-point routes and rings

`path(a, b)` finds a route with the fewest steps even in an unfed part.
`path_with_basis(a, b)` includes the evidence for each step. Proximity metres
measure a drawing gap. They do not measure walking distance. Ties follow id
order. A line can appear again on another piece beyond a through point.
An open element can start or end the route. An unreachable target gives
`None` and an unknown id gives an error.

```rust
use utilnet::{Coord, Element, Network, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    for id in ["A", "B", "C", "D"] {
        net.add(Element::point(id, Role::Device, "switch", Coord::new(0., 0.)).recorded_only())?;
    }
    for (a, b) in [("A", "B"), ("B", "C"), ("C", "D"), ("D", "A")] {
        net.link(a, b)?;
    }
    assert_eq!(net.loops()[0].elements, ["A", "B", "C", "D"]);
    net.set_open("B", true)?;
    assert!(net.loops().is_empty());
    assert_eq!(net.bypassed_open_points(), ["B"]);
    assert_eq!(net.path("A", "C")?.unwrap(), ["A", "D", "C"]);
    Ok(())
}
```

`loops()` returns a deterministic cycle basis. Each witness starts at its
smallest id and closes back to it. A mesh can contain more simple cycles
than witnesses. Mutually touching line ends at one joint count as one junction.
Two lines touching at both distinct ends form a ring. The export still
lists one pair. If a line passes through a tap, each joint attaches to
the correct piece even when the lines run in opposite drawing directions.

```rust
use utilnet::{Coord, Element, Network};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    let (a, b) = (Coord::new(0., 0.), Coord::new(10., 0.));
    net.add(Element::line("A", "pipe", vec![a, Coord::new(5., 1.), b]))?;
    net.add(Element::line("B", "pipe", vec![b, Coord::new(5., -1.), a]))?;
    assert_eq!(net.connection_count(), 1);
    assert_eq!(net.loops()[0].elements, ["A", "B"]);
    net.set_open("A", true)?;
    assert!(net.loops().is_empty());
    assert_eq!(net.bypassed_open_points(), ["A"]);
    Ok(())
}
```

Repeated observations of one joint count once. For offset drawings,
[record the end matches](@/docs/connections.md#matching-line-ends) with
`link_ends`. A plain `link` alone gives no end information.

`bypassed_open_points()` lists open elements with at least two sides still
connected. A multiway device may have other sides that remain isolated.
Compare `mixed-feeders` with the ring route to locate unexpected joins.
A `source-loop` identifies a witness through distinct feeds. The broader
`several-sources` question can also occur on a tree.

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

## Preview isolation

Use `isolation` to test several valves or switches together. It reports which devices isolate the line and which consumers lose their last supply path, without changing device states.

```rust
use utilnet::{Coord, Element, Isolation, Network, Role};

let mut net = Network::new();
let p = Coord::new(0., 0.);
net.add(Element::line("P", "pipe", vec![p, Coord::new(10., 0.)]).recorded_only())?;
for (s, valve) in [("S1", "A"), ("S2", "B")] {
    net.add(Element::point(s, Role::Source, "tank", p).recorded_only())?;
    net.add(Element::point(valve, Role::Device, "valve", p).recorded_only())?;
    net.link(s, valve)?;
    net.link(valve, "P")?;
}
net.add(Element::point("H", Role::Consumer, "house", p).recorded_only())?;
net.link("H", "P")?;
assert_eq!(net.isolation("P", &["B", "A"])?, Isolation::Isolated {
    boundary: vec!["A", "B"], consumers: vec!["H"], weight: 1
});
assert!(matches!(net.isolation("P", &["A"])?, Isolation::Unblocked { .. }));
assert_eq!(net.sources_of("H")?, ["S1", "S2"]);
# Ok::<(), utilnet::Error>(())
```

Supply still reaches the house through either side alone. Adding the two individual outage lists would miss this case.

Pass a closed line and the closed devices you consider eligible. The search starts on every piece and stops at the first controls, sources and existing openings. A through tap cannot interrupt a continuous line. Represent an interrupting valve between separate line ends.

| Outcome | Meaning |
|---|---|
| `AlreadyUnfed` | No supply reached the line before the preview |
| `Unblocked` | A route still reaches a source. The returned path explains each hop |
| `Isolated` | A second search from all sources verified the joint cut. Inspect the boundary, newly unfed consumers and their total weight |

A dead end can add a redundant device to the boundary. The result cannot establish safe switching or the smallest possible cut.
Run `cargo run --example village` for the bypass and a home-to-port fibre route through a shared closure.
