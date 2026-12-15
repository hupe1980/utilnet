+++
title = "Answers"
description = "Link or separate elements, open a switch or accept a finding. Compare saved evidence before replaying decisions after import."
weight = 35

[extra]
search_title = "Resolve and replay network review decisions"
+++

Each decision takes effect on the next read. Save the IDs and evidence needed
to review it after a new import.

| Call | Says | Lists for saving |
|---|---|---|
| `link_ends(a, b, ends)` | these line ends meet | `end_contacts(a, b)` and the pair’s recorder |
| `link(a, b)`, `link_by(a, b, who)` | these two are joined | `connections()`, recorded ones with who recorded them |
| `separate(a, b)` | these two are not joined | `separations()` |
| `set_open(id, open)` | this switch, fuse or valve is open, or closed | your own data |
| `accept(question)` | the data are right as they are | `accepted()` |

## Which answer for which question

| Question | Answers |
|---|---|
| `loose-end` | Record a link or accept an intentional dead end. |
| `several-candidates` | Link the correct candidate or separate incorrect ones. For `conflicting-names`, use `clear_names` and supply the correct reference with `name_end`. |
| `no-source` | Connect the part or accept it if out of service. |
| `several-sources` | Mark the open point with `set_open` or accept an intentional mesh. |
| `source-loop` | Check the ring in traversal order. Correct the switch state or accept the ring separately. |
| `shorter-than-ends` | Correct the length or accept a schematic drawing. |
| `mixed-feeders` | Separate a wrong join or correct the feeder label. |

## Accept

```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(40.0, 0.0)]))?;
    net.add(Element::point("K1", Role::Device, "cabinet", Coord::new(41.0, 0.5)))?;
    net.add(Element::point("K2", Role::Device, "cabinet", Coord::new(41.0, -0.5)))?;
    net.set_reach(Reach::new().object("cabinet", 2.0));

    // C1 ends between two cabinets: K2 is wrong, so the end joins K1.
    net.separate("C1", "K2")?;
    assert_eq!(net.neighbours("C1")?[0].0, "K1");

    // K2 is a spare cabinet, not yet in service.
    net.accept("no-source:K2")?;
    assert!(net.check().is_empty());

    // Save these, and replay them after the next import.
    assert_eq!(net.accepted(), ["no-source:K2"]);
    assert_eq!(net.separations(), [("C1", "K2")]);
    Ok(())
}
```

An accepted question stays accepted until `reopen`, whatever later changes do, like an exception in a geodatabase
topology. If the data stop raising it, nothing is listed; reopen it and it is asked again only if the data raise it
again. Accepting an id the current check does not ask is refused with `Error::UnknownQuestion`: a typo, or a saved
answer to a question the new data no longer raise.

## Separate

`separate(a, b)` removes the connection between two elements, recorded or inferred, and blocks inference until you link the pair.
It narrows the choice rather than making one: an end with exactly one candidate left joins that one, with its
evidence. With none left, it is a loose end. A joint of three touching ends keeps every pair
but the separated one.

`link` and `separate` on the same pair: the later wins. Linking a separated pair lifts the separation.

## Who answered

Use `link_by("C1", "K1", "answer:ana")` to keep the recorder’s name. A plain
`link` clears attribution and explicit end matches. Use
[`record_edits()`](@/docs/records.md#start-a-record-from-a-network) to preserve both.

## Set open

`set_open("SW4", true)` opens a switch without rebuilding the element. Connections stay; parts, traces, questions and
feeders follow at once. Setting a source open keeps it a source.

## A meshed part

Some networks run meshed on purpose. Accept the part's `several-sources` question, and the part counts as fed: loose
ends in it no longer leave its consumers in doubt, and its feeder, with both sources, is complete once no other question
touches it.

## Saving and replaying

Save the full question before accepting it. A stable id identifies the issue even when
a cabinet moves or the number of people affected changes. Save the network identity,
reach policy and review context alongside the question. Rust callers can persist the
question with the optional serde feature.

1. Restore elements, reach and named references, then apply recorded links and saved separations in decision order.
   Use `link_ends` or `link_ends_by` for saved end matches. The latest link or separation wins for a pair.
2. Restore switch states. Review intentional meshes first because their acceptance changes
   the consumer count on other questions.
3. Compare each saved question with `review`. Apply or withdraw an acceptance explicitly.

```rust
use utilnet::{Coord, Element, Network, Reach, Review, Role};

let mut net = Network::new();
net.add(Element::line("L", "cable", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
for id in ["A", "B"] {
    net.add(Element::point(id, Role::Device, "cabinet", Coord::new(11., 0.)))?;
}
net.set_reach(Reach::new().object("cabinet", 2.));
let saved = net.check().into_iter().find(|q| q.key() == "several-candidates").unwrap();
net.accept(&saved.id)?;
assert_eq!(net.review(&saved), Review::Unchanged);
net.add(Element::point("C", Role::Device, "cabinet", Coord::new(11., 0.)))?;
assert_eq!(net.review(&saved), Review::Changed);
assert!(net.reopen(&saved.id));
# Ok::<(), utilnet::Error>(())
```

| Result | Meaning |
|---|---|
| `Unchanged` | All question fields match and the impact scope is complete |
| `Changed` | At least one visible fact differs, even if the displayed text is identical |
| `Incomplete` | Visible facts match but omitted targets or site members could differ |
| `Absent` | The current network raises no question with that id |

The comparison includes exact distances, location and weighted impact. It treats this one
question as reopened while keeping other acceptances in effect. It never changes an answer.
Unchanged describes only the reported facts. Different network histories can yield the
same question. An id alone cannot establish that the facts still match.
