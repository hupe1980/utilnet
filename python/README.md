# utilnet

Build utility networks from GIS data, trace supply paths and preview isolation with a typed Python API.
Use CPython 3.11 or newer and projected GIS coordinates in metres.

```sh
python -m pip install utilnet
```

```python
from utilnet import Element, Network

net = Network()
net.add(Element.point("S", "source", "station", (0, 0)))
net.add(Element.line("L", "cable", [(0, 0), (12, 0)]))
assert net.path_to_source("L") == ["L", "S"]
hop = net.basis("L", "S")
assert hop and (hop.basis, hop.evidence) == ("inferred", "touch")

net.link("L", "S", by="survey")
hop = net.basis("L", "S")
assert hop and (hop.basis, hop.by) == ("recorded", "survey")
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

Call `net.check(limit=10)` for the highest-priority
questions or `net.connections(limit=20)` for the first 20 pairs in ID order.

## Network history

Start an empty store with `record_edits()`. Query a field day at a specific
revision with `at(day, known=version)`. Omit `known` for the latest revision.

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

The batch includes elements, named candidates and recorded links. Save reach,
placements and review decisions separately. Reapply separations before tracing.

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

[Python examples](https://hupe1980.github.io/utilnet/docs/python/) ·
[Historical records](https://hupe1980.github.io/utilnet/docs/records/) ·
[Source](https://github.com/hupe1980/utilnet)
