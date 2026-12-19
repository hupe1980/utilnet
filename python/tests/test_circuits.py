import pytest

from utilnet import Edit, Element, Error, MemoryStore, Network


def test_circuits() -> None:
    net = Network()
    for name in ("A", "B", "C"):
        net.add(Element.point(name, "source", "port", (0, 0)).recorded_only())
    net.place("A", "B")
    assert net.contents("B") == ["A"]
    a = net.element("A")
    assert a and a.is_recorded_only
    assert net.path("A", "B") is None
    net.link("A", "B")
    net.link("B", "C")
    net.link("C", "A")
    assert net.loops()[0].elements == ["A", "B", "C"]
    assert any(q.key == "source-loop" for q in net.check())
    net.set_open("B", True)
    assert not net.loops()
    assert net.bypassed_open_points() == ["B"]


def test_named_route() -> None:
    net = Network()
    net.add(Element.line("L", "line", [(0, 0), (10, 0)]))
    net.add(Element.point("P", "device", "cabinet", (15, 0)))
    net.name_end("L", "end", "P", "destination")
    assert net.path("L", "P") == ["L", "P"]
    hops = net.path_with_basis("L", "P")
    assert hops and (hops[0].evidence, hops[0].field, hops[0].metres) == (
        "named",
        "destination",
        None,
    )
    assert net.clear_names("L", "end") == 1
    assert net.path("L", "P") is None


def test_parallel_lines() -> None:
    net = Network()
    net.add(Element.line("A", "line", [(0, 0), (5, 1), (10, 0)]))
    net.add(Element.line("B", "line", [(10, 0), (5, -1), (0, 0)]))
    assert net.connection_count() == 1
    assert net.loops()[0].elements == ["A", "B"]
    net.set_open("A", True)
    assert net.bypassed_open_points() == ["A"]
    assert not net.loops()


def test_recorded_ends() -> None:
    net = Network()
    for name, y in (("A", 0), ("B", 10)):
        net.add(Element.line(name, "pipe", [(0, y), (5, y)]).recorded_only())
    net.link_ends("B", "A", [("end", "start"), ("start", "end")], by="survey")
    assert net.end_contacts("A", "B") == [("start", "end"), ("end", "start")]
    assert net.loops()[0].elements == ["A", "B"]
    assert net.connections()[0].by == "survey"
    net.link_ends("A", "B", (("end", "start"),))
    assert net.end_contacts("B", "A") == [("start", "end")]
    assert not net.loops()
    assert net.connections()[0].by is None
    net.separate("B", "A")
    assert not net.end_contacts("A", "B")


def test_oversized_ends() -> None:
    net = Network()
    # Decoding any entry would instead raise a tuple conversion error.
    with pytest.raises(Error, match="one or two"):
        net.link_ends("A", "B", range(1_000_000_000))  # type: ignore[arg-type]


def test_joint_history() -> None:
    store = MemoryStore()
    lines = [
        Edit.put(Element.line(id, "strand", [(0, y), (5, y)]).recorded_only())
        for id, y in (("A", 0), ("B", 10))
    ]
    store.apply(lines, 0, 0)
    store.apply([Edit.link_ends("B", "A", [("start", "end")], by="survey")], 10, 1)
    with pytest.raises(Error):
        store.apply([Edit.put(Element.point("A", "device", "cabinet", (0, 0)))], 5, 2)
    assert store.head == 2
    store.apply([Edit.unlink("A", "B"), Edit.link("A", "B", by="new")], 10, 2)
    old = store.at(10, 2)
    assert old.end_contacts("A", "B") == [("end", "start")]
    assert old.connections()[0].by == "survey"
    assert store.at(10).connections()[0].by == "new"
    assert not store.at(10).end_contacts("A", "B")
    with pytest.raises(Error, match="one or two"):
        Edit.link_ends("A", "B", range(1_000_000_000))  # type: ignore[arg-type]


def test_named_history() -> None:
    store = MemoryStore()
    first = store.apply(
        [
            Edit.put(Element.line("L", "line", [(0, 0), (10, 0)])),
            Edit.put(Element.point("B", "device", "cabinet", (15, 0))),
            Edit.name_end("L", "end", "B", "destination"),
        ],
        1,
        0,
    )
    store.apply([Edit.clear_names("L", "end")], 2, first)
    assert store.at(2).named_targets("L", "end") == []
    old = store.at(2, first)
    assert old.named_targets("L", "end") == [("B", "destination")]
    hops = old.path_with_basis("L", "B")
    assert hops and hops[0].field == "destination"


def test_record_export() -> None:
    net = Network()
    assert net.record_edits() == []
    net.add(Element.line("L", "line", [(0, 0), (10, 0)]))
    net.add(Element.point("B", "device", "cabinet", (15, 0)))
    net.add(Element.point("A", "source", "station", (0, 0)))
    net.name_end("L", "end", "B", "destination")
    net.link("L", "B", by="survey")
    edits = net.record_edits()
    net.clear_names("L", "end")
    store = MemoryStore()
    first = store.apply(edits, 0, 0)
    snapshot = store.at(0)
    assert snapshot.named_targets("L", "end") == [("B", "destination")]
    hop = snapshot.basis("L", "A")
    assert hop and hop.evidence == "touch"
    joint = snapshot.basis("L", "B")
    assert joint and joint.by == "survey"
    store.apply([Edit.unlink("L", "B")], 1, first)
    restored = store.at(1).basis("L", "B")
    assert restored and restored.field == "destination"


def test_isolation() -> None:
    net = Network()
    net.add(Element.line("P", "pipe", [(0, 0), (10, 0)]).recorded_only())
    assert net.isolation("P", []).outcome == "already-unfed"
    for src, valve in [("S", "A"), ("T", "B")]:
        net.add(Element.point(src, "source", "pump", (0, 0)).recorded_only())
        net.add(Element.point(valve, "device", "valve", (0, 0)).recorded_only())
        net.link(src, valve)
        net.link("P", valve)
    net.add(Element.point("H", "consumer", "home", (1, 0), weight=7))
    net.link("H", "P")
    preview = net.isolation("P", ["B", "A"])
    assert preview.outcome == "isolated"
    assert preview.boundary == ["A", "B"]
    assert preview.consumers == ["H"] and preview.weight == 7
    bypass = net.isolation("P", ["A"])
    assert bypass.outcome == "unblocked" and [h.target for h in bypass.path] == ["B", "T"]
    assert net.sources_of("H") == ["S", "T"]
    with pytest.raises(Error):
        net.isolation("P", ["S"])
