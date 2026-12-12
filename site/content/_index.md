+++
title = "utilnet"
template = "index.html"

[[extra.stats]]
value = "0"
label = "guesses: several candidates or none is a question with a stable id"

[[extra.stats]]
value = "480,000"
label = "elements connected and checked in under a second on a laptop"

[[extra.stats]]
value = "1"
label = "model for electricity, fibre, gas, water and heat"

[[extra.stats]]
value = "0"
label = "required dependencies. No I/O, builds for WebAssembly"

[[extra.faq]]
q = "What is utilnet?"
a = "A Rust library that holds a utility network as a graph: sources, devices, consumers, lines and the ducts and trenches they lie in. It infers which line ends are joined from the drawing, records how each connection is known, lists what it cannot settle as questions, and traces sources, paths, the consumers behind an element and feeders."

[[extra.faq]]
q = "Why not a single snapping tolerance?"
a = "A cable is drawn ending at the wall of a station, a metre from its point, and at a house exactly on it. One tolerance large enough for the station joins the wrong house. utilnet takes a reach per kind of object, and joins only when exactly one candidate is within it."

[[extra.faq]]
q = "How do I choose the reach for an export?"
a = "Measure first: net.survey(5.0) lists, for every line end, the nearest point of each kind, the nearest other line end and the nearest other line, with distances. Bin the distances per kind and set each reach just past where most ends stop, such as 2 m for stations and 0.5 m for cabinets. The survey joins nothing and costs about half a second for 480,000 elements."

[[extra.faq]]
q = "Which sectors does utilnet support?"
a = "Electricity, fibre, gas, water and district heating, with one model. Each element has a role (source, device, consumer, line, container) and a kind in your own words, such as station, splice closure or valve. Sector rules such as cable types or pressure levels run on top, in your code."

[[extra.faq]]
q = "What happens when a line end could join two things?"
a = "Nothing is joined at that end. It becomes a several-candidates question such as several-candidates:C17:end, listing up to eight candidates nearest first. The id stays the same however the data are ordered, so an answer can refer to it."

[[extra.faq]]
q = "Which question should I answer first?"
a = "The first one check() returns. Questions are sorted by the end users they leave in doubt, most first, then by id. A consumer counts by its weight, so a house connection with six flats counts six."

[[extra.faq]]
q = "How do I answer a question so that it does not come back?"
a = "Link what is joined, separate what is not, set the normally open switch open, or accept the question as it is, like an exception in a geodatabase topology. The next check reflects the answer at once. Answers refer to ids from your data: save them and replay them after the next import."

[[extra.faq]]
q = "My export draws PoP and OLT, or a transformer and its switchgear, a few millimetres apart. What happens?"
a = "By default a cable ending there is a several-candidates question, because points stacked by mistake look the same. Switch on sites with Reach::sites(0.01): points within a centimetre of each other are one site, a cable that reaches one of them by touch or within reach joins each, and tracing passes through the site. Several sources at one site, such as a PoP and its handover point, are one feed: no several-sources question, and the homes behind the site count behind each of them. net.sites() lists the sites for a map."

[[extra.faq]]
q = "Cables are drawn through joints instead of ending there. Can utilnet join them?"
a = "Yes. Reach::through(\"joint\") joins every joint lying on a line to that line, with the evidence OnLine. The line keeps your id; tracing reads it as its pieces between the joints, so a home's path names every joint it passes and each joint carries the homes behind it."

[[extra.faq]]
q = "How do I list the splice closures a home's fibre passes?"
a = "Set Reach::through(\"closure\") and ask path_to_source(home). A cable drawn through closures is traced as its pieces between them, so the path names each closure in order, such as [H, C, M, C, PoP], and consumers_behind(closure) lists the homes that lose service without it."

[[extra.faq]]
q = "Can I see who recorded a connection?"
a = "Yes. link_by(a, b, \"answer:ana\") records it with who or what stated it, and connections() returns it with the basis Recorded { by }."

[[extra.faq]]
q = "What is a feeder here?"
a = "What hangs together behind its sources up to the open points: in electricity a feeder or Abgang, in the ArcGIS Utility Network a subnetwork. feeders() lists each with its sources, elements in order from the source, the open points that bound it and the questions that touch it. A complete feeder is fed and has no open question."

[[extra.faq]]
q = "Can I check the feeder names my GIS states?"
a = "Yes. Give an element the feeder its data state with with_feeder. When the elements of one feeder state different names, check() asks a mixed-feeders question naming the elements against the majority, like the ArcGIS Utility Network's inconsistent subnetwork name error."

[[extra.faq]]
q = "How does utilnet compare with the ArcGIS Utility Network?"
a = "The ArcGIS Utility Network is a GIS platform with editing, versions and services. utilnet is a library: a model, inference, checks and tracing for a pipeline, a pre-import check, a browser tool or a research script. Where ArcGIS uses one network tolerance, utilnet sets a reach per kind of object; its feeders correspond to subnetworks, sources to subnetwork controllers, and questions to error features."

[[extra.faq]]
q = "How large a network can it handle?"
a = "484,001 elements are connected and checked in about 0.7 seconds on a laptop, and the end users behind every element are counted in a twentieth of a second. One line across the whole coordinate range, a line of a million vertices, thousands of stacked points or a NaN reach cost no more than their size."

[[extra.faq]]
q = "Does it run in the browser?"
a = "Yes. utilnet has no required dependency and does no I/O, so it builds for WebAssembly (wasm32-unknown-unknown) as well as for servers and the command line."

[[extra.faq]]
q = "Does utilnet read shapefiles, GeoPackage or CSV?"
a = "No. It does no I/O. Read your data with the crate of your choice, convert coordinates to metres in a projected system, and add the elements."

[[extra.faq]]
q = "Does it compute power flow?"
a = "No. It hands complete feeders to a power-flow tool: the elements in order from the source, bounded by open points."
+++
