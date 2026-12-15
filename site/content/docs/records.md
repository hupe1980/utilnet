+++
title = "Records and schematics"
description = "Query utility network history, export recorded links and named ends, and draw network schematics."
weight = 45

[extra]
search_title = "Utility network history and bitemporal snapshots"
+++

## What did we know on the day?

Use `store.at(day, version)` to trace the network as it was known at a specific revision.
The field day tells you when a switch opened. The version tells you when someone recorded it.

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
until the next scheduled change of that object. Edits on the same day run in version order.

## Start a record from a network

Use `record_edits()` to seed an empty store from a network you already built.
It copies the elements, all current named candidates and recorded pairs. It
preserves recorder names and explicit end matches without running inference.
A drawing match stays inferred, so a later redraw can change it.

```rust
use utilnet::{Coord, Element, LineEnd::End, MemoryStore, Network, Role, Store};

let mut net = Network::new();
net.add(Element::line("L", "cable", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
net.add(Element::point("K", Role::Device, "cabinet", Coord::new(15., 0.)))?;
net.name_end("L", End, "K", "destination")?;
net.link_by("L", "K", "survey")?;

let mut book = MemoryStore::new();
let first = book.apply(&net.record_edits(), 1, 0)?;
let saved = book.at(1, first)?;
assert_eq!(saved.named_targets("L", End)?, [("K", "destination")]);
assert_eq!(saved.record_edits(), net.record_edits());
# Ok::<(), utilnet::StoreError>(())
```

The batch orders elements by id, candidates by line, end and target, then links
by ascending pair. It includes hidden candidates, even those excluded by
`separate`. **Reapply separations before tracing** if the drawing depends on them.
Keep reach, placements, review decisions and earlier revisions separately.
An empty network yields no edits, so skip `apply` in that case. Use ordinary
edits for changes to an existing record.

## Editing and conflicts

Pass an ordered batch and the version you edited to `apply`.

| Edit | Effect | IDs checked for conflicts |
|---|---|---|
| `Put` | Insert or replace an element | Element |
| `Remove` | Drop the element and its links and references | Element and all recorded or named peers |
| `Link`, `Unlink` | Add or remove a recorded pair | Both endpoints |
| `Name` | Add a candidate at one line end | Line and target |
| `ClearNames` | Withdraw candidates at one end | Line and all withdrawn targets |

If any of these ids changed since your version, `StoreError::Conflict(ids)` lists them.
Disjoint edits can proceed. A failed batch leaves the history unchanged, including
when a backdated deletion would invalidate a scheduled link or name.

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

Set the same reach on each snapshot before comparing traces.

## Named ends

Save each matching point from the plan with `Edit::name_end`. The point and line
must already exist when the edit runs, even within a batch. A recorded joint
takes priority at that end. Unlinking it reveals the plan reference again.

```rust
use utilnet::{Coord, Edit, Element, LineEnd::End, MemoryStore, Role, Store};

let mut book = MemoryStore::new();
let first = book.apply(&[
    Edit::Put(Element::line("L", "cable", vec![Coord::new(0., 0.), Coord::new(10., 0.)])),
    Edit::Put(Element::point("A", Role::Device, "cabinet", Coord::new(10., 0.))),
    Edit::Put(Element::point("B", Role::Device, "cabinet", Coord::new(15., 0.))),
    Edit::name_end("L", End, "B", "destination"),
], 1, 0)?;
let corrected = book.apply(&[
    Edit::clear_names("L", End),
    Edit::name_end("L", End, "A", "destination"),
], 2, first)?;
let original = book.at(2, first)?;
assert_eq!(original.named_targets("L", End)?, [("B", "destination")]);
assert_eq!(original.path("L", "B")?, Some(vec!["L", "B"]));
assert_eq!(book.at(2, corrected)?.named_targets("L", End)?, [("A", "destination")]);
# Ok::<(), utilnet::StoreError>(())
```

Adding another target without clearing raises a conflict question when the end is
uncovered. For the same target, the lexically first field wins. Clear and resupply
all candidates to replace a field. Clearing an empty end succeeds. A compatible
`Put` retains references. Withdraw them before changing the line to a point,
changing the target to a line or marking either participant `recorded_only`.
Removing and recreating an id starts with no references.

With `serde`, the correction above serializes as follows.

```json
[
  {"clear_names":{"line":"L","end":"end"}},
  {"name":{"line":"L","end":"end","target":"A","field":"destination"}}
]
```

## Storage costs

`MemoryStore` keeps the full log and indexes current neighbours. Appends check
affected peers once per group. Backdated corrections rebuild the index and
validate later edits. Reads replay visible edits. Batch changes that belong
in one revision.

## Testing another store

Implement `Store` and pass a factory for a fresh isolated network to the same suite.

```rust
utilnet::conformance::run(utilnet::MemoryStore::new);
```

The suite checks history, conflicts, rollback, attribution, end matches, named
candidates and questions. Serialize conflict checks and publication in one
transaction. For interval tables, also test that rows for the same key never
overlap in both field and record time.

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

`schematic(&["K"])` moves only K. Pass all ids to lay out the whole network
or an empty slice to keep geographic positions. Lines use the midpoint of
their ends. Draw symbols at the returned positions and connect them with
`connections()`. Layout leaves inference unchanged. Labels may overlap.

Check inferred joins before tracing elements with unreliable coordinates.
