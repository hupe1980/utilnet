//! The same data in any order give the same answers: connections, questions, feeders and traces.

use utilnet::{Coord, Element, Network, Reach, Role};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

/// A network as data, so that it can be added in any order.
struct Case {
    elements: Vec<Element>,
    links: Vec<(&'static str, &'static str)>,
    places: Vec<(&'static str, &'static str)>,
    reach: Reach,
    /// Pairs answered as not joined, and questions accepted.
    apart: Vec<(&'static str, &'static str)>,
    accept: Vec<&'static str>,
    /// Links with who recorded them.
    by: Vec<(&'static str, &'static str, &'static str)>,
}

fn cases() -> Vec<Case> {
    let feeder = |open: bool| {
        vec![
            Element::point("S1", Role::Source, "station", c(0.0, 0.0)),
            Element::point("S2", Role::Source, "station", c(200.0, 0.0)),
            Element::point("K1", Role::Device, "cabinet", c(100.0, 0.0)),
            Element::point("K2", Role::Device, "cabinet", c(100.0, -0.5)),
            Element::point("X", Role::Device, "switch", c(150.0, 0.0)).with_open(open),
            Element::point("H1", Role::Consumer, "house", c(100.0, 40.0)).with_feeder("S1/1"),
            Element::point("H2", Role::Consumer, "house", c(130.0, 40.0)).with_feeder("S2/1"),
            Element::line("C1", "cable", vec![c(1.5, 0.0), c(99.4, 0.0)]).with_length(90.0),
            Element::line("C2", "cable", vec![c(100.6, 0.0), c(150.0, 0.0)]),
            Element::line("C3", "cable", vec![c(150.0, 0.0), c(198.5, 0.0)]),
            Element::line("C4", "cable", vec![c(100.0, 0.7), c(100.0, 40.0)]).with_feeder("S1/1"),
            Element::line("C5", "cable", vec![c(100.0, 40.0), c(130.0, 40.0)]).with_feeder("S1/1"),
        ]
    };
    let reach = || Reach::new().object("station", 2.0).object("cabinet", 1.0).lines(0.5);
    vec![
        Case {
            elements: feeder(true),
            links: vec![],
            places: vec![],
            reach: reach(),
            apart: vec![],
            accept: vec![],
            by: vec![],
        },
        Case {
            elements: feeder(false),
            links: vec![("C2", "K1")],
            places: vec![],
            reach: reach(),
            apart: vec![],
            accept: vec![],
            by: vec![],
        },
        Case {
            elements: feeder(true),
            links: vec![],
            places: vec![],
            reach: Reach::new(),
            apart: vec![],
            accept: vec![],
            by: vec![],
        },
        Case {
            elements: vec![
                Element::point("PoP", Role::Source, "GF-HVt", c(0.0, 0.0)),
                Element::point("Vt1", Role::Device, "GF-Vt", c(300.0, 0.0)),
                Element::point("HUEP7", Role::Device, "HÜP", c(300.0, 25.0)),
                Element::point("Home7", Role::Consumer, "home", c(304.0, 28.0)),
                Element::line("F1", "144", vec![c(0.0, 0.0), c(300.0, 0.0)]),
                Element::line("F2", "12", vec![c(300.0, 0.0), c(300.0, 25.0)]).with_length(20.0),
                Element::container("T1", "trench", vec![c(0.0, 0.0), c(300.0, 0.0)]),
                Element::container("D1", "duct", vec![c(0.0, 0.0), c(300.0, 0.0)]),
            ],
            links: vec![("Home7", "HUEP7")],
            places: vec![("D1", "T1"), ("F1", "D1"), ("F2", "D1")],
            reach: Reach::new(),
            apart: vec![],
            accept: vec![],
            by: vec![],
        },
        // Ids with separators, rings, equally near sources, and a crossing.
        Case {
            elements: vec![
                Element::point("A+B", Role::Source, "s", c(0.0, 0.0)),
                Element::point("Z", Role::Source, "s", c(20.0, 0.0)),
                Element::point("A", Role::Source, "s", c(0.0, 50.0)),
                Element::point("B", Role::Source, "s", c(20.0, 50.0)),
                Element::point("H:end", Role::Consumer, "h", c(10.0, 10.0)),
                Element::line("L1", "c", vec![c(0.0, 0.0), c(10.0, 0.0), c(10.0, 10.0)]),
                Element::line("L2", "c", vec![c(20.0, 0.0), c(10.0, 0.0), c(10.0, 10.0)]),
                Element::line("M", "c", vec![c(0.0, 50.0), c(20.0, 50.0)]),
                Element::line("Q", "c", vec![c(10.0, 40.0), c(10.0, 60.0)]),
            ],
            links: vec![],
            places: vec![],
            reach: Reach::new().lines(0.5),
            apart: vec![],
            accept: vec![],
            by: vec![],
        },
        // Answered: one cabinet ruled out, the meshed part and a loose end accepted.
        Case {
            elements: feeder(false),
            links: vec![],
            places: vec![],
            reach: reach(),
            apart: vec![("K2", "C1"), ("C4", "K1"), ("C2", "K2")],
            accept: vec!["several-sources:S1", "loose-end:C4:start", "no-source:K2"],
            by: vec![],
        },
        // A site 2 mm wide reached from 1.5 m, a joint a cable passes through, weighted consumers, who recorded what.
        Case {
            elements: vec![
                Element::point("Core", Role::Source, "core", c(0.0, 0.0)),
                Element::point("PoP", Role::Device, "pop", c(100.0, 0.0)),
                Element::point("OLT", Role::Device, "olt", c(100.0, 0.002)),
                Element::point("J", Role::Device, "joint", c(100.0, 60.0)),
                Element::point("HÜP1", Role::Consumer, "hüp", c(130.0, 60.0)).with_weight(6),
                Element::point("HÜP2", Role::Consumer, "hüp", c(100.0, 120.0)).with_weight(2),
                Element::point("HÜP3", Role::Consumer, "hüp", c(160.0, 0.0)),
                Element::line("F", "fibre", vec![c(0.0, 0.0), c(98.5, 0.0)]),
                Element::line("D", "fibre", vec![c(100.0, 0.0), c(100.0, 60.0), c(100.0, 120.0)]),
                Element::line("B", "fibre", vec![c(100.0, 60.0), c(130.0, 60.0)]),
                Element::line("E", "fibre", vec![c(100.5, 0.0), c(160.0, 0.0)]),
            ],
            links: vec![("E", "OLT")],
            places: vec![],
            reach: Reach::new().object("pop", 2.0).sites(0.01).through("joint"),
            apart: vec![("B", "HÜP1")],
            accept: vec![],
            by: vec![("HÜP1", "B", "answer:ana"), ("HÜP3", "E", "export")],
        },
        // Two sources at one site feeding a ring through a closure, and a second site of two sources across an
        // open point.
        Case {
            elements: vec![
                Element::point("PoP", Role::Source, "source", c(0.0, 0.0)),
                Element::point("UeP", Role::Source, "source", c(0.0, 0.005)),
                Element::point("M", Role::Device, "closure", c(50.0, 0.0)),
                Element::point("H1", Role::Consumer, "entry", c(100.0, 0.0)),
                Element::point("H2", Role::Consumer, "entry", c(50.0, 40.0)).with_weight(3),
                Element::point("X", Role::Device, "switch", c(150.0, 0.0)).with_open(true),
                Element::point("T1", Role::Source, "source", c(200.0, 0.0)),
                Element::point("T2", Role::Source, "source", c(200.005, 0.0)),
                Element::line("F", "fibre", vec![c(1.5, 0.0), c(100.0, 0.0)]),
                Element::line("B", "fibre", vec![c(50.0, 0.0), c(50.0, 40.0)]),
                Element::line("R", "fibre", vec![c(50.0, 40.0), c(0.0, 40.0), c(0.0, 1.5)]),
                Element::line("G", "fibre", vec![c(100.0, 0.0), c(150.0, 0.0)]),
                Element::line("K", "fibre", vec![c(150.0, 0.0), c(198.5, 0.0)]),
            ],
            links: vec![],
            places: vec![],
            reach: Reach::new().object("source", 3.0).sites(0.01).through("closure"),
            apart: vec![],
            accept: vec![],
            by: vec![],
        },
    ]
}

/// Everything a caller can read, as text.
fn answers(net: &Network) -> String {
    let mut out = format!(
        "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n",
        net.survey(10.0),
        net.connections(),
        net.check(),
        net.feeders(),
        net.accepted(),
        net.separations()
    );
    let mut ids: Vec<&str> = net.elements().map(|e| e.id.as_str()).collect();
    ids.sort();
    for id in ids {
        out += &format!(
            "{id}: {:?} {:?} {:?} {:?} {:?} {}\n",
            net.neighbours(id).unwrap(),
            net.sources_of(id).unwrap(),
            net.path_to_source(id).unwrap(),
            net.consumers_behind(id).unwrap(),
            net.within(id).unwrap(),
            net.count_behind(id).unwrap(),
        );
    }
    out
}

fn build(case: &Case, order: &[usize]) -> Network {
    let mut net = Network::new();
    // Where the reach is set does not matter: inference follows the state.
    let reach_first = order.len() > 1 && order[0] % 2 == 0;
    if reach_first {
        net.set_reach(case.reach.clone());
    }
    for &k in order {
        net.add(case.elements[k].clone()).unwrap();
    }
    let mut links = case.links.clone();
    let mut places = case.places.clone();
    if order.first() > order.last() {
        links.reverse();
        places.reverse();
    }
    for (a, b) in links {
        net.link(b, a).unwrap();
    }
    for (inner, outer) in places {
        net.place(inner, outer).unwrap();
    }
    let mut apart = case.apart.clone();
    if order.first() > order.last() {
        apart.reverse();
    }
    for (a, b) in apart {
        net.separate(b, a).unwrap();
    }
    for &(a, b, by) in &case.by {
        net.link_by(b, a, by).unwrap();
    }
    if !reach_first {
        net.set_reach(case.reach.clone());
    }
    let mut accept = case.accept.clone();
    if order.first() > order.last() {
        accept.reverse();
    }
    for id in accept {
        net.accept(id).unwrap();
    }
    net
}

#[test]
fn every_order_gives_the_same_answers() {
    let mut seed = 42u64;
    for case in cases() {
        let n = case.elements.len();
        let given: Vec<usize> = (0..n).collect();
        let expected = answers(&build(&case, &given));
        let mut orders = vec![given.iter().rev().copied().collect::<Vec<_>>()];
        for _ in 0..5 {
            let mut order = given.clone();
            for i in (1..n).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                order.swap(i, (seed >> 33) as usize % (i + 1));
            }
            orders.push(order);
        }
        for order in orders {
            assert_eq!(answers(&build(&case, &order)), expected, "order {order:?}");
        }
    }
}

