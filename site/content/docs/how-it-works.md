+++
title = "How it works"
description = "The model behind utilnet: why GIS exports lose connectivity, five roles for every sector, connections with evidence, open points, parts, feeders and the consumers behind an element."
weight = 15

[extra]
search_title = "How utility network connectivity is inferred from GIS drawings"
+++

## The problem: drawings without connections

A utility network is a graph: a station feeds a cable, the cable ends in a cabinet, the cabinet feeds a house. A GIS
stores it as geometry: points and lines with attributes. Which line ends where is often only *drawn*, not recorded.
Exports to shapefiles, GeoPackage or CSV lose what topology the source system kept.

The usual repair is snapping: join every end to whatever lies within one tolerance. That fails both ways. A
tolerance large enough for a cable that stops at a station's wall joins a service cable to the wrong house; one small
enough for houses misses the station. The wrong joins look like the right ones, and every trace built on them
inherits the error silently.

utilnet makes three choices instead:

1. **A reach per kind of object**, set by whoever knows the export: 2 m for stations, touch for houses.
2. **Exactly one candidate, or a question.** Two cabinets in reach, two stacked points, an end that reaches nothing:
   nothing is joined, and a question with a stable id says so. Where the drawing does say it (several pieces of
   equipment at one site, a cable drawn through a joint), you switch it on and every candidate is joined.
3. **Every connection keeps its evidence:** recorded (and by whom), touch, on the line, near an object or near a line,
   with the distance.

## One model for every sector

Electricity, fibre, gas, water and district heating share one shape. Each element has a **role**, which decides how
tracing treats it, and a **kind** in the source's own words, which decides its reach.

| Role | Does | Electricity | Fibre | Gas, water, heat |
|---|---|---|---|---|
| `Source` | feeds the network | substation | point of presence | station, plant |
| `Device` | joins or switches lines | cabinet, switch, fuse | distributor, splice closure | valve, substation |
| `Consumer` | takes from it | house connection | end user | service connection |
| `Line` | carries between them | cable | fibre cable | pipe |
| `Container` | holds lines, never joins | trench | duct, trench | trench, casing |

Rules of a sector (cable types, fibre counts, pressure levels) run on top of the model, in your code. Nothing in the
crate knows them.

## Connection and place

A connection says what is joined: a cable to a cabinet. A placement says where a line lies: in a duct, in a trench.
They are kept apart. Two cables in one trench lie side by side and are not joined; a fibre and a power cable can share
a duct. See [Connections and evidence](@/docs/connections.md).

## Open points, parts and feeders

An **open point** is a switch, fuse or valve that is open. It separates the network: tracing reaches it and stops.
A switch that is open is still fed from both sides.

A **part** is what hangs together through closed elements. A part with no source cannot be supplied; a part fed from
several places with no open point between them is a meshed or mis-joined network. Both are questions. Sources at one
site count as one place.

A **feeder** is what hangs together behind its sources up to the open points: what an electricity operator calls a
feeder or *Abgang*, and the ArcGIS Utility Network a *subnetwork*. utilnet lists every feeder with its sources, its
elements in order from the source, the open points that bound it and the questions that touch it. A feeder that is
fed (one source, the sources of one site, or several accepted as meshed) and has no open question is **complete**: ready
for a power-flow calculation.

## Consumers behind an element

"Which homes lose supply if this cable fails?" In a radial network that is the subtree below the cable. In a network
with rings, a home still fed another way is not lost. utilnet answers it exactly in any graph: a consumer is behind an
element when every way from every source to the consumer passes through it. In graph terms, the element
**dominates** the consumer. One dominator tree over all sources answers the question for every element at once.

## Questions, ordered by what they put in doubt

Every question carries the number of end users it leaves in doubt: the consumers, by weight, of a part with no source
or several, or those behind elements that state another feeder. `check()` returns the questions with the most first,
so the first answer settles the most homes. See [Questions](@/docs/questions.md). Answers are kept by id and replayed after the next
import: see [Answers](@/docs/answers.md).

## Where it fits

```text
your export ──▶ your reader ──▶ utilnet ──▶ questions for a person or an assistant
 (Shapefile,     (columns to      │
  GeoPackage,     roles, kinds,   ├──▶ traces for maps and reports
  CSV, API)       metres)         └──▶ complete feeders for power flow
```

utilnet does no I/O and no projection: read the data with the crate of your choice, convert coordinates to metres in a
projected system (such as ETRS89 / UTM), and add the elements with their own ids. It runs on a server, on the command
line and in the browser through WebAssembly.

## Compared with the ArcGIS Utility Network

| ArcGIS Utility Network | utilnet |
|---|---|
| a GIS platform with editing, versions and services | a library: a model, inference, checks and tracing |
| one network tolerance for the topology | a reach per kind of object |
| coincident and midspan connectivity | sites and kinds lines pass through, off unless set |
| subnetwork, subnetwork controller | feeder, source |
| inconsistent subnetwork names (error 001890) | `mixed-feeders` question |
| error features, dirty areas, validate topology | questions with stable ids, always current |

utilnet is not affiliated with Esri. It suits a pipeline, a check before import, a browser tool or a research script;
it does not replace a GIS.
