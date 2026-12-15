//! Two distinct joints can connect the same pair of lines.
use utilnet::{
    Basis, Coord, Element, Error, LineEnd,
    LineEnd::{End, Start},
    Network, Reach, Role,
};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}
fn arc(id: &str, y: f64, reverse: bool) -> Element {
    let mut points = vec![c(0., 0.), c(5., y), c(10., 0.)];
    if reverse {
        points.reverse();
    }
    Element::line(id, "cable", points)
}

#[test]
fn parallel_contacts() {
    for reverse in [false, true] {
        for order in [["A", "B"], ["B", "A"]] {
            let mut n = Network::new();
            for id in order {
                n.add(arc(id, if id == "A" { 1. } else { -1. }, id == "B" && reverse)).unwrap();
            }
            assert_eq!(n.connection_count(), 1);
            assert_eq!(n.loops().len(), 1);
            assert_eq!(n.loops()[0].elements, ["A", "B"]);
            n.set_open("A", true).unwrap();
            assert!(n.loops().is_empty());
            assert_eq!(n.bypassed_open_points(), ["A"]);
            n.set_open("A", false).unwrap();
            n.add(Element::line("spur", "cable", vec![c(-1., 0.), c(0., 0.)])).unwrap();
            assert_eq!(n.loops().len(), 1);
            assert_eq!(n.loops()[0].elements, ["A", "B"]);
            n.separate("A", "B").unwrap();
            assert!(n.loops().is_empty());
        }
    }
}

#[test]
fn crowded_contacts() {
    let mut n = Network::new();
    for i in 0..10 {
        n.add(arc(&i.to_string(), i as f64, i % 2 == 0)).unwrap();
        if i == 2 {
            assert_eq!(n.loops().len(), 2);
        }
    }
    assert_eq!(n.connection_count(), 0);
    assert!(n.loops().is_empty());
    assert_eq!(n.check().iter().filter(|q| q.end().is_some()).count(), 20);
}

#[test]
fn opposing_arcs_connect_matching_pieces() {
    let mut n = Network::new();
    n.add(arc("A", 1., false)).unwrap();
    n.add(arc("B", -1., true)).unwrap();
    for (id, x, y) in [("P", 5., 1.), ("Q", 5., -1.), ("L", 1., 0.2), ("R", 9., -0.2)] {
        n.add(Element::point(id, Role::Device, if x == 5. { "tap" } else { "probe" }, c(x, y))).unwrap();
    }
    n.link("L", "A").unwrap();
    n.link("R", "B").unwrap();
    n.set_reach(Reach::new().through("tap"));
    let route = n.path("L", "R").unwrap().unwrap();
    assert_eq!(route.len(), 6, "{route:?}");
    assert_eq!(n.loops().len(), 1);
    assert_eq!(n.loops()[0].elements.len(), 6);
    n.add(Element::point("switch", Role::Device, "switch", c(10., 0.)).with_open(true)).unwrap();
    assert!(n.loops().is_empty());
    assert_eq!(n.path("L", "R").unwrap().unwrap(), ["L", "A", "B", "Q", "B", "R"]);
    assert_eq!(n.bypassed_open_points(), ["switch"]);
}

#[test]
fn coincident_ends_count_once() {
    let mut n = Network::new();
    for id in ["A", "B"] {
        n.add(Element::line(id, "line", vec![c(0., 0.), c(0., 0.)])).unwrap();
    }
    assert!(n.loops().is_empty());
    n.set_open("A", true).unwrap();
    assert!(n.bypassed_open_points().is_empty());
}

#[test]
fn clearing_a_name_refreshes_the_route() {
    let mut n = Network::new();
    n.add(arc("A", 0., false)).unwrap();
    for (id, x) in [("s", -5.), ("p", 10.), ("q", 15.)] {
        n.add(Element::point(id, Role::Device, "point", c(x, 0.))).unwrap();
    }
    n.name_end("A", LineEnd::Start, "s", "from").unwrap();
    n.name_end("A", LineEnd::End, "q", "withdrawn").unwrap();
    assert!(n.path_with_basis("s", "q").unwrap().is_some());
    assert!(n.path("s", "p").unwrap().is_none());
    assert_eq!(n.clear_names("A", LineEnd::End).unwrap(), 1);
    assert_eq!(n.clear_names("A", LineEnd::End).unwrap(), 0);
    assert_eq!(n.path("s", "p").unwrap().unwrap(), ["s", "A", "p"]);
    assert!(n.path_with_basis("s", "q").unwrap().is_none());
    assert!(n.clear_names("p", LineEnd::End).is_err());
}

