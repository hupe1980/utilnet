# utilnet

Trace utility networks from projected GIS coordinates with a Rust core and a typed Python API.
Install with CPython 3.11 or newer.

```sh
python -m pip install "utilnet>=0.7,<0.8"
```

```python
from utilnet import Element, Network

net = Network()
net.add(Element.point("S", "source", "station", (0, 0)))
net.add(Element.line("L", "cable", [(0, 0), (12, 0)]))
assert net.path_to_source("L") == ["L", "S"]
```

Use projected coordinates in metres and lowercase role names. Call
`net.path_to_source_with_basis("L")` for the evidence behind each hop.
Use `net.check(limit=10)` to review the highest-priority questions.

[Python examples](https://hupe1980.github.io/utilnet/docs/python/) ·
[Historical records](https://hupe1980.github.io/utilnet/docs/records/) ·
[Source](https://github.com/hupe1980/utilnet)
