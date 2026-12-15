+++
title = "Connections and evidence"
description = "Match line ends by record, field name or geometry. Set GIS snapping distances, inspect evidence and export connections as JSON."
weight = 20

[extra]
search_title = "GIS snapping distances and connection evidence"
+++

A recorded link takes priority over a named reference. For other connections, utilnet checks the drawing
and reports the evidence. Inference updates automatically when the network changes.

## The basis of a connection

```rust
use utilnet::{Basis, Evidence};

fn describe(basis: &Basis) -> String {
    match basis {
        Basis::Recorded { by: None } => "your data state it".into(),
        Basis::Recorded { by: Some(who) } => format!("recorded by {who}"),
        Basis::Inferred(Evidence::Named { field }) => format!("identified by {field}"),
        Basis::Inferred(Evidence::Touch) => "within 1 mm".into(),
        Basis::Inferred(Evidence::OnLine) => "a point the line is drawn through".into(),
        Basis::Inferred(Evidence::NearObject { metres }) => format!("{metres} m from exactly one object"),
        Basis::Inferred(Evidence::NearLine { metres }) => format!("{metres} m from exactly one other line"),
        _ => "another basis".into(),
    }
}
```

`net.connections()` lists all pairs in ID order. Use `net.neighbours(id)` for one element and its connection evidence.

## Browse connections

Read the total with `connection_count()`. Use `iter_connections()` for a full
export or `connection_window(offset, limit)` to jump to a page. Both borrow ids
and evidence. A page beyond the end is empty.

```rust
use utilnet::Network;

fn show_page(net: &Network, offset: usize) {
    for pair in net.connection_window(offset, 20) {
        println!("{} — {} ({:?})", pair.a, pair.b, pair.basis);
    }
}
```

## Connection JSON

Enable the Rust `serde` feature. A `Connection` or borrowed `ConnectionRef` uses ordered endpoints `a` and `b`.
A borrowed `Hop` from `path_to_source_with_basis` serializes in travel order with
`from` and `to`. Both put the basis fields beside the endpoints.

```json
[
  {"a":"A","b":"B","basis":"recorded"},
  {"a":"B","b":"C","basis":"recorded","by":"survey"},
  {"a":"B","b":"K","basis":"inferred","evidence":"named","field":"destination"},
  {"a":"C","b":"D","basis":"inferred","evidence":"near-object","metres":1.5}
]
```

A plain `link` omits `by`. A `link_by` includes the supplied name, even an empty
string. A standalone `Basis` has the same fields without endpoints.

Inferred links carry `evidence`. Only `near-object` and `near-line` include
`metres`. A `named` match carries `field`. The values `touch` and `on-line` carry no distance.

## How a line end is joined

Each end of each line takes the strongest evidence it finds, in this order:

1. **Recorded.** A connection from `link` at this end: the end is left alone. A line recorded as teed into the middle of
   another covers neither of that line's ends.
