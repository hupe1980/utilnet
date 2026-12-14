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

A recorded hop has `basis == "recorded"`. Its `by` attribute is `None` unless
you supplied a name to `link`. Inferred hops carry `evidence` and, for proximity, `metres`.

Call `net.connections()` for every pair. Use nonnegative keyword arguments
`offset` and `limit` to build just the hops on screen. Offsets start at zero.
After a topology edit, restart at zero because pairs may have moved.

Use `net.check()` for questions in review order. Each has an id, a message, the
elements concerned and a consumer count. Record a decision with `link(a, b, by="survey")`,
`separate(a, b)`, `set_open(id, True)` or `accept(question.id)`. Inspect the result with
`net.feeders()`. A missing path is `None`. Unknown trace ids raise `utilnet.Error`.

## Historical reads

```python
from utilnet import Edit, Element, MemoryStore

store = MemoryStore()
switch = Element.point("K", "device", "switch", (10, 0))
first = store.apply([Edit.put(switch)], effective_day=1, base=0)
store.apply([Edit.remove("K")], effective_day=12, base=first)
assert store.at(12, known=first).element("K") is not None
assert store.at(12).element("K") is None
```

A stale write to a changed object raises `utilnet.Conflict`. Its `ids` list names the
objects to review. See [records and schematics](@/docs/records.md) for time and layout rules.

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