/// Compute the cycle rank on the original junction graph. Each cable is absent,
/// open or closed. The library sees only the line geometry, including two arcs
/// between the same junctions and a spur off one of those junctions.
#[test]
fn drawn_network_matches_junction_graph() {
    let links = [(0, 1), (1, 0), (1, 2), (2, 3), (3, 0), (0, 4)];
    let at = |i: usize| c(i as f64 * 10., 0.);
    for state in 0..3usize.pow(links.len() as u32) {
        let mut net = Network::new();
        let mut part = [0, 1, 2, 3, 4];
        let mut opened = vec![];
        let mut rank = 0;
        for (i, &(a, b)) in links.iter().enumerate() {
            let status = state / 3usize.pow(i as u32) % 3;
            if status == 0 {
                continue;
            }
            let id = i.to_string();
            net.add(
                Element::line(&id, "pipe", vec![at(a), c(5., 1. + i as f64), at(b)]).with_open(status == 1),
            )
            .unwrap();
            if status == 1 {
                opened.push((id, a, b));
                continue;
            }
            let (left, right) = (part[a], part[b]);
            if left == right {
                rank += 1;
            } else {
                for p in &mut part {
                    if *p == right {
                        *p = left;
                    }
                }
            }
        }
        let expected: Vec<_> =
            opened.iter().filter(|(_, a, b)| part[*a] == part[*b]).map(|(id, _, _)| id.as_str()).collect();
        assert_eq!(net.bypassed_open_points(), expected, "state {state}");
        assert_eq!(net.loops().len(), rank, "state {state}");

        // Replay the contacts from the other direction with inference disabled.
        let mut replay = Network::new();
        for element in net.elements() {
            replay.add(element.clone().recorded_only()).unwrap();
        }
        for link in net.iter_connections().rev() {
            let matches = net.end_contacts(link.b, link.a).unwrap();
            replay.link_ends(link.b, link.a, &matches).unwrap();
        }
        assert_eq!(replay.bypassed_open_points(), expected, "replayed state {state}");
        assert_eq!(replay.loops(), net.loops(), "replayed state {state}");
    }
}

fn offset_pair() -> Network {
    let mut n = Network::new();
    for (id, y) in [("B", 50.), ("A", 0.)] {
        n.add(Element::line(id, "line", vec![c(0., y), c(10., y)]).recorded_only()).unwrap();
    }
    n
}

#[test]
fn replacing_recorded_ends() -> Result<(), Error> {
    let mut n = offset_pair();
    n.add(arc("Z", 0., false).recorded_only())?;
    n.link("Z", "B")?;
    n.link_ends_by("B", "A", &[(End, Start), (Start, End)], "fieldbook")?;
    n.separate("Z", "B")?; // swap-remove moves the A/B pair
    for (a, b) in [("A", "B"), ("B", "A")] {
        assert_eq!(n.end_contacts(a, b)?, [(Start, End), (End, Start)]);
        assert_eq!(
            n.path_with_basis(a, b)?.unwrap()[0].basis,
            &Basis::Recorded { by: Some("fieldbook".into()) }
        );
    }
    assert_eq!(n.connection_count(), 1);
    assert_eq!(n.loops()[0].elements, ["A", "B"]);
    n.set_open("A", true)?;
    assert_eq!(n.bypassed_open_points(), ["A"]);
    n.link_ends("A", "B", &[(Start, End)])?;
    assert_eq!(n.end_contacts("B", "A")?, [(End, Start)]);
    assert!(n.bypassed_open_points().is_empty());
    assert_eq!(n.basis("B", "A")?, Some(&Basis::Recorded { by: None }));
    n.set_open("A", false)?;
    n.link_ends_by("B", "A", &[(End, End), (Start, Start)], "old")?;
    assert_eq!(n.loops().len(), 1);
    n.link("A", "B")?;
    assert_eq!(n.basis("A", "B")?, Some(&Basis::Recorded { by: None }));
    assert!(n.end_contacts("A", "B")?.is_empty());
    assert!(n.loops().is_empty());
    Ok(())
}