2. **Named.** One point identified by a [field reference](#named-references). Competing references raise a question.
3. **Touch.** Exactly one point within 1 mm (`TOUCH`), or points of one [site](#sites): then every point of it. If no
   point, the ends of other lines within 1 mm, as a joint.
4. **Near an object.** Exactly one object of a kind with a reach, within that reach, or objects of one site: then
   every point of it.
5. **Near a line.** Exactly one other line within `Reach::lines`, if you set it.
6. **Otherwise a question:** several candidates, or none.

Then every point of a kind lines [pass through](#lines-drawn-through-a-point) joins each line it lies on. A pair you
[separate](@/docs/answers.md#separate) is no candidate anywhere.

Two lines that cross are not joined. Two cables in one trench lie side by side and are not joined either:
[placement](#place-is-not-connection) is separate.

When two ends give the same pair different evidence, the strongest wins: recorded, named, touch, on the line, near an object,
near a line, then the shorter distance. The order the data arrive in does not matter.

## Named references

Resolve the name in your import code. Supply each matching point id for the same end.
A unique match takes priority over drawing distance. Multiple matches give a
`several-candidates` question with reason `conflicting-names`. Exclude a wrong
pair with `separate` or confirm a match with `link`. When no eligible reference
remains, the drawing rules apply. If several fields name the same target, the
lexically first field supplies the evidence.

Use `named_targets(line, end)` to inspect every target and its field in id order,
including hidden matches. [Save references in a record](@/docs/records.md#named-ends)
to reproduce them at an earlier revision.

To replace a field, call `clear_names(line, end)` and then `name_end` for
each new match. The return value counts distinct targets removed. A second
clear returns zero. The opposite end, recorded links and separations remain
intact. With no references left, eligible drawing matches apply again.

```rust
use utilnet::{Basis, Coord, Element, Evidence, LineEnd, Network, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::line("L", "cable", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
    net.add(Element::point("K", Role::Device, "cabinet", Coord::new(14., 0.)))?;
    net.name_end("L", LineEnd::End, "K", "destination")?;
    assert_eq!(net.basis("L", "K")?, Some(&Basis::Inferred(Evidence::Named {
        field: "destination".into()
    })));
    assert_eq!(net.clear_names("L", LineEnd::End)?, 1);
    assert!(net.path("L", "K")?.is_none());
    Ok(())
}
```

## Reach, per kind

```rust
use utilnet::Reach;

let reach = Reach::new()
    .object("station", 2.0)
    .object("cabinet", 0.5)
    .lines(0.2)
    .through("joint")
    .sites(0.01);
```

Apply the rules with `net.set_reach(reach)`. A station wall may justify a
two-metre gap while a cabinet needs only half a metre.

### Reach settings in JSON

With `serde`, an empty object `{}` means touch only. This JSON matches the Rust settings above.

```json
{"objects":{"cabinet":0.5,"station":2.0},"lines":0.2,"sites":0.01,"through":["joint"]}
```

Omit `lines` to disable end-to-line matching. Set `"lines":0` to match an end
exactly on another line’s interior. Enabled sites have a minimum radius of
1 mm. Decoding rejects unknown keys and distances outside 0 to 300,000,000 metres.

### Setting reach from a survey

Before choosing a reach, measure the export: `survey(metres)` lists for every line end the nearest point of each kind,
the nearest end of another line and the nearest other line, with distances. It joins nothing; separations, recorded
links and sites do not change it.

```rust
use utilnet::{Coord, Element, Near, Network, Role};

let mut net = Network::new();
net.add(Element::point("S", Role::Source, "station", Coord::new(0.0, 0.0)))?;
net.add(Element::point("K", Role::Device, "cabinet", Coord::new(200.0, 0.0)))?;
net.add(Element::line("C1", "cable", vec![Coord::new(1.4, 0.0), Coord::new(199.7, 0.0)]))?;

// How far do cable ends stop from stations and cabinets?
let mut gaps: Vec<(String, f64)> = net
    .survey(5.0)
    .into_iter()
    .flat_map(|end| end.nearest)
    .filter(|n| n.near == Near::Point)
    .map(|n| (n.kind, n.metres))
    .collect();
gaps.sort_by(|a, b| a.0.cmp(&b.0));
assert_eq!(gaps.len(), 2);
assert_eq!(gaps[0].0, "cabinet");
assert!((gaps[0].1 - 0.3).abs() < 1e-9);
assert_eq!(gaps[1], ("station".to_string(), 1.4));
# Ok::<(), utilnet::Error>(())
```

Bin the distances per kind and set each reach just past where most ends stop: here 0.5 m for cabinets and 2 m for
stations. An end with nothing near it at 5 m is a loose end whatever the reach. The distance is clamped to 1 mm … 100 m.

## When there is no single answer

| Drawing | Result |
|---|---|
| An end within reach of two cabinets | `several-candidates:C1:end`, listing both, nearest first |
| An end on two stacked points (an export's duplicate) | `several-candidates`, nothing joined; with sites, both joined |
| An end within reach of a site and of a cabinet beside it | `several-candidates`, with or without sites |
| More than eight line ends meeting at one spot, no device | `several-candidates`: no joint is built with ten cables and nothing drawn |
| An end that reaches nothing | `loose-end:C1:start` |

A question lists at most eight candidates (`CANDIDATES`). See [Questions](@/docs/questions.md).

## Sites

Some exports draw each piece of equipment at one place as its own point: PoP and OLT, house transfer point and
splitter, transformer and switchgear, a few millimetres apart. With `Reach::sites(0.01)`, points within a centimetre of
each other, one after another, are one site. A line end that reaches one of them, by touch or within reach, joins
every one, each with its own distance. Which of them the cable enters is left open: tracing passes through the site,
and none of its points alone carries what lies behind it. Sources are the exception: the sources of one site, such as
a PoP and its handover point, are one feed. They raise no `several-sources` question, and what hangs on the site hangs
on each of them.

A line end reaching two sites, or a site and another object, is a question; so is a site of more than eight points,
which is no site but a crowd. Without sites, several points at one end are a `several-candidates` question, which is
what you want for points stacked by mistake. `net.sites()` lists every site, members by id, to show on a map.

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "pop", Coord::new(0.0, 0.0)))?;
    net.add(Element::point("OLT", Role::Device, "olt", Coord::new(0.0, 0.002)))?;
    net.add(Element::line("F", "fibre", vec![Coord::new(1.5, 0.0), Coord::new(80.0, 0.0)]))?;
    net.set_reach(Reach::new().object("pop", 3.0).sites(0.01));
    assert_eq!(net.sites(), [["OLT", "PoP"]]);
    let at_f: Vec<&str> = net.neighbours("F")?.into_iter().map(|(id, _)| id).collect();
    assert_eq!(at_f, ["OLT", "PoP"]); // both, though only the PoP's kind has a reach
    Ok(())
}
```

Two sources at one site feed as one:

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "source", Coord::new(0.0, 0.0)))?;
    net.add(Element::point("UeP", Role::Source, "source", Coord::new(0.005, 0.0)))?;
    net.add(Element::point("H", Role::Consumer, "home", Coord::new(80.0, 0.0)))?;
    net.add(Element::line("C", "cable", vec![Coord::new(1.5, 0.0), Coord::new(80.0, 0.0)]))?;
    net.set_reach(Reach::new().object("source", 3.0).sites(0.01));
    assert!(net.check().is_empty()); // no several-sources question
    assert_eq!(net.consumers_behind("UeP")?, ["H"]);
    assert!(net.feeders()[0].is_complete());
    Ok(())
}
```

## Lines drawn through a point

Cables are often drawn through a joint closure or a cabinet instead of ending there. With `Reach::through("joint")`, a
joint lying on a line, away from its ends, joins the line (`Evidence::OnLine`). The line keeps your id and stays one
connection per joint. Tracing reads it as its pieces between the joints: a path names every joint it passes, and a
joint carries the homes behind it.

An open point on a line does not cut it; draw such lines ending at the switch. A part fed from both sides that way is a
`several-sources` question.

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("M", "cable", vec![Coord::new(0.0, 0.0), Coord::new(100.0, 0.0)]))?;
    net.add(Element::point("J", Role::Device, "joint", Coord::new(40.0, 0.0)))?;
    net.add(Element::line("B", "cable", vec![Coord::new(40.0, 0.0), Coord::new(40.0, 20.0)]))?;
    net.add(Element::point("H", Role::Consumer, "house", Coord::new(40.0, 20.0)))?;
    net.add(Element::point("E", Role::Consumer, "house", Coord::new(100.0, 0.0)))?;
    net.set_reach(Reach::new().through("joint"));
    assert_eq!(net.path_to_source("E")?, Some(vec!["E", "M", "J", "M", "S"]));
    assert_eq!(net.consumers_behind("J")?, ["E", "H"]); // the joint carries both
    Ok(())
}
```

## Recorded connections

```rust
use utilnet::{Coord, Element, Network, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("K1", Role::Device, "cabinet", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(5.0, 0.0), Coord::new(50.0, 0.0)]))?;
    net.link("C1", "K1")?;
    net.link_by("C1", "K1", "answer:ana")?; // who recorded it; the later link wins
    Ok(())
}
```

A recorded connection is never replaced by an inference, whatever the reach. A recorded partner at a line's end
settles that end: nothing else is inferred there.

## Matching line ends

For historical snapshots, [record the joints in the edit batch](@/docs/records.md#preserving-recorded-joints).

Use `link_ends` when the record says exactly which ends meet. It works on
offset drawings and on `recorded_only()` lines. Match the first line’s
end to the second line’s end in each tuple. Supply one or two tuples.
An end can occur only once per line in this pair. Invalid edits leave the
previous connections and answers intact.

```rust
use utilnet::{Coord, Element, LineEnd::{Start, End}, Network};

