+++
title = "Glossary"
description = "Definitions of reach, connection evidence, feeders, open points, dominators and other utility network terms."
weight = 70

[extra]
search_title = "Utility network glossary"

[[extra.terms]]
term = "Accepted question"
also = "exception, allowed error"
text = "A finding marked as reviewed. `check` hides it until you call `reopen`. Save accepted IDs with `accepted()`."

[[extra.terms]]
term = "Answer"
text = "What settles a question: `link`, `separate`, `set_open` or `accept`. Answers refer to ids, so they can be saved and replayed after the next import."

[[extra.terms]]
term = "Basis"
also = "provenance"
text = "How a connection is known. A recorded link can carry attribution. An inferred link carries a field reference or geometric evidence."

[[extra.terms]]
term = "Candidate"
text = "A point or line that a line end could join by name or geometry. Ambiguity questions show up to eight candidates."

[[extra.terms]]
term = "Consumer"
also = "house connection, end user, service connection"
text = "An element that takes from the network. Tracing counts consumers, each by its weight."

[[extra.terms]]
term = "Consumers behind"
also = "downstream customers, affected customers"
text = "Customers who lose their last supply path when an element is cut. `consumers_behind` lists them and `count_behind` sums their weights."

[[extra.terms]]
term = "Consumers in doubt"
text = "What a question puts at stake: the end users, consumers counted by weight, of a part with no source or several, or behind elements that state another feeder. Questions are sorted by it."

[[extra.terms]]
term = "Container"
also = "duct, trench, casing"
text = "A passive point or line that holds members without joining them."

[[extra.terms]]
term = "Device"
also = "cabinet, switch, joint, distributor, valve"
text = "An element that joins or switches lines."

[[extra.terms]]
term = "Dominator"
text = "An element every way from every source to another element passes through. The consumers an element dominates are the consumers behind it."

[[extra.terms]]
term = "Element"
also = "feature, asset"
text = "A source, device, consumer, line or container, with the id of the source data."

[[extra.terms]]
term = "Evidence"
text = "An inferred connection can cite a named field (`named`) or geometry. The geometric values are `touch`, `on-line`, `near-object` and `near-line`. The two proximity types include a distance in metres."

[[extra.terms]]
term = "Feeder"
also = "subnetwork, Abgang, circuit"
text = "What hangs together behind its sources up to the open points. Complete when fed and no open question touches it."

[[extra.terms]]
term = "Kind"
also = "asset type, feature class"
text = "The source's own word for an element, such as `station` or `NAYY 4x150`. Reach is set per kind."

[[extra.terms]]
term = "Loop"
also = "ring, cycle"
text = "One independent closed route in the cycle basis. A bypassed open point has two sides that remain connected via another route."

[[extra.terms]]
term = "Loose end"
also = "dangle"
text = "A line end that joins nothing. Often a plain end of a cable; the question is whether something belongs there."

[[extra.terms]]
term = "Named reference"
text = "A source field that identifies a point at a line end. One eligible target wins over geometry. Use `named_targets` to inspect all matches."

[[extra.terms]]
term = "Open point"
also = "normally open point, open switch, closed valve"
text = "An element that blocks supply, such as an open switch or a closed valve. Tracing reaches the element and stops."

[[extra.terms]]
term = "Part"
also = "connected component, island"
text = "What hangs together through closed elements. A part with no source, or several without an open point between them, is a question."

[[extra.terms]]
term = "Question"
also = "error feature, issue"
text = "Something the data leave open, with a stable id built from your ids, the elements concerned and the consumers in doubt."

[[extra.terms]]
term = "Reach"
also = "snapping tolerance, network tolerance"
text = "The distance a line end may fall short of an object, set per kind. Use `set_reach` to configure gaps, sites and points on lines. By default only touch applies."

[[extra.terms]]
term = "Recorded connection"
also = "explicit connectivity, association"
text = "An explicit link from source data or a reviewer. Use `link_by` to include attribution. Recorded links take priority over names and geometry."

[[extra.terms]]
term = "Separation"
text = "A pair excluded from inference by `separate`. An explicit `link` reverses the decision. Save excluded pairs with `separations()`."

[[extra.terms]]
term = "Site"
also = "assembly, coincident points"
text = "Points drawn within a few millimetres of each other, such as PoP and OLT. With `Reach::sites(metres)`, points within that distance, one after another, are one site, and a line end reaching one joins each, up to eight. The sources of one site are one feed. `sites()` lists them."

[[extra.terms]]
term = "Survey"
also = "gap analysis, snapping-distance study"
text = "For every line end, the nearest point of each kind, the nearest other line end and the nearest other line, with distances. Measured before reach is set; joins nothing."

[[extra.terms]]
term = "Snapshot"
text = "The network on a field day using the edits known at a given record version. Read it with `store.at(day, version)`."

[[extra.terms]]
term = "Source"
also = "substation, point of presence, subnetwork controller"
text = "An element that feeds the network. Tracing starts at sources."

[[extra.terms]]
term = "Stated feeder"
also = "subnetwork name"
text = "The feeder the source data say an element belongs to, given with `with_feeder`. Compared with the feeder utilnet finds."

[[extra.terms]]
term = "Through"
also = "midspan connectivity, pass-through"
text = "A kind of point lines are drawn through instead of ending at, such as a joint closure. With `Reach::through`, such a point on a line joins it; the line stays one element, and tracing reads it as its pieces between such points."

[[extra.terms]]
term = "Touch"
also = "coincident ends"
text = "A line end within 1 mm of a point or another line end."

[[extra.terms]]
term = "Weight"
also = "households, units, end users"
text = "How many end users a consumer stands for, set with `with_weight`: six flats behind one house connection count six. 1 unless set."
+++

For the ideas behind the terms, read [How it works](@/docs/how-it-works.md).
