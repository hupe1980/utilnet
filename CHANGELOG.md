# Changelog

## 0.12.0 (2026-12-20)

- Preview line isolation in Rust and Python with `isolation`. Identify boundary devices and affected consumers, trace a surviving route or confirm the line was already unfed.
- Page through review questions with Rust `check_window(offset, limit)` or Python `check(limit, offset=...)`.
- Include CycloneDX inventories for the Rust core and Python extension.

## 0.11.0 (2026-12-15)

- Start a fresh store with `Network::record_edits()` in Rust or `net.record_edits()` in Python. The batch includes elements, named candidates and recorded links with attribution and end matches.
- Save and clear named ends with `Edit::name_end` and `Edit::clear_names`. Inspect candidates with `named_targets` even when a recorded link wins.
- Check each affected group of neighbours once per batch during conflict detection.

### Breaking change for store adapters

Handle `Edit::Name` and `Edit::ClearNames`. Track both participants, including peers affected by a clear or removal. Run the `named-ends` and `record-export` conformance cases.

## 0.10.0 (2026-12-15)

### Tracing and connectivity

- Trace between any two elements with `path` or `path_with_basis`. Inspect independent rings with `loops` and alternate routes around open elements with `bypassed_open_points`.
- Resolve line ends by field reference with `name_end`. Remove candidates with `clear_names`. Conflicting targets raise `conflicting-names`.
- Record one or two joints per line pair with `link_ends` or `link_ends_by`. Inspect matches with `end_contacts`. Preserving both contacts fixes missed rings and incorrect shortcuts.
- Model isolated ports, fibres and splices with `recorded_only()` and point containers.
- Preserve recorder names and end matches in historical snapshots in Rust and Python.

### Breaking changes

- Replace `Edit::Link(a, b)` with `Edit::link(a, b)`. The variant carries a `LinkRecord`. Convert JSON link arrays to `{"link":{"a":"A","b":"B"}}` with optional `by` and `ends` fields.
- Add `recorded_only: false` to Rust element literals or use constructors. Handle `ConflictingNames` in exhaustive ambiguity matches.
- `place` accepts all roles as hosts. Replace `Error::NotContainer` checks with your own role restrictions.
- Review `source-loop` separately from `several-sources` for rings through distinct source sites.

## 0.9.0 (2026-12-15)

### Breaking changes

- `Shape` now uses `point` and `line` as JSON keys. Rename `Point` and `Line`
  in stored shapes before decoding them.
- Serde omits `by` on unattributed links and `at` on questions without a
  location. Treat missing fields as absent. Explicit `null` still decodes
  as absent. Empty names and coordinates at the origin are preserved.
- `Reach` serializes only configured rules. Empty settings serialize as `{}`.
  Decoding rejects unknown keys and invalid distances. Site radii below 1 mm
  use the same minimum as `Reach::sites`.

### Performance

- Inference ignores unused point kinds when sizing the search grid. Touch
  and proximity checks share one candidate lookup per line end.

## 0.8.0 (2026-12-14)

### Breaking changes

- Serde uses flat `basis` and `evidence` tags on connections, with kebab-case
  values. For example, replace `{"Inferred":{"NearLine":{"metres":1.5}}}`
  with `{"basis":"inferred","evidence":"near-line","metres":1.5}`.
- Python `Hop.basis` now distinguishes `recorded` from `inferred`. Read the
  inference kind from `Hop.evidence`, which is `None` for recorded links.
- Proximity evidence now rejects negative, nonfinite and out-of-range metres
  during serialization and deserialization.

### Added

- Serialize borrowed Rust path hops and connection views directly.
- Count connections with `connection_count()`. Rust can borrow rows with
  `iter_connections()` or `connection_window(offset, limit)`. Python accepts
  `connections(offset=0, limit=20)`. Repeated pages reuse endpoint ordering.

### Store verification

- Check backdated links across a scheduled removal and reinsertion. Future
  probes use the next revision and accept any `UnknownVersion` payload.

## 0.7.0 (2026-12-14)

### Breaking changes

- Serde role names are lowercase. Convert stored values to `source`, `device`,
  `consumer`, `line` or `container` before loading older records.
