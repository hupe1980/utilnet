# utilnet

[![crates.io](https://img.shields.io/crates/v/utilnet.svg)](https://crates.io/crates/utilnet)
[![PyPI](https://img.shields.io/pypi/v/utilnet)](https://pypi.org/project/utilnet/)
[![docs.rs](https://img.shields.io/docsrs/utilnet)](https://docs.rs/utilnet)
[![CI](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml/badge.svg)](https://github.com/hupe1980/utilnet/actions/workflows/ci.yml)

[![guide](https://img.shields.io/badge/guide-hupe1980.github.io%2Futilnet-0f766e)](https://hupe1980.github.io/utilnet/)

**Utility network topology in Rust and Python.** Build a network from GIS geometry,
trace a customer back to its source and find every element that loses supply after a cut.
Each connection carries evidence. Ambiguous line ends become questions for review.

Use projected coordinates in metres. The same model works for electricity, fibre,
gas, water and district heating.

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

    // A cable stops at a station's wall, so a station is reached within 2 m; a house only by touch.
    net.set_reach(Reach::new().object("station", 2.0));

    assert!(net.check().is_empty()); // nothing left open
    assert_eq!(net.sources_of("H1")?, ["S1"]);
    assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
    assert_eq!(net.connection_count(), 2);
    assert_eq!(net.connection_window(0, 1).next().unwrap().b, "H1");
    assert_eq!(net.elements_behind("C1")?, ["C1", "H1"]);
    assert_eq!(net.path_to_source_with_basis("H1")?.unwrap().len(), 2);
    assert_eq!(net.count_behind("C1")?, 6); // six flats hang on C1
    assert!(net.feeders()[0].is_complete());
    Ok(())
}
```

Use `net.iter_connections()` to borrow every pair in ID order. With `serde`,
[export connections and path hops as JSON](https://hupe1980.github.io/utilnet/docs/connections/#connection-json).
Use `link_by` to include attribution. A plain `link` omits `by`.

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
for attribution or `evidence` for the geometric reason.

## One model for every sector

Use `kind` for your terminology. Rust roles below use lowercase names in Python and serialized data.

| Role | Electricity | Fibre | Gas, water, heat |
|---|---|---|---|
| `Source` | substation | point of presence | station, plant |
| `Device` | cabinet, switch, fuse | distributor, splice closure | valve, substation |
| `Consumer` | house connection | end user, house transfer point | service connection |
| `Line` | cable | fibre cable | pipe |
| `Container` | trench | duct, microduct, trench | trench, casing |

## Common tasks

| Task | API |
|---|---|
| Measure gaps before setting a reach per kind | `survey`, `set_reach` |
| Inspect a connection or a supply path | `basis`, `path_to_source_with_basis` |
| Review ambiguous connections | `check`, `link`, `separate`, `accept`, `review` |
| Compare inferred pairs with independent labels | `score` |
| Identify outages and feeder boundaries | `elements_behind`, `consumers_behind`, `feeders` |
| Rebuild a snapshot by field day and record version | `MemoryStore`, `at` |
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
