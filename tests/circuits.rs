//! Circuit continuity and review on invented networks.
use utilnet::{Coord, Element, Error, Network, QuestionKind, Reach, Role};

fn point(id: &str, role: Role) -> Element {
    Element::point(id, role, "terminal", Coord::new(0., 0.)).recorded_only()
}

#[test]
fn isolated_circuits() -> Result<(), Error> {
    let mut net = Network::new();
    let line =
        |id: &str| Element::line(id, "strand", vec![Coord::new(0., 0.), Coord::new(10., 0.)]).recorded_only();
    net.add(Element::container("bundle", "cable", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
    net.add(Element::point("closure", Role::Container, "closure", Coord::new(0., 0.)))?;
    for (port, fibre, splice, out, home) in [("P1", "F1", "X1", "G1", "H1"), ("P2", "F2", "X2", "G2", "H2")] {
        net.add(point(port, Role::Source))?;
        net.add(line(fibre))?;
        net.add(point(splice, Role::Device))?;
        net.add(line(out))?;
        net.add(point(home, Role::Consumer))?;
        net.place(fibre, "bundle")?;
        net.place(splice, "closure")?;
        net.link(port, fibre)?;
        net.link_by(fibre, splice, "plan")?;
        net.link(splice, out)?;
        net.link(out, home)?;
    }
    net.set_reach(Reach::new().sites(10.).lines(10.).through("terminal"));
    assert_eq!(net.path("P1", "H1")?.unwrap(), ["P1", "F1", "X1", "G1", "H1"]);
    assert_eq!(net.path("P1", "H2")?, None);
    assert_eq!(net.sources_of("H2")?, ["P2"]);
    assert_eq!(net.contents("closure")?, ["X1", "X2"]);
    assert_eq!(net.contents("bundle")?, ["F1", "F2"]);
    assert!(matches!(net.place("bundle", "F1"), Err(Error::PlacementCycle(..))));
    assert!(net.survey(10.).is_empty());
    assert!(net.loops().is_empty());
    assert!(net.sites().is_empty());
    assert!(net.check().is_empty());
    let score = net.score(&[("P1", "H2")], &[], &[("F1", utilnet::LineEnd::Start)]).unwrap();
    assert_eq!(score.excluded, 2);
    assert_eq!(score.ends, 0);
    net.set_open("X1", true)?;
    assert_eq!(net.path("P1", "H1")?, None);
    assert_eq!(net.path("X1", "H1")?.unwrap(), ["X1", "G1", "H1"]);
    assert_eq!(net.sources_of("H2")?, ["P2"]);
    Ok(())
}

#[test]
fn ring_review_and_route() -> Result<(), Error> {
    for order in [["S", "B", "T", "A"], ["A", "T", "B", "S"]] {
        let mut net = Network::new();
        for id in order {
            net.add(point(id, if matches!(id, "S" | "T") { Role::Source } else { Role::Device }))?;
        }
        for (a, b) in [("S", "B"), ("T", "B"), ("S", "A"), ("T", "A")] {
            net.link(a, b)?;
        }
        assert_eq!(net.path("S", "T")?.unwrap(), ["S", "A", "T"]);
        let q = net.check().into_iter().find(|q| q.kind == QuestionKind::SourceLoop).unwrap();
        assert_eq!(q.elements, ["A", "S", "B", "T"]);
        assert_eq!(q.id, "source-loop:1:A:1:S:1:B:1:T");
        net.accept(&q.id)?;
        assert!(net.check().iter().all(|other| other.id != q.id));
        net.set_open("A", true)?;
        assert_eq!(net.path("S", "T")?.unwrap(), ["S", "B", "T"]);
        assert_eq!(net.bypassed_open_points(), ["A"]);
        assert!(net.loops().is_empty());
        net.set_open("B", true)?;
        assert!(net.path("S", "T")?.is_none());
        assert_eq!(net.path("A", "A")?.unwrap(), ["A"]);
        assert!(net.path_with_basis("A", "A")?.unwrap().is_empty());
        assert!(matches!(net.path("A", "?"), Err(Error::UnknownId(_))));
    }
    Ok(())
}

#[test]
fn route_uses_pieces() -> Result<(), Error> {
    let mut net = Network::new();
    for (id, x) in [("a", 0.), ("b", 5.), ("c", 10.)] {
        net.add(Element::point(id, Role::Device, "tap", Coord::new(x, 0.)))?;
    }
    net.add(Element::line("L", "pipe", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
    net.set_reach(Reach::new().through("tap"));
    assert_eq!(net.path("a", "c")?.unwrap(), ["a", "L", "b", "L", "c"]);
    assert_eq!(net.path("L", "c")?.unwrap(), ["L", "c"]);
    let hops = net.path_with_basis("c", "a")?.unwrap();
    assert_eq!(hops.len(), 4);
    for hop in hops {
        assert_eq!(net.basis(hop.from, hop.to)?, Some(hop.basis));
    }
    Ok(())
}

#[test]
fn deep_route() -> Result<(), Error> {
    let mut net = Network::new();
    for i in 0..20000 {
        let id = i.to_string();
        net.add(point(&id, Role::Device))?;
        if i > 0 {
            net.link(&(i - 1).to_string(), &id)?;
        }
    }
    assert_eq!(net.path("0", "19999")?.unwrap().len(), 20000);
    assert!(net.loops().is_empty());
    Ok(())
}

/// Compare all endpoint pairs with independent all-pairs distances. Only closed
/// vertices may be intermediates. Include disconnected and entirely open graphs.
#[test]
fn routes_and_bypasses_match_all_pairs_distances() -> Result<(), Error> {
    let ids = ["a", "b", "c", "d"];
    let edges = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    for mask in 0..64 {
        for open in 0..16 {
            let mut net = Network::new();
            let mut dist = [[99; 4]; 4];
            for (i, id) in ids.iter().enumerate() {
                net.add(point(id, Role::Device).with_open(open & (1 << i) != 0))?;
                dist[i][i] = 0;
            }
            for (k, &(a, b)) in edges.iter().enumerate() {
                if mask & (1 << k) != 0 {
                    net.link(ids[a], ids[b])?;
                    dist[a][b] = 1;
                    dist[b][a] = 1;
                }
            }
            for k in 0..4 {
                if open & (1 << k) != 0 {
                    continue;
                }
                for a in 0..4 {
                    for b in 0..4 {
                        dist[a][b] = dist[a][b].min(dist[a][k] + dist[k][b]);
                    }
                }
            }
            let mut bypassed = Vec::new();
            for (a, id) in ids.iter().enumerate() {
                for (b, target) in ids.iter().enumerate() {
                    let got = net.path(id, target)?;
                    assert_eq!(got.as_ref().map(|p| p.len() - 1), (dist[a][b] < 99).then_some(dist[a][b]));
                    if let Some(path) = got {
                        assert_eq!(path[0], *id);
                        assert_eq!(path.last(), Some(target));
                        for pair in path.windows(2) {
                            assert!(net.basis(pair[0], pair[1])?.is_some());
                        }
                    }
                }
                if open & (1 << a) != 0
                    && edges.iter().any(|&(i, j)| {
                        open & ((1 << i) | (1 << j)) == 0
                            && dist[a][i] == 1
                            && dist[a][j] == 1
                            && dist[i][j] < 99
                    })
                {
                    bypassed.push(*id);
                }
            }
            assert_eq!(net.bypassed_open_points(), bypassed);
        }
    }
    Ok(())
}
