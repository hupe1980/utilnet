from importlib.metadata import version

import pytest

import utilnet
from utilnet import Conflict, Edit, Element, Error, MemoryStore, Network


def test_trace() -> None:
    assert version("utilnet") == utilnet.__version__
    n = Network()
    n.add(Element.point("S", "source", "station", (0, 0)))
    n.add(Element.line("L", "cable", [(1, 0), (20, 0)]))
    n.add(Element.point("H", "consumer", "house", (20, 0), weight=4))
    assert n.path_to_source("H") is None
    assert n.check()[0].message
    n.set_reach({"station": 2})
    assert not n.check()
    assert n.feeders()[0].complete
    assert n.path_to_source("H") == ["H", "L", "S"]
    hops = n.path_to_source_with_basis("H")
    assert hops and all(h.basis == "inferred" and h.by is None for h in hops)
    assert [(h.evidence, h.metres) for h in hops] == [("touch", None), ("near-object", 1)]
    assert n.elements_behind("L") == ["H", "L"]
    assert n.consumers_behind("L") == ["H"]
    assert n.count_behind("L") == 4
    assert n.schematic(["L"])["H"] == (20, 0)
    n.link("H", "S", by="field")
    hop = n.basis("S", "H")
    assert hop and hop.by == "field"
    with pytest.raises(Error):
        n.sources_of("unknown")


def test_line_evidence() -> None:
    n = Network()
    n.add(Element.line("main", "cable", [(0, 0), (12, 0)]))
    n.add(Element.line("branch", "cable", [(8, 1), (8, 10)]))
    n.add(Element.point("J", "device", "joint", (4, 0)))
    n.set_reach(lines=2, through=["joint"])
    on = n.basis("main", "J")
    near = n.basis("branch", "main")
    assert on and (on.basis, on.evidence, on.metres) == ("inferred", "on-line", None)
    assert near and (near.basis, near.evidence, near.metres) == ("inferred", "near-line", 1)


def test_record() -> None:
    s = MemoryStore()
    a = Element.point("A", "source", "s", (0, 0))
    b = Element.point("B", "consumer", "c", (10, 0))
    v = s.apply([Edit.put(a), Edit.put(b), Edit.link("B", "A")], effective_day=1, base=0)
    assert len(s.at(0)) == 0
    s.apply([Edit.remove("A")], 2, v)
    assert s.at(2, known=v).sources_of("B") == ["A"]
    assert s.at(2).sources_of("B") == []
    with pytest.raises(Conflict) as exc:
        s.apply([Edit.put(a)], 3, v)
    assert exc.value.ids == ["A"]
    assert s.head == 2


def test_survey_and_placement() -> None:
    net = Network()
    net.add(Element.point("S", "source", "station", (0, 0)))
    line = Element.line("L", "cable", [(1, 0), (12, 0)], length=15).with_feeder("west")
    assert line.feeder == "west" and line.length == 15
    net.add(line)
    net.add(Element.container("D", "duct", line.points))
    net.place("L", "D")
    assert net.ids() == ["D", "L", "S"]
    assert net.within("L") == ["D"] and net.contents("D") == ["L"]
    start, end = net.survey(2)
    assert start.end == "start" and start.nearest[0].metres == 1
    assert start.nearest[0].id == "S" and not end.nearest
    assert not net.connections()
    with pytest.raises(Error):
        net.add(line)


def test_typed_review() -> None:
    net = Network()
    net.add(Element.line("L:1", "line", [(0, 0), (10, 0)], length=2))
    for index in reversed(range(9)):
        net.add(Element.point(f"K{index}", "consumer", "x", (11, 0), weight=2**32 - 1))
    net.set_reach({"x": 2})
    questions = {q.key: q for q in net.check()}
    assert questions["loose-end"].end == "start"
    assert questions["no-source"].end is None
    short = questions["shorter-than-ends"]
    assert (short.recorded, short.ends) == (2, 10)
    offset = next(i for i, row in enumerate(net.check()) if row.key == "several-candidates")
    (q,) = net.check(1, offset=offset)
    assert q.end == "end" and q.reason == "multiple-targets" and q.total == 9
    assert q.consumers == 8 * (2**32 - 1)
    assert not q.impact_complete and "8 von 9" in q.render("de") and "8 of 9" in q.message
    assert [(h.id, h.near, h.metres) for h in q.candidates] == [
        (f"K{k}", "point", 1.0) for k in range(8)
    ]
    n = Network()
    for k in ("a", "b"):
        n.add(Element.point(k, "source", "station", (0, 0)))
        n.add(Element.point(k + "\n", "device", "joint", (1, 0)).with_feeder(k))
        n.link(k, k + "\n")
    n.link("a\n", "b\n")
    questions.update({q.key: q for q in n.check()})
    assert questions["mixed-feeders"].labels == [("a", 1), ("b", 1)]
    assert questions["several-sources"].elements == ["a", "b"]
    assert len(questions) == 6
    for question in questions.values():
        assert question.message == question.render("en") != question.render("de")
        assert "\n" not in question.render("de")
        assert question.id.split(":")[0] == question.key