- Line-end question variants now carry evidence. Update Rust match arms to use
  struct patterns. Serde uses a `key` tag and kebab-case end and candidate names.
  Question IDs are unchanged.

### Added

- Typed Python package for CPython 3.11 and newer.
- `Store`, `MemoryStore` and `Edit` for historical reads by field day and record version.
  Synchronous and async conformance checks include structured failure reports.
- `basis` and `path_to_source_with_basis` explain connections. `elements_behind`
  lists all elements that lose supply. `schematic` positions symbols for display.
- `check_limit` returns the highest-priority questions. Inspect candidate distances,
  render English or German messages and compare saved evidence with `review`.
- `score` evaluates inferred connections against independent labels.

### Performance

- Reuse adjacency across switch changes and question ordering across ordinary
  acceptances. Surveys skip coincident points of the same kind.

## 0.6.0 (2026-12-12)

Reach from evidence, and answers that agree: a survey of line ends, check following tracing for open sources, and
every answer tested against plain searches on generated networks. From an independent review of 0.5.0.

### Added

- `Network::survey(metres)`: for every line end, the nearest point of each kind, the nearest other line end and the
  nearest other line, with distances (`EndSurvey`, `Nearest`, `Near`, `LineEnd`, `SURVEY_MAX`). Set reach from the
  export, not from a guess; the guide shows how.

### Changed (breaking)

- An open source feeds the parts it is joined to in `check` and `feeders`, as it already did in tracing: such a part
  asks no `no-source` question and its feeder can be complete. An open and a closed source beside one part ask
  `several-sources`, naming both. The question takes its id from the smallest closed source in the part, or from
  its smallest element when only open sources beside it feed it.
- Inside a part accepted as meshed, `mixed-feeders` questions count no consumer in doubt.

### Tests

- Generated networks (`tests/generated.rs`): every answer checked against plain searches on 600 seeded networks per
  run, 5,000 in CI; `UTILNET_SEEDS` and `UTILNET_SEED` to run more or one.

### Fixed

- Displaying a `Question` with no elements no longer panics.

## 0.5.0 (2026-12-12)

A hard cut in behaviour, no call changes: the sources of one site feed as one. From trasse's use of 0.4.

### Changed (breaking)

- With `Reach::sites` set, the sources of one site, such as a PoP and its handover point, are one feed. A part fed
  only by them raises no `several-sources` question and leaves no consumer in doubt, and its feeder is complete. A
  source at another site or at none in the same part still asks, with the same id and elements as before.
- `consumers_behind` and `count_behind` of such a source give what hangs on the whole site, not nothing.

## 0.4.0 (2026-12-12)

A hard cut: tracing names the joints a cable is drawn through, and sites form within a distance for every reach rule.
From trasse's use of 0.3.

### Added

- `Network::sites()`: every site, members by id, to show on a map.

### Changed (breaking)

- `Reach::sites(metres)` takes a distance: points within it of each other, one after another, are one site (at least
  1 mm). A line end that reaches one point of a site, by touch or within reach, joins every point of it, each with its
  own distance. A line end reaching two sites, or a site and another object, is a question; a site of more than
  `CANDIDATES` points is a crowd, never joined.
- Tracing reads a line with closed points of a passed-through kind on it as its pieces between them:
  `path_to_source` lists the line once per piece and each point between, and such a point carries the consumers
  behind it in `consumers_behind` and `count_behind`. The line keeps its id, connections and part; an open point on a
  line does not cut it.

## 0.3.0 (2026-12-12)

A hard cut: inference follows the state, so an answer shows at once. Sites, cables drawn through joints, weighted
end users, and who recorded a connection. From trasse's first use of 0.2.

### Added

- `Network::set_reach()` and `reach()`: how connections are inferred, held by the network.
- `Reach::sites()`: a line end touching several points (up to `CANDIDATES`) joins each of them.
- `Reach::through(kind)`: a point of that kind lying on a line, away from its ends, joins the line, with
  `Evidence::OnLine`. Lines are not split.