#[test]
fn question_ids_are_unique_even_with_separators_in_ids() {
    for case in cases() {
        let net = build(&case, &(0..case.elements.len()).collect::<Vec<_>>());
        let questions = net.check();
        let mut ids: Vec<&str> = questions.iter().map(|q| q.id.as_str()).collect();
        let before = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), before, "{questions:?}");
    }
    // Two parts, each with two sources: `A+B` with `Z`, and `A` with `B`.
    let net = build(&cases()[4], &(0..9).collect::<Vec<_>>());
    assert!(net.accepted().is_empty());
    let several: Vec<String> =
        net.check().into_iter().filter(|q| q.id.starts_with("several-sources:")).map(|q| q.id).collect();
    // The part with the consumer comes first.
    assert_eq!(several, ["several-sources:A+B", "several-sources:A"]);
}

#[test]
fn the_answered_case_is_answered() {
    let case = &cases()[5];
    let net = build(case, &(0..case.elements.len()).collect::<Vec<_>>());
    assert_eq!(net.accepted(), ["loose-end:C4:start", "no-source:K2", "several-sources:S1"]);
    assert_eq!(net.separations(), [("C1", "K2"), ("C2", "K2"), ("C4", "K1")]);
    let asked: Vec<String> = net.check().into_iter().map(|q| q.id).collect();
    assert_eq!(asked, ["no-source:C4", "mixed-feeders:C4", "shorter-than-ends:C1"]);
}

