# utilnet

[![crates.io](https://img.shields.io/crates/v/utilnet.svg)](https://crates.io/crates/utilnet)
[![docs.rs](https://img.shields.io/docsrs/utilnet)](https://docs.rs/utilnet)
[![CI](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml/badge.svg)](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml)

[![guide](https://img.shields.io/badge/guide-hupe1980.github.io%2Futilnet-0f766e)](https://hupe1980.github.io/utilnet/)

**Utility network topology from GIS data, in Rust.** utilnet turns the geometry of an electricity, fibre, gas, water or
heat network into a connected network: which cable ends in which cabinet, how each connection is known, which
source feeds a house, and what hangs on a cable.

GIS exports seldom state connections. A cable stops a metre short of a station, runs through a joint instead of
ending there, or ends on two stacked points. utilnet joins what the drawing shows, records the evidence for every
join, and turns what it cannot settle into questions with stable ids, ordered by how many end users they leave in
doubt.

```sh
cargo add utilnet
```

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

let mut net = Network::new();
net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
net.add(Element::line("C1", "NAYY 4x150", vec![Coord::new(1.2, 0.0), Coord::new(80.0, 0.0)]))?;
net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)).with_weight(6))?;

// A cable stops at a station's wall, so a station is reached within 2 m; a house only by touch.
net.set_reach(Reach::new().object("station", 2.0));

assert!(net.check().is_empty()); // nothing left open
assert_eq!(net.sources_of("H1")?, ["S1"]);
assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
assert_eq!(net.count_behind("C1")?, 6); // six flats hang on C1
assert!(net.feeders()[0].is_complete()); // ready for power flow
# Ok::<(), utilnet::Error>(())
```

A street with a loose end and a mislabelled cable, answered by a reviewer
([`examples/check.rs`](https://github.com/hupe1980/utilnet/blob/main/examples/check.rs)):

```text
Questions, the most end users in doubt first:
   1 end user(s)  loose-end:L4:start: this end of L4 joins nothing
   1 end user(s)  mixed-feeders:C3: one feeder, stated as E (4), W (1); 1 element(s) disagree, among them L2
   1 end user(s)  no-source:H4: no source feeds 2 element(s), among them H4

Answered: linked L4 to C2, accepted ["mixed-feeders:C3"]; 0 question(s) left.
```

## One model for every sector

The sector's own word goes in `kind`; the role decides how tracing treats it.

| Role | Electricity | Fibre | Gas, water, heat |
|---|---|---|---|
| `Source` | substation | point of presence | station, plant |
| `Device` | cabinet, switch, fuse | distributor, splice closure | valve, substation |
| `Consumer` | house connection | end user, house transfer point | service connection |
| `Line` | cable | fibre cable | pipe |
| `Container` | trench | duct, microduct, trench | trench, casing |

## Features

| | |
|---|---|
| **Inferred connections** | at line ends by touch, near an object or near another line; at sites of points drawn within a set distance; at joints lines are drawn through. Each with its evidence and distance |
| **Recorded connections** | what the data or a reviewer state, with who recorded it; never overridden by inference |
| **Reach per kind** | a cable stops at a station's wall but at a house's point: no single snapping tolerance |
| **Survey** | how far every line end stops from the nearest point of each kind and the nearest other line: set reach from the export, not from a guess |
| **Always current** | every change shows in the next answer; nothing to re-run |
| **Questions** | loose ends, several candidates, parts with no source or several, lengths shorter than the ends, mixed feeder labels; stable ids, most end users in doubt first |
| **Answers** | link, separate, open a switch, accept; saved by id and replayed after the next import |
| **Tracing** | sources, shortest way to a source naming every joint passed, end users that lose supply without an element |
| **Feeders** | what hangs together between sources and open points, ready for a power-flow tool |
| **Place** | cable in duct in trench, kept apart from connection |

| Question | Answer |
|---|---|
| `loose-end` | `link` the end, or `accept`: the cable ends there |
| `several-candidates` | `link` the right one, or `separate` the wrong ones |
| `no-source` | `link` the part, or `accept`: not in service yet |
| `several-sources` | `set_open` the normally open point, or `accept`: meshed on purpose |
| `shorter-than-ends` | fix the length, or `accept` |
| `mixed-feeders` | `separate` a wrong join, or fix the label and `accept` |

## Guarantees

- **No guesses.** A crossing is not a joint; an end near two cabinets is a question.
- **Same answer in any order.** Every list and id is ordered by element id.
- **Hostile data.** Lines across the whole plane, thousands of stacked points, huge weights: bounded time and memory,
  no panic; ids are escaped when printed.
- **Fast.** 484,001 elements are connected and checked in under a second on a laptop
  ([example](https://github.com/hupe1980/utilnet/blob/main/examples/street.rs)).
- **No I/O, no dependencies.** Runs on servers and in the browser (WebAssembly); `serde` is optional.

utilnet leaves to you: reading files, projecting coordinates into metres, sector rules, terminals inside a cabinet,
power flow, and storage.

## Documentation

[Guide](https://hupe1980.github.io/utilnet/) ·
[Getting started](https://hupe1980.github.io/utilnet/docs/getting-started/) ·
[Connections](https://hupe1980.github.io/utilnet/docs/connections/) ·
[Questions](https://hupe1980.github.io/utilnet/docs/questions/) ·
[Answers](https://hupe1980.github.io/utilnet/docs/answers/) ·
[Tracing and feeders](https://hupe1980.github.io/utilnet/docs/tracing-and-feeders/) ·
[API](https://docs.rs/utilnet) · [Changelog](CHANGELOG.md) · [Security](SECURITY.md)

Minimum Rust version 1.85. Before 1.0 the API may change; every change is in the changelog.

## License

[Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
