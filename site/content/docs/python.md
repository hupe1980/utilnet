+++
title = "Python"
description = "Build and trace networks, inspect connection evidence and read earlier records with the typed Python package."
weight = 12

[extra]
search_title = "Utility network tracing and GIS connectivity in Python"
+++

Install with CPython 3.11 or newer.

```sh
python -m pip install utilnet
```

Coordinates are projected metres. Use lowercase roles. A station one metre away
can feed the cable once its reach is set.

```python
from utilnet import Element, Network

net = Network()
net.add(Element.point("S", "source", "station", (0, 0)))
net.add(Element.line("L", "cable", [(1, 0), (12, 0)]))
net.add(Element.point("H", "consumer", "house", (12, 0), weight=4))
assert net.survey(2)[0].nearest[0].metres == 1
net.set_reach({"station": 2})
assert net.connection_count() == 2
page = net.connections(offset=1, limit=20)
assert [(h.origin, h.target) for h in page] == [("L", "S")]
path = net.path_to_source_with_basis("H")
assert path and [(h.evidence, h.metres) for h in path] == [("touch", None), ("near-object", 1)]
assert net.elements_behind("L") == ["H", "L"]
assert net.count_behind("L") == 4
assert net.schematic(["L"])["H"] == (12, 0)
```

## Routes and references

```python
from utilnet import Element, Network

net = Network()
net.add(Element.line("L", "cable", [(0, 0), (12, 0)]))
net.add(Element.point("K", "device", "cabinet", (15, 0)))
net.name_end("L", "end", "K", "to_cabinet")
assert net.path("K", "L") == ["K", "L"]
hops = net.path_with_basis("K", "L")
assert hops and (hops[0].evidence, hops[0].field) == ("named", "to_cabinet")
assert not net.loops() and not net.bypassed_open_points()
assert net.clear_names("L", "end") == 1
assert net.path("K", "L") is None
```

Use `clear_names` before supplying corrected targets for an end.
For co-located ports, use `Element.point(...).recorded_only()` and explicit `net.link` calls.
A point with role `"container"` can hold splices via `net.place(splice, closure)`.
Read `is_recorded_only` to inspect the setting.

## Recorded joints

Each tuple names an end of the first line and an end of the second.
Supply the complete set of joints for this pair on each edit.

```python
from utilnet import Element, Network

net = Network()
for name, y in [("A", 0), ("B", 8)]:
    net.add(Element.line(name, "pipe", [(0, y), (10, y)]))
net.link_ends("A", "B", [("start", "start"), ("end", "end")], by="survey")
assert net.connection_count() == 1
assert net.loops()[0].elements == ["A", "B"]
net.link_ends("A", "B", [("end", "start")])
assert net.end_contacts("B", "A") == [("start", "end")]
assert not net.loops()
```

A plain `link` clears the end details. `separate` removes the whole pair.

A recorded hop has `basis == "recorded"`. Its `by` attribute is `None` unless
you supplied a name to `link` or `link_ends`. Inferred hops carry `evidence` and, for proximity, `metres`.

Call `net.connections()` for every pair. Use nonnegative keyword arguments
`offset` and `limit` to build just the hops on screen. Offsets start at zero.
After a topology edit, restart at zero because pairs may have moved.

Use `net.check()` for questions in review order. Each has an id, a message, the
elements concerned and a consumer count. Record a decision with `link(a, b, by="survey")`,
`separate(a, b)`, `set_open(id, True)` or `accept(question.id)`. Inspect the result with
`net.feeders()`. A missing path is `None`. Unknown trace ids raise `utilnet.Error`.

## Historical reads

`store.at(day, known=version)` reconstructs a field day using only edits known
at that revision. Omit `known` for the latest revision.

```python
from utilnet import Edit, Element, MemoryStore, Network

net = Network()
net.add(Element.line("L", "cable", [(0, 0), (12, 0)]))
net.add(Element.point("K", "device", "cabinet", (15, 0)))
net.name_end("L", "end", "K", "to_cabinet")

store = MemoryStore()
first = store.apply(net.record_edits(), effective_day=1, base=0)
store.apply([Edit.clear_names("L", "end")], effective_day=2, base=first)
assert store.at(2, known=first).named_targets("L", "end") == [("K", "to_cabinet")]
assert store.at(2).named_targets("L", "end") == []
```

