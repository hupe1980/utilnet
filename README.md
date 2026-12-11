# utilnet

[![crates.io](https://img.shields.io/crates/v/utilnet.svg)](https://crates.io/crates/utilnet)
[![docs.rs](https://img.shields.io/docsrs/utilnet)](https://docs.rs/utilnet)
[![CI](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml/badge.svg)](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml)

[![guide](https://img.shields.io/badge/guide-hupe1980.github.io%2Futilnet-0f766e)](https://hupe1980.github.io/utilnet/)

A network model for utilities in Rust: what is joined to what, how you know it, and what hangs on what.

GIS exports of electricity, fibre, gas, water and heat networks hold geometry, but seldom say which cable ends in
which cabinet: a cable is drawn stopping a metre short of a station, or on top of two stacked points. utilnet joins
what the drawing shows, records how each connection is known, turns what it cannot settle into questions with stable
ids, and traces the result: sources, paths, the consumers behind an element, and feeders for power flow.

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
net.connect(&Reach::new().object("station", 2.0));

// Every question in one list, the ones that leave the most consumers in doubt first.
assert!(net.check().is_empty());

assert_eq!(net.sources_of("H1")?, ["S1"]);
assert_eq!(net.consumers_behind("C1")?, ["H1"]);
assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));

// What hangs together behind the station, ready for a power-flow tool.
let feeders = net.feeders();
assert_eq!(feeders[0].elements, ["C1", "H1"]);
assert!(feeders[0].is_complete());
# Ok::<(), utilnet::Error>(())
```

A fuller street, with a loose end and a mislabelled cable, is in
[`examples/check.rs`](https://github.com/hupe1980/utilnet/blob/main/examples/check.rs). A reviewer answers the
questions, and the feeders are ready:

```text
Questions, the most consumers in doubt first:
   1 consumer(s)  loose-end:L4:start: this end of L4 joins nothing
   1 consumer(s)  mixed-feeders:C3: one feeder, stated as E (4), W (1); 1 element(s) disagree, among them L2
   1 consumer(s)  no-source:H4: no source feeds 2 element(s), among them H4

Answered: linked L4 to C2, accepted ["mixed-feeders:C3"]; 0 question(s) left.

Feeders:
  C1 from ["S-WEST"]: 7 elements, bounded by ["SW1"], complete []
  C3 from ["S-EAST"]: 7 elements, bounded by ["SW1"], complete []
```

## The model

One model for every sector. The sector's own word goes in `kind`; the role decides how tracing treats it.

| Role | Electricity | Fibre | Gas, water, heat |
|---|---|---|---|
| `Source` | substation | point of presence | station, plant |
| `Device` | cabinet, switch, fuse | distributor, splice closure | valve, substation |
| `Consumer` | house connection | end user | service connection |
| `Line` | cable | fibre cable | pipe |
| `Container` | trench | duct, microduct, trench | trench, casing |

## What it does

| | |
|---|---|
| **Connections** | recorded in the data, or inferred at line ends by touch, near an object or near another line, each with its evidence and distance |
| **Reach** | set per kind of object, because a cable stops at a station's wall and at a house's point; no single tolerance |
| **Questions** | loose ends, several candidates, parts without a source or with several, lengths shorter than the ends, feeders whose elements state different feeders; stable ids, most consumers in doubt first |
| **Answers** | link, keep two elements apart, open a switch, or accept a question as it is; saved by id and replayed after the next import |
| **Open points** | open switches, fuses and valves separate the network; tracing reaches them and stops |
| **Place** | cable in duct in trench, kept apart from connection: lying side by side never joins |
| **Tracing** | the sources of an element, the shortest way to one, the consumers that lose supply without it (listed or counted) |
| **Feeders** | what hangs together behind its sources up to the open points, in order from the source, complete or with the questions that block it |

| Question | Answer |
|---|---|
| `loose-end` | `link` the end, or `accept`: the cable ends there |
| `several-candidates` | `link` the right one, or `separate` the wrong ones and `connect` again |
| `no-source` | `link` the part, or `accept`: not in service yet |
| `several-sources` | `set_open` the normally open point, or `accept`: meshed on purpose |
| `shorter-than-ends` | fix the length, or `accept` |
| `mixed-feeders` | `separate` a wrong join, or fix the label and `accept` |

## What you can rely on

- **No guesses.** A crossing is not a joint. An end near two cabinets, or touching two points, is a question.
- **Recorded wins.** What the data state is never replaced by an inference; between inferences the strongest wins.
- **Any order, same answer.** Connections, question ids, feeders and every list come out the same however the data
  arrive.
- **Hostile data.** A line across the whole plane, thousands of stacked points, NaN reach: bounded time and memory, no
  panic. Ids are escaped when printed.
- **Large networks.** About 480,000 elements connect in under a second on a laptop, and the consumers behind every
  element are counted in a twentieth of one ([example](https://github.com/hupe1980/utilnet/blob/main/examples/street.rs)).
- **No I/O, no dependencies.** It runs on a server, on the command line and in the browser through WebAssembly.
  `serde` is optional.

## What it leaves to you

Reading files and converting coordinates into metres, the rules of a sector (cable types, fibre counts, pressure),
which terminal joins which inside a cabinet, power flow, and storing the network and its answers.

## Documentation

- [Guide](https://hupe1980.github.io/utilnet/): [getting started](https://hupe1980.github.io/utilnet/docs/getting-started/),
  [how it works](https://hupe1980.github.io/utilnet/docs/how-it-works/),
  [questions](https://hupe1980.github.io/utilnet/docs/questions/),
  [answers](https://hupe1980.github.io/utilnet/docs/answers/),
  [tracing and feeders](https://hupe1980.github.io/utilnet/docs/tracing-and-feeders/),
  [glossary](https://hupe1980.github.io/utilnet/docs/glossary/)
- [API reference](https://docs.rs/utilnet) · [Changelog](CHANGELOG.md) · [Security policy](SECURITY.md)

Feature `serde` adds `Serialize` and `Deserialize` to every public data type. Minimum Rust version: 1.85.

## Status

Before 1.0 the API can change; every change is in the [changelog](CHANGELOG.md). The tests use invented networks only.

## License

[Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