#[test]
fn the_case_of_sites_of_sources_has_one_feed_each() {
    let case = &cases()[7];
    let net = build(case, &(0..case.elements.len()).collect::<Vec<_>>());
    assert!(net.check().is_empty(), "{:?}", net.check());
    assert_eq!(net.count_behind("UeP").unwrap(), 4);
    assert_eq!(net.feeders().len(), 2);
    assert!(net.feeders().iter().all(|f| f.is_complete()));
}

#[test]
fn the_fibre_case_counts_end_users() {
    let case = &cases()[6];
    let net = build(case, &(0..case.elements.len()).collect::<Vec<_>>());
    assert!(net.check().is_empty(), "{:?}", net.check());
    assert_eq!(net.count_behind("F").unwrap(), 9);
    // D passes through J, so J carries both homes behind it, and their paths name it.
    assert_eq!(net.count_behind("J").unwrap(), 8);
    assert_eq!(net.consumers_behind("J").unwrap(), ["HÜP1", "HÜP2"]);
    assert_eq!(net.path_to_source("HÜP2").unwrap().unwrap(), ["HÜP2", "D", "J", "D", "OLT", "F", "Core"]);
    assert_eq!(net.sites(), [["OLT", "PoP"]]);
    assert_eq!(net.count_behind("E").unwrap(), 1);
}

#[test]
fn check_says_what_tracing_says() {
    for case in cases() {
        let given: Vec<usize> = (0..case.elements.len()).collect();
        let net = build(&case, &given);
        for q in net.check().into_iter().filter(|q| q.kind == utilnet::QuestionKind::NoSource) {
            for id in &q.elements {
                assert!(net.sources_of(id).unwrap().is_empty(), "{id} is fed, yet in {}", q.id);
            }
        }
        for f in net.feeders() {
            for id in &f.elements {
                assert_eq!(f.sources.is_empty(), net.sources_of(id).unwrap().is_empty(), "{id} in {}", f.id);
            }
        }
    }
}
