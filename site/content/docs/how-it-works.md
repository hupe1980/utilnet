+++
title = "How it works"
description = "Understand the five element roles, open switches, feeder boundaries and the paths that supply each customer."
weight = 15

[extra]
search_title = "How utility network topology works"
+++

## From geometry to a graph

A cable may end at a station wall a metre from the station point. A service line may
stop exactly at a house. Give stations a reach of two metres and keep houses at
the default touch distance. A single tolerance could join the wrong house.

Recorded connections take priority over named references, which take priority over geometry. For inferred connections, utilnet keeps the
evidence and flags unresolved line ends. Enable [sites and through points](@/docs/connections.md)
when the drawing represents equipment that way.

## One model for every sector

Electricity, fibre, gas, water and district heating share one shape. Each element has a **role**, which decides how
tracing treats it, and a **kind** in the source's own words, which decides its reach.

| Role | Does | Electricity | Fibre | Gas, water, heat |
|---|---|---|---|---|
| `Source` | feeds the network | substation | point of presence | station, plant |
| `Device` | joins or switches lines | cabinet, switch, fuse | distributor, splice | valve, substation |
| `Consumer` | takes from it | house connection | end user | service connection |
| `Line` | carries between them | cable | fibre, cable | pipe |
| `Container` | holds members, never joins | trench | duct, splice closure | trench, casing |

Rules of a sector (cable types, fibre counts, pressure levels) run on top of the model, in your code. Nothing in the
crate knows them.

## Connection and place

A connection says what is joined: a cable to a cabinet. A placement locates a member, such as a splice in a closure or a line in a duct.
They are kept apart. Two cables in one trench lie side by side and are not joined; a fibre and a power cable can share
a duct. See [Connections and evidence](@/docs/connections.md).

## Open points, parts and feeders

An **open point** stops a trace. A switch may receive supply from either side.

A **part** connects elements through closed paths. A missing source or multiple
supply locations raise a question. Sources at one site count as one location.

A **feeder** groups connected elements up to the open points. A complete feeder has
a supply and no unresolved questions. Supply the equipment data separately for
power-flow calculations.

## Consumers behind an element

"Which homes lose supply if this cable fails?" In a radial network that is the subtree below the cable. In a network
with rings, a home still fed another way is not lost. utilnet answers it exactly in any graph: a consumer is behind an
element when every way from every source to the consumer passes through it. In graph terms, the element
**dominates** the consumer. One dominator tree over all sources answers the question for every element at once.

## Review priorities

[`check()`](@/docs/questions.md) ranks questions by estimated consumer weight,
then by ID. A high count helps prioritize investigation. It cannot predict how many
customers a particular answer will resolve. [Review saved answers](@/docs/answers.md)
after importing a new drawing.
