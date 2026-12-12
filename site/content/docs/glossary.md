+++
title = "Glossary"
description = "The terms of utilnet in one place, with the words other tools and sectors use for them: basis, reach, survey, part, feeder, open point, dominator, consumers in doubt."
weight = 70

[extra]
search_title = "Glossary of utility network terms: feeder, open point, reach, dominator"

[[extra.terms]]
term = "Accepted question"
also = "exception, allowed error"
text = "A question answered as right as it is: `check` no longer lists it until `reopen`. `accepted` lists the ids for saving."

[[extra.terms]]
term = "Answer"
text = "What settles a question: `link`, `separate`, `set_open` or `accept`. Answers refer to ids, so they can be saved and replayed after the next import."

[[extra.terms]]
term = "Basis"
also = "provenance"
text = "How a connection is known: `Recorded` in the source data or by an answer, with who recorded it, or `Inferred` with its `Evidence`."

[[extra.terms]]
term = "Candidate"
text = "Something a line end could join: a point within reach, or another line. Exactly one is joined; several are a question listing at most eight, nearest first."

[[extra.terms]]
term = "Consumer"
also = "house connection, end user, service connection"
text = "An element that takes from the network. Tracing counts consumers, each by its weight."

[[extra.terms]]
term = "Consumers behind"
also = "downstream customers, affected customers"
text = "The consumers that lose every source without an element. In a ring, none. `consumers_behind` lists them, `count_behind` counts them."

[[extra.terms]]
term = "Consumers in doubt"
text = "What a question puts at stake: the end users, consumers counted by weight, of a part with no source or several, or behind elements that state another feeder. Questions are sorted by it."

[[extra.terms]]
term = "Container"
also = "duct, trench, casing"
text = "An element that holds lines without joining them. Placement, not connection."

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
text = "Why an inferred connection was made: `Touch` (within 1 mm), `OnLine` (a point the line is drawn through), `NearObject` or `NearLine`, with the distance in metres."

[[extra.terms]]
term = "Feeder"
also = "subnetwork, Abgang, circuit"
text = "What hangs together behind its sources up to the open points. Complete when fed and no open question touches it."

[[extra.terms]]
term = "Kind"
also = "asset type, feature class"
text = "The source's own word for an element, such as `station` or `NAYY 4x150`. Reach is set per kind."

[[extra.terms]]
term = "Loose end"
also = "dangle"
text = "A line end that joins nothing. Often a plain end of a cable; the question is whether something belongs there."

[[extra.terms]]
term = "Open point"
also = "normally open point, open switch, closed valve"
text = "A switch, fuse or valve that is open. It separates the network: tracing reaches it and stops."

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
text = "How the network infers connections, set with `set_reach`: how far a line end may stop from what it joins, per kind of object, and whether sites and points on lines are joined. There is no default distance and no single tolerance."

[[extra.terms]]
term = "Recorded connection"
also = "explicit connectivity, association"
text = "A connection the source data or a reviewer state, added with `link` or `link_by` (with who recorded it). Never replaced by an inference."

[[extra.terms]]
term = "Separation"
text = "Two elements answered as not joined: the connection between them goes and is never inferred again. `separations` lists them for saving."

[[extra.terms]]
term = "Site"
also = "assembly, coincident points"
text = "Points drawn within a few millimetres of each other, such as PoP and OLT. With `Reach::sites(metres)`, points within that distance, one after another, are one site, and a line end reaching one joins each, up to eight. The sources of one site are one feed. `sites()` lists them."

[[extra.terms]]
term = "Survey"
also = "gap analysis, snapping-distance study"
text = "For every line end, the nearest point of each kind, the nearest other line end and the nearest other line, with distances. Measured before reach is set; joins nothing."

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
text = "Two ends within 1 mm (`TOUCH`): the precision of a drawing."

[[extra.terms]]
term = "Weight"
also = "households, units, end users"
text = "How many end users a consumer stands for, set with `with_weight`: six flats behind one house connection count six. 1 unless set."
+++

For the ideas behind the terms, read [How it works](@/docs/how-it-works.md).