def test_revisit_evidence() -> None:
    net = Network()
    net.add(Element.line("L", "line", [(0, 0), (10, 0)]))
    for i in reversed(range(9)):
        net.add(Element.point(str(i), "device", "cabinet", (11, 0)))
    net.set_reach({"cabinet": 2})
    saved = next(q for q in net.check() if q.key == "several-candidates")
    net.accept(saved.id)
    assert net.review(saved) == "incomplete"
    net.separate("L", "8")
    assert net.review(saved) == "changed"
    assert net.accepted() == [saved.id]
    assert net.reopen(saved.id)
    current = next(q for q in net.check() if q.id == saved.id)
    assert net.review(current) == "unchanged"
    for i in range(1, 8):
        net.separate("L", str(i))
    assert net.review(current) == "absent"
    [hop] = net.neighbours("L")
    assert (hop.origin, hop.target, hop.evidence, hop.metres) == ("L", "0", "near-object", 1)
    net.link("0", "L", by="survey")
    [hop] = net.neighbours("L")
    assert (hop.basis, hop.evidence, hop.by) == ("recorded", None, "survey")
    with pytest.raises(Error):
        net.neighbours("missing")


def test_review_limit() -> None:
    net = Network()
    for name in ("b", "c", "a"):
        net.add(Element.point(name, "consumer", "house", (0, 0)))
    assert not net.check(limit=0)
    assert [q.id for q in net.check(limit=2)] == ["no-source:a", "no-source:b"]
    net.accept("no-source:a")
    assert [q.id for q in net.check(limit=1)] == ["no-source:b"]
    assert len(net.check(limit=None)) == 2
    with pytest.raises(OverflowError):
        net.check(limit=-1)
    assert [q.id for q in net.check(offset=1)] == ["no-source:c"]
    assert not net.check(1, offset=20)
    with pytest.raises(OverflowError):
        net.check(offset=-1)


def test_score() -> None:
    net = Network()
    net.add(Element.line("L", "line", [(0, 0), (10, 0)]))
    net.add(Element.point("secret", "device", "joint", (11, 0)))
    labels = [("L", "secret"), ("secret", "L")]
    before = net.score(labels, [], ends=[("L", "end")])
    assert (before.missed, before.loose, before.precision, before.judged) == (1, 1, None, None)
    net.set_reach({"joint": 2})
    score = net.score(labels, [], ends=[("L", "end")])
    assert isinstance(score, utilnet.InferenceScore)
    assert (score.tp, score.fp, score.precision, score.recall, score.loose) == (1, 0, 1, 1, 0)
    assert net.score([], labels).fp == 1
    assert net.score([], []).unknown == 1
    with pytest.raises(Error, match="contradictory") as exc:
        net.score(labels, labels)
    assert "secret" not in repr(exc.value) + repr(score)
    with pytest.raises(Error, match="start or end"):
        net.score([], [], ends=[("L", "invalid")])  # type: ignore[list-item]
    net.separate("L", "secret")
    with pytest.raises(Error, match="before accepting"):
        net.score(labels, [])


def test_connection_windows() -> None:
    n = Network()
    assert n.connection_count() == 0 and n.connections() == []
    for i, name in enumerate(["Z", "C", "A", "B"]):
        n.add(Element.point(name, "device", "joint", (i, 0)))
    for name in ["C", "B", "A"]:
        n.link("Z", name, by=name)
    assert n.connection_count() == 3
    page = n.connections(limit=2) + n.connections(offset=2)
    assert [(h.origin, h.target, h.by) for h in page] == [(x, "Z", x) for x in "ABC"]
    assert n.connections(limit=0) == []
    assert n.connections(offset=2**31 - 1) == []
    assert len(n.connections(offset=1, limit=2**31 - 1)) == 2
    with pytest.raises(OverflowError):
        n.connections(offset=-1)
    with pytest.raises(OverflowError):
        n.connections(limit=-1)
    n.separate("Z", "C")
    assert n.connection_count() == 2
    assert [h.origin for h in n.connections()] == ["A", "B"]