- Use `record_edits()` once on a fresh store. Skip empty batches. Restore reach,
  placements and review decisions separately, including separations before tracing.
- To correct a field, submit `Edit.clear_names` and one `Edit.name_end` per match
  in the same batch. `named_targets` includes candidates hidden by recorded links.
- Use `Edit.link` or `Edit.link_ends` with `by="survey"` for attribution.
  Replace a pair with `Edit.unlink` and a new link in one batch.
- A stale write raises `utilnet.Conflict` if a touched id changed. Review
  `ids` on the exception. See [conflict rules](@/docs/records.md#editing-and-conflicts).

## Inspect an ambiguous end

```python
from utilnet import Element, Network

drawing = Network()
drawing.add(Element.line("L", "cable", [(0, 0), (10, 0)]))
for name in ("K1", "K2"):
    drawing.add(Element.point(name, "device", "cabinet", (11, 0)))
drawing.set_reach({"cabinet": 2})
assert [q.id for q in drawing.check(limit=1)] == [drawing.check()[0].id]
question = next(q for q in drawing.check() if q.key == "several-candidates")
assert question.end == "end" and question.total == 2
assert [(c.id, c.metres) for c in question.candidates] == [("K1", 1), ("K2", 1)]
print(question.render("de"))
drawing.accept(question.id)
assert drawing.review(question) == "unchanged"
drawing.add(Element.point("K3", "device", "cabinet", (11, 0)))
assert drawing.review(question) == "changed"
assert drawing.reopen(question.id)
drawing.link("L", "K1", by="survey")
assert drawing.review(question) == "absent"
assert [(h.target, h.by) for h in drawing.neighbours("L")] == [("K1", "survey")]
```

Use `question.reason` for the cause and `question.message` for English.
A crowded site or more than eight direct targets makes `question.impact_complete` false.
Keep the original question for comparison with the next drawing in the same session.
If hidden candidates could differ, matching visible facts yield `"incomplete"`.
Comparison leaves all acceptances unchanged. The Python object is an in-memory snapshot.

## Compare reach policies

Use a clean held-out drawing without feeder labels or review decisions.
Pass confirmed joins and independently confirmed non-joins as separate lists.

```python
from utilnet import Element, Network

net = Network()
net.add(Element.line("L", "cable", [(0, 0), (10, 0)]))
net.add(Element.point("K", "device", "joint", (11, 0)))
positive = [("L", "K")]
assert net.score(positive, []).missed == 1
net.set_reach({"joint": 2})
score = net.score(positive, [], ends=[("L", "end")])
assert (score.tp, score.missed, score.loose) == (1, 0, 0)
assert score.negatives == 0
```

With only positive labels, a perfect judged precision says little about wrong
joins. Check `score.unknown` and `score.judged` alongside `score.fp`.
Rates with no denominator are `None`. Use `score.excluded` to audit unmapped
or invalid references. A recorded pair contributes only to `score.recorded`.

## Preview isolation and page through findings

```python
from utilnet import Element, Network

net = Network()
net.add(Element.line("P", "pipe", [(0, 0), (10, 0)]).recorded_only())
for source, valve in [("S1", "A"), ("S2", "B")]:
    net.add(Element.point(source, "source", "tank", (0, 0)).recorded_only())
    net.add(Element.point(valve, "device", "valve", (0, 0)).recorded_only())
    net.link(source, valve)
    net.link(valve, "P")

preview = net.isolation("P", ["A", "B"])
assert preview.outcome == "isolated" and preview.boundary == ["A", "B"]
assert net.isolation("P", ["A"]).outcome == "unblocked"
assert net.check(20, offset=0)[0].key == "several-sources"
```

Supply both the closed line and the eligible closed devices. Inspect the
surviving `path` for an unblocked line, or `consumers` and `weight` for a verified
joint cut. An initially unsupplied line returns `already-unfed`. The preview
keeps switch states unchanged. A boundary can include redundant controls.
Use it for topology review only.

Fetch the next findings with `net.check(20, offset=20)`. Only visible questions
count toward the offset. Start again at zero after an edit or answer.