#[test]
fn invalid_contacts_are_atomic() -> Result<(), Error> {
    let mut n = offset_pair();
    n.add(Element::point("P", Role::Device, "point", c(0., 0.)))?;
    n.link_ends_by("A", "B", &[(Start, End), (End, Start)], "survey")?;
    let before = (n.connections(), n.check());
    for ends in [
        vec![],
        vec![(End, End); 3],
        vec![(Start, End); 2],
        vec![(Start, End), (Start, Start)],
        vec![(Start, End), (End, End)],
    ] {
        assert!(matches!(n.link_ends("A", "B", &ends), Err(Error::InvalidContacts(..))));
        assert_eq!((n.connections(), n.check()), before);
        assert_eq!(n.loops().len(), 1);
    }
    assert!(n.link_ends("A", "P", &[(Start, Start)]).is_err());
    assert!(n.link_ends("B", "B", &[(Start, End)]).is_err());
    assert!(n.end_contacts("A", "?").is_err());
    n.separate("B", "A")?;
    assert!(n.end_contacts("A", "B")?.is_empty());
    assert!(n.link_ends("A", "B", &[]).is_err());
    assert_eq!(n.separations(), [("A", "B")]);
    n.link_ends("B", "A", &[(Start, End)])?;
    assert!(n.separations().is_empty());
    Ok(())
}

#[test]
fn recorded_pair_cannot_gain_an_inferred_joint() -> Result<(), Error> {
    let mut n = Network::new();
    n.add(arc("A", 1., false))?;
    n.add(arc("B", -1., true))?;
    n.set_reach(Reach::new().lines(1.));
    assert_eq!(n.end_contacts("B", "A")?, [(Start, End), (End, Start)]);
    n.link_ends("A", "B", &[(Start, End)])?;
    assert_eq!(n.end_contacts("A", "B")?, [(Start, End)]);
    assert!(n.loops().is_empty());
    let mut loose: Vec<_> = n.check().into_iter().filter(|q| q.end().is_some()).map(|q| q.id).collect();
    loose.sort();
    assert_eq!(loose, ["loose-end:A:end", "loose-end:B:start"]);
    Ok(())
}

#[test]
fn recorded_contacts_route_through_offset_pieces() -> Result<(), Error> {
    let mut n = Network::new();
    for (id, y, tap, probe) in [("A", 0., "M", "left"), ("B", 10., "N", "right")] {
        n.add(Element::line(id, "line", vec![c(0., y), c(10., y)]))?;
        n.add(Element::point(tap, Role::Device, "tap", c(5., y)))?;
        n.add(Element::point(probe, Role::Device, "probe", c(1., y)))?;
        n.link(id, probe)?;
    }
    n.set_reach(Reach::new().through("tap"));
    n.link_ends("A", "B", &[(End, Start)])?;
    assert_eq!(n.path("left", "right")?.unwrap(), ["left", "A", "M", "A", "B", "right"]);
    n.link_ends("B", "A", &[(End, End), (Start, Start)])?;
    assert_eq!(n.path("left", "right")?.unwrap(), ["left", "A", "B", "right"]);
    assert_eq!(n.loops()[0].elements.len(), 6);
    Ok(())
}

#[test]
fn large_recorded_joint_is_one_junction() -> Result<(), Error> {
    let mut n = Network::new();
    for i in 0..64 {
        let id = i.to_string();
        n.add(arc(&id, i as f64, false).recorded_only())?;
        for j in 0..i {
            n.link_ends(&id, &j.to_string(), &[(Start, Start)])?;
        }
    }
    assert!(n.loops().is_empty());
    n.link_ends("0", "1", &[(Start, Start), (End, End)])?;
    assert_eq!(n.loops().len(), 1);
    assert_eq!(n.loops()[0].elements, ["0", "1"]);
    Ok(())
}
