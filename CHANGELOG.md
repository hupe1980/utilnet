# Changelog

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
