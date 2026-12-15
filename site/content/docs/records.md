+++
title = "Records and schematics"
description = "Rebuild utility network history by field day and record version. Inspect recorded joints, verify a store and draw a schematic."
weight = 45

[extra]
search_title = "Network history, bitemporal records and schematics"
+++

## What did we know on the day?

A reviewer learns today that a switch was already open on day 12. The field day tells us
when it changed. The record version tells us when we learnt about it.

```rust
use utilnet::{Coord, Edit, Element, MemoryStore, Role, Store};

let mut book = MemoryStore::new();
let switch = Element::point("K", Role::Device, "switch", Coord::new(10., 0.));
let first = book.apply(&[
    Edit::Put(Element::point("S", Role::Source, "station", Coord::new(0., 0.))),
    Edit::Put(switch.clone()),
    Edit::Put(Element::point("H", Role::Consumer, "house", Coord::new(20., 0.))),
    Edit::link("S", "K"),
    Edit::link("K", "H"),
], 1, 0)?;

let revised = book.apply(&[Edit::Put(switch.with_open(true))], 12, first)?;
assert_eq!(book.at(12, first)?.sources_of("H")?, ["S"]);
assert_eq!(book.at(11, revised)?.sources_of("H")?, ["S"]);
assert!(book.at(12, revised)?.sources_of("H")?.is_empty());

let net = book.at(12, first)?;
let map = net.schematic(&["K"])?;
assert_eq!(map["S"], Coord::new(0., 0.));
# Ok::<(), utilnet::StoreError>(())
```

Choose one calendar for field days, for instance days since 1970. Version zero is empty.
Both cutoffs are inclusive. Read the current cutoff with `head()`. A correction applies
until the next scheduled change of that object. The newest visible revision wins on a tie.

## Editing and conflicts

Pass an ordered batch and the version you edited. Use `Put` to insert or replace a whole
element. `Remove` drops its recorded links. `Link` and `Unlink` operate on undirected pairs.
Removing a record can reveal a connection inferred from the drawing.

A stale write to a changed id returns `StoreError::Conflict(ids)`. Link edits touch both
endpoints. Disjoint edits can proceed. Review conflicts before submitting a fresh batch.
A rejected batch leaves the version and all snapshots unchanged. This includes a backdated
deletion that would break a scheduled link.

## Preserving recorded joints

Use `Edit::link` or `Edit::link_by` for ordinary pairs. When a survey identifies
[which ends meet](@/docs/connections.md#matching-line-ends), use `Edit::link_ends`
or `Edit::link_ends_by`. Supply each tuple in argument order.

```rust
use utilnet::{Coord, Edit, Element, LineEnd::{End, Start}, MemoryStore, Store};

let mut book = MemoryStore::new();
let strand = |id: &str, y| Edit::Put(Element::line(id, "strand",
    vec![Coord::new(0., y), Coord::new(5., y)]).recorded_only());
let first = book.apply(&[
    strand("A", 0.), strand("B", 10.),
    Edit::link_ends_by("B", "A", [(Start, End)], "survey"),
], 1, 0)?;
let revised = book.apply(&[
    Edit::Unlink("A".into(), "B".into()),
    Edit::link_ends("A", "B", [(End, Start), (Start, End)]),
], 2, first)?;
assert_eq!(book.at(2, first)?.end_contacts("A", "B")?, [(End, Start)]);
assert_eq!(book.at(2, revised)?.loops().len(), 1);
# Ok::<(), utilnet::StoreError>(())
```

A second create on a live pair fails. Unlink and recreate it in one batch to replace
the entire record, including attribution. Unlink explicit joints before changing a
line to another role. A scheduled link supersedes an earlier correction on its field day.

Snapshots retain recorded end matches, recorder names and `recorded_only` flags.
Keep named candidates, placements and review decisions separately. Set the same
reach on each snapshot to compare traces.

## Storage costs

The in-memory store keeps roles and neighbours for the latest field state. Writes at or after the maximum
committed day check just the edits and affected links. A failed operation rolls back the batch.
Earlier corrections rebuild that state and validate later operations before publication.
Reads replay visible edits in field order. Memory grows with the log, changed ids and live graph.
Batch imports when all edits should share one revision.

## Testing another store

Implement `Store` and pass a factory for a fresh isolated network to the same suite.

```rust
utilnet::conformance::run(utilnet::MemoryStore::new);
```

The suite checks visible history, conflicts, rollback, link lifetime, recorder names,
end matches and isolation from inference. For raw intervals, test the database constraint directly. For the same network and key,
two rows must never overlap in both field time and record time. Serialize conflict checks
and publication in one transaction.

For a report covering every case, use `verify`. A failure identifies the case, one-based
step, operation and mismatch. Adapter error messages and unexpected ids stay out of the report.

```rust
use utilnet::{conformance, MemoryStore};

if let Err(failures) = conformance::verify(MemoryStore::new) {
    for failure in failures {
        eprintln!("{failure}");
    }
    panic!("store verification failed");
}
```

An asynchronous adapter can borrow its connection across awaits. Run each case on an empty
record and return the actual revisions, including any gaps. This example uses a memory
store to show the dispatch boundary. Replace its calls with your database operations.

```rust
use utilnet::{MemoryStore, Store, conformance::{cases, Request, Reply, Failure}};

async fn verify_cases() -> Result<(), Failure> {
    for case in cases() {
        let mut store = MemoryStore::new();
        case.run_async(async |request| match request {
            Request::Head => store.head().map(Reply::Version),
            Request::Apply(batch, day, base) => store.apply(batch, day, base).map(Reply::Version),
            Request::At(day, known) => store.at(day, known).map(|n| Reply::Snapshot(Box::new(n))),
        }).await?;
    }
    Ok(())
}
```

Use `case.request()` and `case.check(reply)` for finer control. A mismatch keeps the
request pending. Avoid repeating a write until you know whether it committed.

For future reads and writes the suite asks for one past the last returned
revision. Return `StoreError::UnknownVersion`. The suite checks the error kind
and that a refused write leaves the head unchanged. An adapter may report
its own revision number in the error.

## When does a backdated link end?

A link expires when either endpoint is removed. Suppose A and B exist, and
you schedule removal of A on day 8. You then record a link starting on day 5.

| Snapshot after the correction | Visible state |
|---|---|
| Day 4 | A and B, unlinked |
| Day 6 | A and B, linked |
| Day 8 | B alone |
| Day 10, after restoring A | A and B, unlinked |

Keep the deletion boundary even when a query hides missing endpoints.
Otherwise restoring A can bring the expired link back.

Run `just postgres` with Docker and OpenSSL to test an isolated PostgreSQL 17
journal, including concurrent writes, rollback and visibility after reconnect.

## Schematics

`schematic(&["K"])` frees only K. Pass all ids to lay out the whole network, or an empty
slice to keep geographic positions. Points keep their coordinates and lines use the
midpoint of their ends. Draw a symbol at each returned position and connect the symbols
using `connections()`. A spring layout pulls connected symbols together and pushes
nearby symbols apart. It uses a ten-unit target spacing and bounded local work.
Labels may still overlap. Positions are illustrative and never change inference.
The input network still requires valid geometry. Marking a position as unreliable only
affects this drawing, so check the inferred joins before using a trace.
