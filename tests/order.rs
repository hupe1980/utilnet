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
        },
        Case {
            elements: feeder(false),
            links: vec![("C2", "K1")],
            places: vec![],
            reach: reach(),
            apart: vec![],
            accept: vec![],
        },
        Case {
            elements: feeder(true),
            links: vec![],
            places: vec![],
            reach: Reach::new(),
            apart: vec![],
            accept: vec![],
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
        },
        // Answered: one cabinet ruled out, the meshed part and a loose end accepted.
        Case {
            elements: feeder(false),
            links: vec![],
            places: vec![],
            reach: reach(),
            apart: vec![("K2", "C1"), ("C4", "K1"), ("C2", "K2")],
            accept: vec!["several-sources:S1", "loose-end:C4:start", "no-source:K2"],
        },
    ]
}

/// Everything a caller can read, as text.
fn answers(net: &Network) -> String {
    let mut out = format!(
        "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n",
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
            "{id}: {:?} {:?} {:?} {:?} {:?}\n",
            net.neighbours(id).unwrap(),
            net.sources_of(id).unwrap(),
            net.path_to_source(id).unwrap(),
            net.consumers_behind(id).unwrap(),
            net.within(id).unwrap(),
        );
    }
    out
}

fn build(case: &Case, order: &[usize]) -> Network {
    let mut net = Network::new();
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
    net.connect(&case.reach);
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
