+++
title = "Getting started"
description = "Build a utility network in Rust from GIS points and lines, inspect uncertain connections and trace a customer to its source."
weight = 10

[extra]
search_title = "Getting started: a utility network from GIS data in Rust"
+++

## Install

Use Rust 1.85 or newer. For Python, see the [Python guide](@/docs/python.md).

```sh
cargo add utilnet
```

Add `--features serde` to serialise elements, connections, questions and feeders.

## A network in five steps

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();

    // 1. Elements, with the ids of your data. Coordinates are metres in a projected system.
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(1.2, 0.0), Coord::new(80.0, 0.0)]))?;
    net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)))?;

    // 2. How to infer connections. A station is reached within 2 m, a house only by touch.
    //    On a real export, measure first: `net.survey(5.0)` says how far line ends stop, per kind.
    net.set_reach(Reach::new().object("station", 2.0));

    // 3. Connections your data record, if any: `net.link("C1", "S1")?`. They always win.

    // 4. What is left open, the questions that matter most first. Every answer follows every change at once.
    for question in net.check() {
        println!("{question}");
    }

    // 5. Trace.
    assert_eq!(net.sources_of("H1")?, ["S1"]);
    assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
    assert_eq!(net.consumers_behind("C1")?, ["H1"]);
    assert!(net.feeders()[0].is_complete());
    Ok(())
}
```

## Elements

| Constructor | For |
|---|---|
| `Element::point(id, role, kind, at)` | a source, device or consumer: station, cabinet, switch, house, splice closure, valve |
| `Element::line(id, kind, points)` | a cable, fibre, pipe; joined at its ends |
| `Element::container(id, kind, points)` | a duct or trench; holds lines, is never joined |

`kind` is your own word. utilnet attaches no meaning to it, except that a [`Reach`](@/docs/connections.md) is set
per kind. Four builders add what your data state:

- `.with_open(true)`: an open switch, fuse or valve. It separates the network.
- `.with_length(metres)`: the recorded length, checked against the distance between the ends.
- `.with_feeder(label)`: the feeder the data state, checked against the one utilnet finds.
- `.with_weight(n)`: how many end users a consumer stands for, such as six flats behind one house connection.

## Element shapes in JSON

With the Rust `serde` feature, each element’s `shape` has one lowercase key.
A point holds one coordinate. A line holds coordinates in drawing order.

```json
{"point":{"x":0.0,"y":2.0}}
```

```json
{"line":[{"x":0.0,"y":2.0},{"x":3.0,"y":1.0}]}
```

## Errors

`add`, `link` and `place` refuse what cannot be right, naming the id: an id given twice, an unknown id, a shape that
does not fit (a line of one point, a coordinate beyond 100,000 km or not a number), joining a container, placing in
something that is not a container, a placement cycle. `accept` refuses a question id the current check does not ask.
Ids are printed with control characters escaped.

## Next

- [How it works](@/docs/how-it-works.md): the model, and why there is no single tolerance.
- [Connections and evidence](@/docs/connections.md): how line ends, sites and joints are joined, and
  [setting reach from a survey](@/docs/connections.md#setting-reach-from-a-survey).
- [Questions](@/docs/questions.md): what each one means and which to answer first.
- [Answers](@/docs/answers.md): how to answer each kind, and replay the answers after the next import.
- [Tracing and feeders](@/docs/tracing-and-feeders.md): what hangs on what.
- A street with a loose end and a mislabelled cable, answered:
  [`examples/check.rs`](https://github.com/hupe1980/utilnet/blob/main/examples/check.rs).
