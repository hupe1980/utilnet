+++
title = "Questions"
description = "Review unresolved connections, missing sources and conflicting feeder labels in order of estimated customer impact."
weight = 30

[extra]
search_title = "Review GIS connectivity errors and ambiguous line ends"
+++

A `Question` identifies an unresolved issue, the elements involved and the
combined weight of consumers at risk. Its ID is independent of import order. In JSON, `at` is
present only when the question has a single location. The origin `{"x":0,"y":0}`
is a valid location.

```rust
use utilnet::Network;

fn print_questions(net: &Network) {
    for q in net.check() {
        println!("{:>4}  {q}", q.consumers);
    }
}
```

`check()` lists open questions by estimated impact, highest first, then by ID.
See [Answers](@/docs/answers.md) for the action that resolves each kind.

Use `net.check_limit(20)` (Python `net.check(limit=20)`) for the first screen.
It returns up to 20 questions in exactly the order of `check()`. Zero skips the
check. A positive limit bounds the output. The first call can still inspect the
whole network. Refresh after an answer because priorities can change.

For the next screen call `net.check_window(20, 20)` in Rust or
`net.check(20, offset=20)` in Python. Offsets count visible rows from zero.
A past-end offset returns an empty page. Only returned rows are copied.
A single row can contain a whole part. Restart at zero when the network or
its answers change. Use the stable id and saved evidence to revisit a finding.

## The kinds

| Id | Means | Elements |
|---|---|---|
| `loose-end:<line>:start` | this end of the line joins nothing | the line |
| `several-candidates:<line>:end` | this end could join several; nothing is joined | the line, then up to eight candidates nearest first |
| `no-source:<smallest id>` | no source feeds this part | every element of the part, by id |
| `several-sources:<smallest source in it>` | sources at several places feed this part with no open point between them; the sources of one [site](@/docs/connections.md#sites) are one, and an open source feeds what it is joined to | the sources, open ones beside the part included, by id |
| `source-loop:<length-prefixed ids>` | one closed basis cycle passes through sources from distinct sites | [cycle members in order](@/docs/tracing-and-feeders.md#point-to-point-routes-and-rings) |
| `shorter-than-ends:<line>` | the recorded length is shorter than the straight distance between its ends | the line |
| `mixed-feeders:<feeder id>` | the elements of one feeder state different feeders | the elements against the majority, by id |

A part fed only by open sources beside it takes its smallest element's id instead: an open source may border two parts.

## Reading the evidence

Use `question.key()` and `question.end()` for filters. Element ids can contain punctuation.
Keep the full question id as the key for saved answers.

```rust
use utilnet::{Language, Question, QuestionKind};

fn review(q: &Question) {
    println!("{}", q.message(Language::German));
    if let QuestionKind::SeveralCandidates { end, reason, total, candidates } = &q.kind {
        println!("{end:?} · {reason:?} · {} of {total}", candidates.len());
        for hit in candidates {
            println!("{:?} · {:?} · {} m", hit.id, hit.near, hit.metres);
        }
        if !q.impact_complete() {
            println!("Some possible connections are outside this impact estimate.");
        }
    }
}
```

The reason `conflicting-names` means several eligible points were named for this end.
The total counts distinct direct targets at the deciding step after separations.
At most eight are shown, ordered by distance then id. A crowded site can have just one
direct hit. In that case or when the list is truncated, the consumer estimate can omit
affected parts. Even a complete estimate measures uncertainty, never guaranteed gain.
With serde, read `kind.key` for the variant and `kind.end` for the line end.
English and German messages are for display. Machine fields preserve raw ids.

Many loose ends are plain ends of a cable: the question is whether something belongs there.

## End users in doubt

Each consumer counts by its weight: 1 unless set with `with_weight`, so a house connection with six flats counts six.

| Question | Counts |
|---|---|
| inference (loose end, several candidates) | the consumers of the parts its elements touch, when no source or several feed them |
| no source, several sources, source loop | the consumers of the part |
| mixed feeders | the consumers behind the elements that disagree, each once |
| length | none |

A loose end in a part fed by exactly one source, or one site, counts zero: whatever the answer, the consumers keep their source. A
part whose several-sources question is [accepted](@/docs/answers.md#a-meshed-part) counts as fed.

## Stated feeders, a second opinion

Your GIS may state, per element, which feeder it belongs to. Give it with `with_feeder`. utilnet compares it with the
feeder it finds:

```rust
use utilnet::{Coord, Element, Network, QuestionKind, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    for (i, label) in ["A", "A", "B", "A"].iter().enumerate() {
        let (x0, x1) = (i as f64 * 30.0, (i + 1) as f64 * 30.0);
        let line = Element::line(format!("C{i}"), "cable", vec![Coord::new(x0, 0.0), Coord::new(x1, 0.0)]);
        net.add(line.with_feeder(*label))?;
    }
    net.add(Element::point("H1", Role::Consumer, "house", Coord::new(120.0, 0.0)))?;
    let q = &net.check()[0];
    assert_eq!(q.id, "mixed-feeders:C0");
    assert_eq!(q.kind, QuestionKind::MixedFeeders { labels: vec![("A".into(), 3), ("B".into(), 1)] });
    assert_eq!(q.elements, ["C2"]);
    assert_eq!(q.consumers, 1); // H1 hangs on C2
    Ok(())
}
```

With no single most common label, every labelled element is named. Labels on sources, open points and containers are
not compared: a station feeds several feeders, and an open point bounds two. This is the check the ArcGIS Utility
Network makes for an inconsistent subnetwork name.

## Stable ids

An id is built from the ids of your data and nothing else: no counter, no position in a list. The same data, in any
order, give the same ids. [Accept](@/docs/answers.md) a question by its id, save the id, and replay it after the next
import.

## Printing

`Display` writes one line per question, such as
`several-candidates:C1:end: C1 could join K1 or K2`. Control characters in ids are escaped, so an id from a hostile
file cannot rewrite a terminal or forge a log line. With the `serde` feature, questions serialise as they are.
