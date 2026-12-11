+++
title = "Answers"
description = "How to answer utilnet's questions: link, separate, set open, accept. Answers are kept by stable id, saved and replayed after the next import."
weight = 35

[extra]
search_title = "Answering questions: accept, separate, set open, and replay after a re-import"
+++

A question is answered when the next `check()` no longer asks it; every answer shows in the next read. There are four
answers. Each is a call, each is kept in the network, and each can be listed for saving and
replayed after the next import.

| Call | Says | Lists for saving |
|---|---|---|
| `link(a, b)`, `link_by(a, b, who)` | these two are joined | `connections()`, recorded ones with who recorded them |
| `separate(a, b)` | these two are not joined | `separations()` |
| `set_open(id, open)` | this switch, fuse or valve is open, or closed | your own data |
| `accept(question)` | the data are right as they are | `accepted()` |

## Which answer for which question

| Question | Answers |
|---|---|
| `loose-end` | `link` the end to what it joins; or `accept`: the cable simply ends there |
| `several-candidates` | `link` the right candidate; or `separate` the wrong ones, and the one left is joined |
| `no-source` | `link` the part to the network; or `accept`: it is not built or not in service yet |
| `several-sources` | `set_open` the normally open point between them; or `accept`: the part runs meshed on purpose |
| `shorter-than-ends` | fix the length in your data; or `accept`: the drawing is schematic |
| `mixed-feeders` | `separate` a wrong join; or fix the label in your data and `accept` until the next import |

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

`separate(a, b)` removes the connection between two elements, recorded or inferred, and it is never inferred again.
It narrows the choice rather than making one: an end with exactly one candidate left joins that one, with its
evidence. With none left, it is a loose end. A joint of three touching ends keeps every pair
but the separated one.

`link` and `separate` on the same pair: the later wins. Linking a separated pair lifts the separation.

## Who answered

`link_by("C1", "K1", "answer:ana")` records the connection with who or what stated it; `connections()` returns it as
`Basis::Recorded { by: Some("answer:ana") }`, next to the export's own `link` with `by: None`. Save the recorded
connections with their `by`, and replay them with `link_by`.

## Set open

`set_open("SW4", true)` opens a switch without rebuilding the element. Connections stay; parts, traces, questions and
feeders follow at once. Setting a source open keeps it a source.

## A meshed part

Some networks run meshed on purpose. Accept the part's `several-sources` question, and the part counts as fed: loose
ends in it no longer leave its consumers in doubt, and its feeder, with both sources, is complete once no other question
touches it.

## Saving and replaying

Answers refer to ids from your data, never to positions, so they survive a re-import. Replay in this order:

1. add the elements, `set_reach`, `link` the recorded connections and `separate` the saved separations;
2. `set_open` the saved switch states;
3. `accept` the saved question ids.

The order within step 1 does not change the result. Reading in between does not either, but each read after a
change works inference out again, so replay first and read after. A refused acceptance is the news: the question it
answered is gone or has changed, so look again.

Accepting and checking again is cheap: the questions are worked out once per state of the network. Replaying 22,000
acceptances on a network of 484,000 elements and checking again takes a few milliseconds.
