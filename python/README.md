# utilnet

Trace utility networks from projected GIS coordinates with a Rust core and a typed Python API.
Install with CPython 3.11 or newer.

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

Use projected coordinates in metres. Call `net.check(limit=10)` for the highest-priority
questions or `net.connections(limit=20)` for the first 20 pairs in ID order.

[Python examples](https://hupe1980.github.io/utilnet/docs/python/) ·
[Historical records](https://hupe1980.github.io/utilnet/docs/records/) ·
[Source](https://github.com/hupe1980/utilnet)
