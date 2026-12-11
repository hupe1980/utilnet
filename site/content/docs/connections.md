+++
title = "Connections and evidence"
description = "How utilnet joins line ends: recorded, touch, near an object, near a line. The basis of every connection, and why there is no single tolerance."
weight = 20

[extra]
search_title = "Connections and evidence: line ends, reach per kind, no single tolerance"
+++

GIS exports seldom say what is joined to what. A cable is drawn ending at a cabinet, near a station's wall, or on top
of another cable's end. utilnet joins what the drawing shows and records, for every connection, how it is known.

## The basis of a connection

```rust
use utilnet::{Basis, Evidence};

fn describe(basis: &Basis) -> String {
    match basis {
        Basis::Recorded => "your data state it".into(),
        Basis::Inferred(Evidence::Touch) => "within 1 mm".into(),
        Basis::Inferred(Evidence::NearObject { metres }) => format!("{metres} m from exactly one object"),
        Basis::Inferred(Evidence::NearLine { metres }) => format!("{metres} m from exactly one other line"),
        _ => "evidence added in a later version".into(),
    }
}
```

`net.connections()` lists them all, sorted by id; `net.neighbours(id)` gives one element's, each with its basis.

## How a line end is joined

Each end of each line takes the strongest evidence it finds, in this order:

1. **Recorded.** A connection from `link` at this end: the end is left alone. A line recorded as teed into the middle of
   another covers neither of that line's ends.
2. **Touch.** Exactly one point within 1 mm (`TOUCH`). If no point, the ends of other lines within 1 mm, as a joint.
3. **Near an object.** Exactly one object of a kind with a reach, within that reach.
4. **Near a line.** Exactly one other line within `Reach::lines`, if you set it.
5. **Otherwise a question:** several candidates, or none.

A pair you [separate](@/docs/answers.md#separate) is no candidate at any step.

Two lines that cross are not joined. Two cables in one trench lie side by side and are not joined either:
[placement](#place-is-not-connection) is separate.

When two ends give the same pair different evidence, the strongest wins: recorded, touch, near an object, near a line,
then the shorter distance. The order the data arrive in does not matter.

## Reach, per kind

```rust
use utilnet::Reach;

let reach = Reach::new()
    .object("station", 2.0)   // a cable stops at the wall
    .object("cabinet", 0.5)
    .lines(0.2);              // off unless set
```

There is no default and no single tolerance. One large enough for a station's wall joins the wrong house; one small
enough for a house misses the station. A kind without a reach is joined by touch only. Keep reaches to metres: the
larger the reach, the more candidates each end has to measure.

## When there is no single answer

| Drawing | Result |
|---|---|
| An end within reach of two cabinets | `several-candidates:C1:end`, listing both, nearest first |
| An end on two stacked points (an export's duplicate) | `several-candidates`, nothing joined |
| More than eight line ends meeting at one spot, no device | `several-candidates`: no joint is built with ten cables and nothing drawn |
| An end that reaches nothing | `loose-end:C1:start` |

A question lists at most eight candidates (`CANDIDATES`). See [Questions](@/docs/questions.md).

## Recorded connections

```rust
use utilnet::{Coord, Element, Network, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("K1", Role::Device, "cabinet", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(5.0, 0.0), Coord::new(50.0, 0.0)]))?;
    net.link("C1", "K1")?;
    Ok(())
}
```

A recorded connection is never replaced. `connect` can be called again with another reach: inferred connections are
redone, recorded ones stay.

## Place is not connection

```rust
use utilnet::{Coord, Element, Network};

fn main() -> Result<(), utilnet::Error> {
    let route = vec![Coord::new(0.0, 0.0), Coord::new(50.0, 0.0)];
    let mut net = Network::new();
    net.add(Element::container("T1", "trench", route.clone()))?;
    net.add(Element::container("D1", "duct", route.clone()))?;
    net.add(Element::line("C1", "cable", route))?;

    net.place("D1", "T1")?; // a duct in a trench
    net.place("C1", "D1")?; // a cable in the duct
    assert_eq!(net.within("C1")?, ["D1", "T1"]);
    assert_eq!(net.contents("D1")?, ["C1"]);
    Ok(())
}
```

Where a line lies says nothing about what it is joined to. A fibre and a power cable in one trench share the trench,
not a connection.
