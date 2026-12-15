+++
title = "utilnet"
template = "index.html"

[[extra.stats]]
value = "5"
label = "roles shared across utility sectors"

[[extra.stats]]
value = "484,001"
label = "elements in the street benchmark"

[[extra.stats]]
value = "2"
label = "time dimensions for network history"

[[extra.stats]]
value = "0"
label = "required dependencies in the Rust core"

[[extra.faq]]
q = "What is utilnet?"
a = "utilnet is a Rust library with typed Python bindings for utility network topology. It connects GIS features, checks connectivity and traces electricity, fibre, gas, water and heating networks."

[[extra.faq]]
q = "How do I load GIS data?"
a = "Read the file in your GIS tool, project coordinates into metres and add points and lines with stable IDs. Use link for connections recorded in the source data."

[[extra.faq]]
q = "How do I choose a snapping distance?"
a = "Start with touch only (1 mm). Use survey to measure gaps, then set a separate reach in metres for each object kind. Check the result against known connections."

[[extra.faq]]
q = "How does utilnet handle ambiguous connections?"
a = "When two separate cabinets qualify at the same priority, utilnet asks for review even if one is closer. Compare the candidate IDs and distances before recording a link."

[[extra.faq]]
q = "How do I tell recorded and inferred connections apart?"
a = "Read the basis field. Recorded links can name the recorder. Inferred links cite a field reference or geometry, including the gap for nearby features."

[[extra.faq]]
q = "How do I find the shortest path between two elements?"
a = "Use path(a, b) for the fewest steps or path_with_basis(a, b) for the evidence behind each step. An unreachable target returns None."

[[extra.faq]]
q = "How do I find closed rings and bypassed switches?"
a = "Use loops() for one route per independent cycle. Use bypassed_open_points() to find open elements whose sides remain connected by another route."

[[extra.faq]]
q = "Which customers lose supply if a cable is cut?"
a = "Use consumers_behind for customers, count_behind for their combined weight and elements_behind for every element that loses supply. Customers with an alternative supply path stay out of the result."

[[extra.faq]]
q = "Can I trace the network before a correction?"
a = "Use store.at(day, version) to rebuild the network as known at that revision. Restore the same reach and separations before comparing paths."

[[extra.faq]]
q = "How do I save a network without turning inferred connections into recorded links?"
a = "Apply net.record_edits() to an empty store. It exports elements, named candidates and recorded pairs. Geometry is evaluated again when you trace."

[[extra.faq]]
q = "Does utilnet calculate power flow?"
a = "No. It identifies sources, connected elements and open points in each feeder. A solver needs additional electrical data."
+++