- `Element::with_weight()` and `Element.weight`: how many end users a consumer stands for.
- `Network::link_by()`: a recorded connection with who or what recorded it.

### Changed (breaking)

- `Network::connect()` is gone. Inferred connections and line-end questions are worked out on the first read after a
  change and follow `add`, `link`, `separate` and `set_reach` at once. A new network infers by touch only.
- `Basis::Recorded` is `Basis::Recorded { by: Option<String> }`; `Basis` is `#[non_exhaustive]`.
- `Question.consumers` and `count_behind()` count consumers by weight, as `u64`.
- `Reach` serialises its kinds in sorted order.

### Fixed

- A `link` did not clear a line-end question until `connect` ran again; `separate` and `add` had the same delay.
- Searching near a line measured the whole line per candidate; it measures only the segments nearby, so a line of
  100,000 vertices near 10,000 points stays cheap.

## 0.2.0 (2026-12-11)

A hard cut: answers to questions that survive a re-import, results that do not depend on the order of the data,
bounded cost on hostile data, questions in the order worth answering, and feeders for power flow.

### Added

- Answers: `Network::accept()`, `reopen()` and `accepted()` keep a question answered as it is; `separate()` and
  `separations()` keep two elements apart, and `connect()` never joins them; `set_open()` opens or closes an element.
  `Error::UnknownQuestion` refuses an id the current check does not ask.
- `Network::feeders()` and `Feeder`: what hangs together behind its sources up to the open points, elements in order
  from the source, bounding open points, the ids of the questions touching it, and `is_complete()`.
- `Element::with_feeder()` and `Element.feeder`: the feeder the source data state. A feeder whose elements state
  different labels is a `QuestionKind::MixedFeeders` question naming the elements against the majority (all of them
  on a tie).
- `Question.consumers`: how many consumers a question leaves in doubt.
- `Network::count_behind()`: the number of consumers behind an element, in constant time once the index is built.
- `CANDIDATES` (8): the most candidates a question lists.
- `Error::NotContainer` when placing in something that is not a container.
- `examples/check.rs`; a guide at <https://hupe1980.github.io/utilnet/>.

### Changed (breaking)

- `connect()` returns nothing; `check()` returns every question (from inference, parts, lengths and stated
  feeders), sorted by `consumers`, most first, then by id.
- The same data in any order give the same answers: connections, question ids, feeders and every list.
  `connections()` returns a `Vec` sorted by id; `neighbours`, `contents`, `sources_of` and `consumers_behind` are
  sorted by id, `within` nearest first.
- `several-sources:<id>` uses the smallest source id; `no-source:<id>` the smallest id of the part.
- A line end touching several points is a several-candidates question instead of joining all of them; one touching
  more than eight other line ends too. A question lists at most eight candidates.
- When the two ends of a pair give different evidence, the strongest wins (recorded, touch, near an object, near a
  line), whatever the order.
- Tracing reads an index built once per state of the network; `consumers_behind` uses a dominator tree.
- Error and question texts escape control characters in ids.
- `Evidence` is `#[non_exhaustive]`.
- `check()` leaves accepted questions out; a part whose several-sources question is accepted counts as fed.
- `Feeder::is_complete()` means fed and no open question, so an accepted meshed feeder with several sources is complete.
- `link()` lifts a separation of the pair.

### Fixed

- One very long line no longer costs memory out of proportion: the grid adapts its cell to the data (a 50,000 km
  line took 883 MB, a line across the whole plane now takes 2 MB).
- Reach is clamped; NaN or infinite reach is treated as zero.
- A line recorded as teed into the middle of another no longer stops `connect()` at that line's nearer end.

## 0.1.0 (2026-12-11)

First release.

- Sources, devices, consumers, lines and containers with the ids of the source data.
- Recorded connections, and connections inferred at line ends by touch, near an object (reach per kind) or near
  another line, each with its basis; questions for ends with several candidates or none.
- Open points; lines placed in ducts and trenches.
- Tracing: sources of an element, the shortest way to a source, the consumers behind an element.
- Checks: parts without a source, parts with several sources, recorded lengths shorter than the ends allow.
- Optional `serde`.
