# utilnet

Trace supply paths, detect closed rings and check outage impact with a typed Python API.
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

Use `Edit.link(a, b, by="survey")` or `Edit.link_ends(a, b, [("end", "start")], by="survey")`
to keep the recorder and any end matches in `MemoryStore`. Replace a pair with
`Edit.unlink` and a new link in the same `apply` call.

[Python examples](https://hupe1980.github.io/utilnet/docs/python/) ·
[Historical records](https://hupe1980.github.io/utilnet/docs/records/) ·
[Source](https://github.com/hupe1980/utilnet)