let mut net = Network::new();
for (id, y) in [("A", 0.), ("B", 8.)] {
    net.add(Element::line(id, "pipe", vec![Coord::new(0., y), Coord::new(10., y)]).recorded_only())?;
}
net.link_ends_by("A", "B", &[(End, Start)], "survey")?;
assert_eq!(net.end_contacts("B", "A")?, [(Start, End)]);
net.link_ends("A", "B", &[(End, Start), (Start, End)])?;
assert_eq!(net.connection_count(), 1);
assert_eq!(net.loops()[0].elements, ["A", "B"]);
net.set_open("A", true)?;
assert_eq!(net.bypassed_open_points(), ["A"]);
# Ok::<(), utilnet::Error>(())
```

The supplied matches replace the previous set and its attribution. Drawing
inference can still connect free ends to other elements. A plain `link` or
`link_by` discards the end details. `separate` removes every joint of the pair.

`end_contacts(a, b)` lists recorded matches or inferred line-end touches
in the direction requested, with the start of `a` first. It returns an
empty list for a plain recorded link, an interior tap or an unconnected
pair. `basis(a, b)` distinguishes those cases. Connection exports and
route hops retain one shared basis for the pair. [Export a record](@/docs/records.md#start-a-record-from-a-network)
with `record_edits()` to preserve explicit end matches.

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

## Fibres and splices

Represent each independent port, strand and splice as a separate element.
Use a point container for a passive closure and a line container for a passive
cable. A cable that also carries a trace of its own can be a regular line.
Any element can hold members. Only explicit links conduct between
`recorded_only()` elements, even at identical coordinates. These elements
also stay out of sites, the end survey and geometric candidate lists.

```rust
use utilnet::{Coord, Element, Network, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    let (a, b, c) = (Coord::new(0., 0.), Coord::new(5., 0.), Coord::new(10., 0.));
    net.add(Element::container("cable", "bundle", vec![a, b]))?;
    net.add(Element::point("box", Role::Container, "closure", b))?;
    net.add(Element::point("port", Role::Source, "port", a).recorded_only())?;
    net.add(Element::line("in", "strand", vec![a, b]).recorded_only())?;
    net.add(Element::point("X", Role::Device, "splice", b).recorded_only())?;
    net.add(Element::line("out", "strand", vec![b, c]).recorded_only())?;
    net.add(Element::point("home", Role::Consumer, "socket", c).recorded_only())?;
    net.place("in", "cable")?;
    net.place("X", "box")?;
    net.link("port", "in")?;
    net.link("in", "X")?;
    net.link("X", "out")?;
    net.link("out", "home")?;
    assert_eq!(net.path("port", "home")?.unwrap(), ["port", "in", "X", "out", "home"]);
    assert!(net.neighbours("box")?.is_empty());
    Ok(())
}
```
