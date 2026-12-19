# utilnet

[![crates.io](https://img.shields.io/crates/v/utilnet.svg)](https://crates.io/crates/utilnet)
[![PyPI](https://img.shields.io/pypi/v/utilnet)](https://pypi.org/project/utilnet/)
[![docs.rs](https://img.shields.io/docsrs/utilnet)](https://docs.rs/utilnet)
[![CI](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml/badge.svg)](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml)

[![guide](https://img.shields.io/badge/guide-hupe1980.github.io%2Futilnet-0f766e)](https://hupe1980.github.io/utilnet/)

**Build utility network topology from GIS data in Rust or Python.** Trace supply
paths, preview isolation and find customers affected by a cut. Each connection
carries evidence. Ambiguous line ends stay open for review.

Use projected metres for electricity, fibre, gas, water and district heating.

## Status

Tests compare traces and isolation previews with independent searches on invented
networks. Store tests run against PostgreSQL.

Field accuracy depends on your data and reach settings. A trace cannot certify
safe switching or physical feasibility.

## Rust

Requires Rust 1.85 or newer. Add `--features serde` for serialization.
[Element shapes](https://hupe1980.github.io/utilnet/docs/getting-started/#element-shapes-in-json) use `point` and `line` in JSON.

```sh
cargo add utilnet
```

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "NAYY 4x150", vec![Coord::new(1.2, 0.0), Coord::new(80.0, 0.0)]))?;
    net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)).with_weight(6))?;

    // Allow a 2 m gap at the station. Houses must touch the cable.
    net.set_reach(Reach::new().object("station", 2.0));

    assert!(net.check().is_empty());
    assert_eq!(net.sources_of("H1")?, ["S1"]);
    assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
    assert_eq!(net.path("S1", "H1")?.unwrap(), ["S1", "C1", "H1"]);
    assert!(net.loops().is_empty());
    assert_eq!(net.connection_count(), 2);
    assert_eq!(net.elements_behind("C1")?, ["C1", "H1"]);
    assert_eq!(net.count_behind("C1")?, 6); // six flats hang on C1
    assert!(net.feeders()[0].is_complete());
    Ok(())
}
```

Use [connection evidence](https://hupe1980.github.io/utilnet/docs/connections/) to see why a pair is joined.
Recorded links take priority over named references, then geometry.

## Python

Install with CPython 3.11 or newer.

```sh
python -m pip install utilnet
```

```python
from utilnet import Element, Network

net = Network()
net.add(Element.point("S", "source", "station", (0, 0)))
net.add(Element.line("L", "cable", [(1, 0), (12, 0)]))
net.add(Element.point("H", "consumer", "house", (12, 0), weight=4))
net.set_reach({"station": 2})
assert net.connection_count() == 2
assert net.connections(offset=1, limit=1)[0].target == "S"
path = net.path_to_source_with_basis("H")
assert path and [(h.evidence, h.metres) for h in path] == [("touch", None), ("near-object", 1)]
assert [hop.target for hop in net.neighbours("L")] == ["H", "S"]
assert net.elements_behind("L") == ["H", "L"]
assert net.count_behind("L") == 4
assert net.schematic(["L"])["H"] == (12, 0)
```

A hop’s `basis` tells you whether a link was recorded or inferred. Check `by`
for attribution or `evidence` for a named field or geometric match.

## One model for every sector

Use `kind` for your terminology. Rust roles below use lowercase names in Python and serialized data.

| Role | Electricity | Fibre | Gas, water, heat |
|---|---|---|---|
| `Source` | substation | point of presence | station, plant |
| `Device` | cabinet, switch, fuse | distributor, splice | valve, substation |
| `Consumer` | house connection | end user, house transfer point | service connection |
| `Line` | cable | fibre, cable | pipe |
| `Container` | trench | duct, splice closure | trench, casing |

## Reading a ring

Two lines touching at both distinct ends form one ring. `net.loops()` lists
the elements of each independent ring in traversal order. The pair appears once in `connections()`.
Open either line and `bypassed_open_points()` finds the alternate route.
When the drawing is offset, record the actual ends directly.

```rust
use utilnet::{Coord, Element, LineEnd::{Start, End}, Network};

let mut net = Network::new();
for (id, y) in [("A", 0.), ("B", 8.)] {
    net.add(Element::line(id, "pipe", vec![Coord::new(0., y), Coord::new(10., y)]))?;
}
net.link_ends_by("A", "B", &[(Start, Start), (End, End)], "survey")?;
assert_eq!(net.end_contacts("A", "B")?, [(Start, Start), (End, End)]);
assert_eq!(net.loops()[0].elements, ["A", "B"]);
# Ok::<(), utilnet::Error>(())
```

See [point-to-point routes and rings](https://hupe1980.github.io/utilnet/docs/tracing-and-feeders/#point-to-point-routes-and-rings).

## Review and isolation

Use `net.check_window(20, 20)` in Rust or `net.check(20, offset=20)` in Python
for the second page of questions. Restart after edits or answers. An incomplete
impact means the reviewer may need more evidence.

Run `cargo run --example village` to preview a pipe supplied from two sides.
`net.isolation("P", &["A", "B"])` checks the devices together. It reports a
verified boundary and newly unfed consumers, a surviving route with evidence,
or an already unfed pipe. The example also traces a home to its fibre port.

## Common tasks

| Task | API |
|---|---|
| Trace between any two elements | `path`, `path_with_basis` |
| Record and inspect line ends | `link_ends`, `link_ends_by`, `end_contacts` |
| Inspect rings and alternative routes | `loops`, `bypassed_open_points` |
| Resolve a plan reference before geometry | `name_end`, `named_targets`, `clear_names` |
| Model fibres, ports and splices | `recorded_only`, `place`, `link`, `contents`, `within` |
| Measure gaps before setting a reach per kind | `survey`, `set_reach` |
| Inspect a connection or a supply path | `basis`, `path_to_source_with_basis` |
| Review ambiguous connections | `check`, `link`, `separate`, `accept`, `review` |
| Compare inferred pairs with independent labels | `score` |
| Preview a joint cut without changing switch states | `isolation` |
| Identify outages and feeder boundaries | `elements_behind`, `consumers_behind`, `feeders` |
| [Start a record](https://hupe1980.github.io/utilnet/docs/records/#start-a-record-from-a-network) and query its history | `record_edits`, `Store::apply`, `at` |
| [Correct a named end](https://hupe1980.github.io/utilnet/docs/records/#named-ends) | `Edit::clear_names`, `Edit::name_end` |
| Lay out symbols without changing geometry | `schematic` |

The Rust core has no required dependencies and builds for WebAssembly. Your application
handles file formats, coordinate conversion, persistent storage and power flow.

## Documentation

[Rust guide](https://hupe1980.github.io/utilnet/docs/getting-started/) ·
[Python guide](https://hupe1980.github.io/utilnet/docs/python/) ·
[Records and store tests](https://hupe1980.github.io/utilnet/docs/records/) ·
[API reference](https://docs.rs/utilnet) ·
[Changelog](https://github.com/hupe1980/utilnet/blob/main/CHANGELOG.md) ·
[Security](https://github.com/hupe1980/utilnet/blob/main/SECURITY.md)

## License

[Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
