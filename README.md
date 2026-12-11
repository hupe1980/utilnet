# utilnet

[![crates.io](https://img.shields.io/crates/v/utilnet.svg)](https://crates.io/crates/utilnet)
[![docs.rs](https://img.shields.io/docsrs/utilnet)](https://docs.rs/utilnet)
[![CI](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml/badge.svg)](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml)

A network model for utilities in Rust: what is joined to what, how you know it, and what hangs on what.

Electricity, fibre, gas, water and heat networks share one shape: sources feed lines and devices, lines end at devices
and consumers, and lines lie in ducts and trenches. GIS exports seldom say all of it. Often a cable is only drawn
ending near a cabinet. utilnet joins what the drawing shows, records how each connection is known, asks about what it
cannot settle, and traces the result.

```sh
cargo add utilnet
```

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

let mut net = Network::new();
net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
net.add(Element::line("C1", "NAYY 4x150", vec![Coord::new(1.2, 0.0), Coord::new(80.0, 0.0)]))?;
net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)))?;

// A cable stops at the wall of a station, so a station is reached within 2 m; a house only by touch.
let questions = net.connect(&Reach::new().object("station", 2.0));
assert!(questions.is_empty());

assert_eq!(net.sources_of("H1")?, ["S1"]);
assert_eq!(net.consumers_behind("C1")?, ["H1"]);
assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
# Ok::<(), utilnet::Error>(())
```

## What it does

| | |
|---|---|
| **Connections** | each with its basis: recorded in the data, or inferred by touch, near an object or near another line, with the distance |
| **Inference** | per line end, strongest evidence first; several candidates or none become a question, never a guess |
| **Reach** | set per kind of object, because a cable stops at a station's wall and at a house's point; no single tolerance |
| **Open points** | switches, fuses and valves that are open separate the network; tracing reaches them and stops |
| **Place** | cable in duct, duct in duct, duct in trench; kept apart from connections, so lying side by side never joins |
| **Tracing** | which sources feed an element, the shortest way to one, and which consumers lose supply without it |
| **Checks** | parts without a source, parts with several sources and no open point, recorded lengths shorter than the distance between the ends |
| **Questions** | stable ids such as `loose-end:C17:start`, so that an answer can refer to one, by a person or a program |

## What you can rely on

- **No guesses.** A crossing is not a joint. An end near two cabinets is a question, not the nearer one.
- **Recorded wins.** What the data state is never replaced by an inference.
- **Large networks.** About 440,000 elements connect in under half a second on a laptop
  ([example](https://github.com/hupe1980/utilnet/blob/main/examples/street.rs)).
- **No I/O, no dependencies.** It runs on a server, on the command line and in the browser through WebAssembly.
  `serde` is optional.

## What it leaves to you

Reading files and converting coordinates into metres, the rules of a sector (cable types, fibre counts, pressure),
power flow, and storing the network.

## Status

Early: the API can change before 1.0. Coordinates are planar metres. Connections inside a cabinet, history and
proposed changes are not part of it yet. The tests use invented networks.

## License

[Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
