//! Invented networks: a low-voltage feeder between two stations and a small fibre network.

use utilnet::{
    Basis, CANDIDATES, Coord, Element, Error, Evidence, Network, Question, QuestionKind, Reach, Role,
};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

/// Two stations, 200 m apart, joined through a cabinet whose switch towards S2 is open.
///
/// ```text
/// S1 ──C1── K1 ──C2── [X open] ──C3── S2
///            │
///            C4── H1      C5── H2 (C5 starts on C4's end)
/// ```
fn feeder(open: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("S2", Role::Source, "station", c(200.0, 0.0))).unwrap();
    net.add(Element::point("K1", Role::Device, "cabinet", c(100.0, 0.0))).unwrap();
    net.add(Element::point("X", Role::Device, "switch", c(150.0, 0.0)).with_open(open)).unwrap();
    net.add(Element::point("H1", Role::Consumer, "house", c(100.0, 40.0))).unwrap();
    net.add(Element::point("H2", Role::Consumer, "house", c(130.0, 40.0))).unwrap();
    // Cables stop short of the station and cabinet points, at their walls.
    net.add(Element::line("C1", "NAYY 4x150", vec![c(1.5, 0.0), c(99.4, 0.0)]).with_length(99.0)).unwrap();
    net.add(Element::line("C2", "NAYY 4x150", vec![c(100.6, 0.0), c(150.0, 0.0)])).unwrap();
    net.add(Element::line("C3", "NAYY 4x150", vec![c(150.0, 0.0), c(198.5, 0.0)])).unwrap();
    net.add(Element::line("C4", "NAYY 4x50", vec![c(100.0, 0.7), c(100.0, 40.0)])).unwrap();
    net.add(Element::line("C5", "NAYY 4x50", vec![c(100.0, 40.0), c(130.0, 40.0)])).unwrap();
    net
}

fn reach() -> Reach {
    Reach::new().object("station", 2.0).object("cabinet", 1.0)
}

fn ids(questions: &[Question]) -> Vec<&str> {
    questions.iter().map(|q| q.id.as_str()).collect()
}

fn loose_ends(net: &Network) -> Vec<String> {
    let mut out: Vec<String> = net
        .check()
        .into_iter()
        .filter(|q| matches!(q.kind, QuestionKind::LooseEnd { .. }))
        .map(|q| q.id)
        .collect();
    out.sort();
    out
}

#[test]
fn a_feeder_with_an_open_point() {
    let mut net = feeder(true);
    net.set_reach(reach());
    assert!(net.check().is_empty(), "{:?}", net.check());

    assert_eq!(net.sources_of("H1").unwrap(), ["S1"]);
    assert_eq!(net.path_to_source("H2").unwrap().unwrap(), ["H2", "C5", "H1", "C4", "K1", "C1", "S1"]);
    assert_eq!(net.consumers_behind("C1").unwrap(), ["H1", "H2"]);
    assert_eq!(net.consumers_behind("C3").unwrap(), Vec::<&str>::new());
    assert_eq!(net.consumers_behind("H1").unwrap(), ["H1", "H2"]);
    // The open switch is reached from both sides and passed by neither.
    assert_eq!(net.sources_of("X").unwrap(), ["S1", "S2"]);
    assert_eq!(net.sources_of("C3").unwrap(), ["S2"]);
    assert_eq!(net.path_to_source("X").unwrap().unwrap().len(), 3);

    let k1: Vec<_> = net.neighbours("K1").unwrap();
    assert_eq!(k1.iter().map(|n| n.0).collect::<Vec<_>>(), ["C1", "C2", "C4"]);
    assert!(k1.iter().all(
        |(_, basis)| matches!(basis, Basis::Inferred(Evidence::NearObject { metres }) if *metres <= 0.7)
    ));
}

#[test]
fn a_closed_point_joins_two_sources() {
    let mut net = feeder(false);
    net.set_reach(reach());
    let questions = net.check();
    assert_eq!(ids(&questions), ["several-sources:S1"]);
    assert_eq!(questions[0].elements, ["S1", "S2"]);
    assert_eq!(questions[0].kind, QuestionKind::SeveralSources);
    assert_eq!(questions[0].consumers, 2);
}

#[test]
fn without_reach_cables_stop_short() {
    let mut net = feeder(true);
    net.set_reach(Reach::new());
    assert_eq!(
        loose_ends(&net),
        [
            "loose-end:C1:end",
            "loose-end:C1:start",
            "loose-end:C2:start",
            "loose-end:C3:end",
            "loose-end:C4:start"
        ]
    );
    let questions = net.check();
    // The two houses hang on C4, whose start joins nothing: that end and that part come first.
    assert_eq!(ids(&questions)[..2], ["loose-end:C4:start", "no-source:C4"]);
    assert_eq!(questions[0].consumers, 2);
    assert_eq!(questions[0].to_string(), "loose-end:C4:start: this end of C4 joins nothing");
    assert!(questions[2..].iter().all(|q| q.consumers == 0));
}

#[test]
fn several_candidates_make_a_question() {
    let mut net = feeder(true);
    // A second cabinet beside the first.
    net.add(Element::point("K2", Role::Device, "cabinet", c(100.0, -0.5))).unwrap();
    net.set_reach(reach());
    let questions = net.check();
    assert_eq!(
        ids(&questions)[..3],
        ["no-source:C4", "several-candidates:C1:end", "several-candidates:C2:start"]
    );
    assert_eq!(questions[1].elements, ["C1", "K1", "K2"]);
    assert_eq!(questions[1].consumers, 2);
    assert_eq!(questions[1].to_string(), "several-candidates:C1:end: C1 could join K1 or K2");
}

#[test]
fn a_switch_drawn_on_a_cabinet_is_a_question() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("K", Role::Device, "cabinet", c(50.0, 0.0))).unwrap();
    net.add(Element::point("X", Role::Device, "switch", c(50.0, 0.0)).with_open(true)).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(50.0, 0.0)])).unwrap();
    net.set_reach(Reach::new());
    assert_eq!(net.neighbours("C").unwrap().iter().map(|n| n.0).collect::<Vec<_>>(), ["S"]);
    let question = net.check().into_iter().find(|q| q.id == "several-candidates:C:end").unwrap();
    assert_eq!(question.elements, ["C", "K", "X"]);
}

#[test]
fn recorded_connections_win() {
    let mut net = feeder(true);
    net.add(Element::point("K2", Role::Device, "cabinet", c(100.0, -0.5))).unwrap();
    net.link("C1", "K1").unwrap();
    net.link("C2", "K1").unwrap();
    net.set_reach(reach());
    assert_eq!(ids(&net.check()), ["no-source:K2"]);
    let c1: Vec<_> = net.neighbours("C1").unwrap();
    assert!(c1.contains(&("K1", &Basis::Recorded { by: None })));
    assert_eq!(c1.len(), 2);
    // Inferred connections are replaced on the next run, recorded ones stay.
    net.set_reach(Reach::new());
    assert_eq!(net.neighbours("C1").unwrap(), [("K1", &Basis::Recorded { by: None })]);
}

#[test]
fn a_recorded_tee_leaves_both_ends_of_the_line_to_inference() {
    // A service cable recorded as teed into the middle of C, which runs from cabinet K1 to cabinet K2.
    let mut net = Network::new();
    net.add(Element::point("K1", Role::Device, "cabinet", c(0.0, 0.0))).unwrap();
    net.add(Element::point("K2", Role::Device, "cabinet", c(100.0, 0.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    for (id, x) in [("T1", 50.0), ("T2", 20.0)] {
        net.add(Element::line(id, "service", vec![c(x, 0.0), c(x, 15.0)])).unwrap();
        net.link(id, "C").unwrap();
    }
    net.set_reach(Reach::new());
    let neighbours: Vec<&str> = net.neighbours("C").unwrap().into_iter().map(|n| n.0).collect();
    assert_eq!(neighbours, ["K1", "K2", "T1", "T2"]);
    // The tees' own ends at C are covered; their other ends are loose.
    assert_eq!(net.neighbours("T1").unwrap(), [("C", &Basis::Recorded { by: None })]);
    assert!(net.check().iter().any(|q| q.id == "loose-end:T1:end"));
}

#[test]
fn ends_near_a_line_only_when_asked() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::line("A", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    // B starts 0.3 m beside the middle of A; D crosses A without ending on it.
    net.add(Element::line("B", "cable", vec![c(50.0, 0.3), c(50.0, 30.0)])).unwrap();
    net.add(Element::line("D", "cable", vec![c(70.0, -10.0), c(70.0, 10.0)])).unwrap();
    net.add(Element::point("H", Role::Consumer, "house", c(50.0, 30.0))).unwrap();

    net.set_reach(Reach::new());
    assert_eq!(
        loose_ends(&net),
        ["loose-end:A:end", "loose-end:B:start", "loose-end:D:end", "loose-end:D:start"]
    );
    net.set_reach(Reach::new().lines(0.5));
    assert_eq!(loose_ends(&net), ["loose-end:A:end", "loose-end:D:end", "loose-end:D:start"]);
    assert!(
        matches!(net.neighbours("B").unwrap()[0], ("A", Basis::Inferred(Evidence::NearLine { metres })) if (*metres - 0.3).abs() < 1e-9)
    );
    assert_eq!(net.path_to_source("H").unwrap().unwrap(), ["H", "B", "A", "S"]);
    // Crossing is not joining.
    assert!(net.neighbours("D").unwrap().is_empty());
}

#[test]
fn the_strongest_evidence_of_a_pair_wins() {
    // B starts 0.3 m beside A's middle and ends on A's end: near a line first, touch second.
    for order in [["A", "B"], ["B", "A"]] {
        let mut net = Network::new();
        for id in order {
            let points = if id == "A" {
                vec![c(0.0, 0.0), c(100.0, 0.0), c(100.0, 20.0)]
            } else {
                vec![c(50.0, 0.3), c(50.0, 20.0), c(100.0, 20.0)]
            };
            net.add(Element::line(id, "cable", points)).unwrap();
        }
        net.set_reach(Reach::new().lines(0.5));
        assert_eq!(net.connections()[0].basis, Basis::Inferred(Evidence::Touch), "{order:?}");
    }
}

#[test]
fn rings_keep_their_consumers() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("H", Role::Consumer, "house", c(10.0, 10.0))).unwrap();
    net.add(Element::line("L1", "cable", vec![c(0.0, 0.0), c(10.0, 0.0), c(10.0, 10.0)])).unwrap();
    net.add(Element::line("L2", "cable", vec![c(0.0, 0.0), c(0.0, 10.0), c(10.0, 10.0)])).unwrap();
    net.set_reach(Reach::new());
    assert!(net.check().is_empty());
    assert!(net.consumers_behind("L1").unwrap().is_empty());
    assert_eq!(net.consumers_behind("S").unwrap(), ["H"]);
}

/// A fibre network: point of presence, distributor, house transfer point, home. Cables in ducts, ducts in trenches.
#[test]
fn fibre() {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "GF-HVt", c(0.0, 0.0))).unwrap();
    net.add(Element::point("Vt1", Role::Device, "GF-Vt", c(300.0, 0.0))).unwrap();
    net.add(Element::point("HUEP7", Role::Device, "HÜP", c(300.0, 25.0))).unwrap();
    net.add(Element::point("Home7", Role::Consumer, "home", c(304.0, 28.0))).unwrap();
    net.add(Element::line("F1", "144 fibres", vec![c(0.0, 0.0), c(300.0, 0.0)]).with_length(312.0)).unwrap();
    net.add(Element::line("F2", "12 fibres", vec![c(300.0, 0.0), c(300.0, 25.0)]).with_length(20.0)).unwrap();
    net.add(Element::container("T1", "trench", vec![c(0.0, 0.0), c(300.0, 0.0)])).unwrap();
    net.add(Element::container("D1", "duct bundle", vec![c(0.0, 0.0), c(300.0, 0.0)])).unwrap();
    net.place("D1", "T1").unwrap();
    net.place("F1", "D1").unwrap();
    // The plan names the transfer point of each home, as fibre plans do.
    net.link("Home7", "HUEP7").unwrap();

    net.set_reach(Reach::new());
    assert_eq!(net.path_to_source("Home7").unwrap().unwrap(), ["Home7", "HUEP7", "F2", "Vt1", "F1", "PoP"]);
    assert_eq!(net.within("F1").unwrap(), ["D1", "T1"]);
    assert_eq!(net.contents("T1").unwrap(), ["D1"]);
    // The trench lies beside the cable; it joins nothing.
    assert!(net.neighbours("T1").unwrap().is_empty());

    let questions = net.check();
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].kind, QuestionKind::ShorterThanEnds { recorded: 20.0, ends: 25.0 });
    assert_eq!(
        questions[0].to_string(),
        "shorter-than-ends:F2: F2 is recorded as 20 m, its ends are 25.0 m apart"
    );

    assert_eq!(net.place("T1", "F1"), Err(Error::NotContainer("F1".into())));
    assert_eq!(Error::NotContainer("F1".into()).to_string(), "F1: not a container, so nothing can lie in it");
    assert_eq!(net.place("T1", "D1"), Err(Error::PlacementCycle("T1".into(), "D1".into())));
    assert_eq!(net.link("F1", "T1"), Err(Error::NotConnectable("T1".into())));
}

#[test]
fn refusals() {
    let mut net = Network::new();
    net.add(Element::point("A", Role::Device, "x", c(0.0, 0.0))).unwrap();
    assert_eq!(
        net.add(Element::point("A", Role::Device, "x", c(1.0, 0.0))),
        Err(Error::DuplicateId("A".into()))
    );
    assert_eq!(net.add(Element::line("L", "x", vec![c(0.0, 0.0)])), Err(Error::Shape("L".into())));
    assert_eq!(
        net.add(Element::point("N", Role::Device, "x", c(f64::NAN, 0.0))),
        Err(Error::Shape("N".into()))
    );
    assert_eq!(net.add(Element::point("B", Role::Line, "x", c(0.0, 0.0))), Err(Error::Shape("B".into())));
    assert_eq!(net.add(Element::point("F", Role::Device, "x", c(1e12, 0.0))), Err(Error::Shape("F".into())));
    assert_eq!(net.link("A", "A"), Err(Error::ToItself("A".into())));
    assert_eq!(net.link("A", "Z"), Err(Error::UnknownId("Z".into())));
    assert_eq!(net.sources_of("Z"), Err(Error::UnknownId("Z".into())));
    assert_eq!(net.check()[0].id, "no-source:A");
}

#[test]
fn every_change_is_seen_by_the_next_answer() {
    let mut net = feeder(true);
    net.set_reach(reach());
    assert_eq!(net.consumers_behind("C4").unwrap(), ["H1", "H2"]);

    // A new house beside C4: seen at once, unfed until it is joined.
    net.add(Element::point("H3", Role::Consumer, "house", c(101.0, 20.0))).unwrap();
    assert!(net.sources_of("H3").unwrap().is_empty());
    assert_eq!(net.count_behind("H3").unwrap(), 0);
    assert!(net.check().iter().any(|q| q.id == "no-source:H3"));
    assert!(net.feeders().iter().any(|f| f.id == "H3" && f.sources.is_empty()));
    assert_eq!(net.consumers_behind("C4").unwrap(), ["H1", "H2"]);
    // Joined by recording, as a tee in C4's middle.
    net.link("H3", "C4").unwrap();
    assert_eq!(net.consumers_behind("C4").unwrap(), ["H1", "H2", "H3"]);

    // Without reach, C4 stops short of the cabinet and is cut off.
    net.set_reach(Reach::new());
    assert!(net.consumers_behind("C4").unwrap().is_empty());
    assert_eq!(net.path_to_source("H1").unwrap(), None);
}

#[cfg(feature = "serde")]
#[test]
fn questions_as_json() {
    let mut net = feeder(true);
    net.set_reach(Reach::new());
    let question = net.check().into_iter().find(|q| q.id == "loose-end:C1:start").unwrap();
    let json = serde_json::to_string(&question).unwrap();
    assert_eq!(
        json,
        r#"{"id":"loose-end:C1:start","kind":{"key":"loose-end","end":"start"},"elements":["C1"],"at":{"x":1.5,"y":0.0},"consumers":0}"#
    );
    let mut origin = Network::new();
    origin.add(Element::line("L", "line", vec![c(0., 0.), c(1., 0.)])).unwrap();
    let questions = origin.check();
    let start = questions.iter().find(|q| q.id == "loose-end:L:start").unwrap();
    assert_eq!(serde_json::to_value(start).unwrap()["at"], serde_json::json!({"x":0.0,"y":0.0}));
    let reach: Reach = serde_json::from_str(&serde_json::to_string(&reach()).unwrap()).unwrap();
    assert_eq!(reach, self::reach());
}

#[test]
fn counts_match_the_lists() {
    for open in [true, false] {
        let mut net = feeder(open);
        net.set_reach(reach());
        for e in net.elements().map(|e| e.id.clone()).collect::<Vec<_>>() {
            assert_eq!(net.count_behind(&e).unwrap(), net.consumers_behind(&e).unwrap().len() as u64, "{e}");
        }
    }
}

// Sites.

/// A feeder cable to a site where PoP-1 and OLT-1 are drawn at one point, and a distribution cable on to a house.
fn site(sites: bool, at_site: usize) -> Network {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "core", c(0.0, 0.0))).unwrap();
    net.add(Element::line("F", "fibre", vec![c(0.0, 0.0), c(50.0, 0.0)])).unwrap();
    for k in 0..at_site {
        let id = if k == 0 {
            "OLT-1".to_string()
        } else if k == 1 {
            "PoP-1".to_string()
        } else {
            format!("X{k}")
        };
        net.add(Element::point(id, Role::Device, "site", c(50.0, 0.0))).unwrap();
    }
    net.add(Element::line("D", "fibre", vec![c(50.0, 0.0), c(50.0, 30.0)])).unwrap();
    net.add(Element::point("H", Role::Consumer, "house", c(50.0, 30.0))).unwrap();
    let reach = Reach::new();
    net.set_reach(if sites { reach.sites(0.01) } else { reach });
    net
}

#[test]
fn a_line_end_at_a_site_joins_every_point_of_it() {
    let net = site(true, 2);
    assert!(net.check().is_empty(), "{:?}", net.check());
    let at_f: Vec<_> = net.neighbours("F").unwrap().into_iter().map(|n| n.0).collect();
    assert_eq!(at_f, ["OLT-1", "PoP-1", "S"]);
    assert_eq!(net.path_to_source("H").unwrap(), Some(vec!["H", "D", "OLT-1", "F", "S"]));
    // Which device the fibre enters is left open: neither alone carries the house.
    assert!(net.consumers_behind("PoP-1").unwrap().is_empty());
    assert_eq!(net.consumers_behind("F").unwrap(), ["H"]);
}

#[test]
fn without_sites_several_points_are_a_question() {
    let net = site(false, 2);
    let q = net.check().into_iter().find(|q| q.id == "several-candidates:F:end").unwrap();
    assert_eq!(q.elements, ["F", "OLT-1", "PoP-1"]);
}

#[test]
fn a_crowded_site_is_still_a_question() {
    let net = site(true, utilnet::CANDIDATES + 1);
    let q = net.check().into_iter().find(|q| q.id == "several-candidates:F:end").unwrap();
    assert_eq!(q.elements.len(), 1 + utilnet::CANDIDATES);
}

// Points lines pass through.

/// Main cable M through joint J, a branch B from J to a house.
fn through(set: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::line("M", "cable", vec![c(0.0, 0.0), c(40.0, 0.0), c(100.0, 0.0)])).unwrap();
    net.add(Element::point("J", Role::Device, "joint", c(40.0, 0.0))).unwrap();
    net.add(Element::line("B", "cable", vec![c(40.0, 0.0), c(40.0, 20.0)])).unwrap();
    net.add(Element::point("H", Role::Consumer, "house", c(40.0, 20.0))).unwrap();
    net.add(Element::point("E", Role::Consumer, "house", c(100.0, 0.0))).unwrap();
    let reach = Reach::new();
    net.set_reach(if set { reach.through("joint") } else { reach });
    net
}

#[test]
fn a_point_on_a_line_joins_it_when_its_kind_is_passed_through() {
    let net = through(true);
    assert!(net.neighbours("J").unwrap().contains(&("M", &Basis::Inferred(Evidence::OnLine))));
    assert_eq!(net.path_to_source("H").unwrap(), Some(vec!["H", "B", "J", "M", "S"]));
    assert!(net.check().is_empty(), "{:?}", net.check());
    assert_eq!(net.count_behind("M").unwrap(), 2);
}

#[test]
fn a_point_on_a_line_stays_apart_unless_its_kind_is_passed_through() {
    let net = through(false);
    assert!(net.neighbours("J").unwrap().iter().all(|n| n.0 != "M"));
    assert!(net.sources_of("H").unwrap().is_empty());
}

#[test]
fn a_point_on_two_crossing_lines_joins_both_and_separation_holds() {
    let mut net = through(true);
    net.add(Element::line("N", "cable", vec![c(40.0, -10.0), c(40.0, -0.5), c(40.0, 10.0)])).unwrap();
    let at_j: Vec<_> = net.neighbours("J").unwrap().into_iter().map(|n| n.0).collect();
    assert_eq!(at_j, ["B", "M", "N"]);
    assert!(net.neighbours("M").unwrap().iter().all(|n| n.0 != "N"), "a crossing is no joint");
    net.separate("J", "N").unwrap();
    assert!(net.neighbours("J").unwrap().iter().all(|n| n.0 != "N"));
}

#[test]
fn a_point_at_a_line_end_and_on_its_interior_is_joined_once_by_touch() {
    let mut net = Network::new();
    // A line that folds back over its own start.
    net.add(Element::line("L", "cable", vec![c(0.0, 0.0), c(10.0, 0.0), c(10.0, 0.0005), c(-5.0, 0.0005)]))
        .unwrap();
    net.add(Element::point("J", Role::Device, "joint", c(0.0, 0.0))).unwrap();
    net.set_reach(Reach::new().through("joint"));
    assert_eq!(net.neighbours("J").unwrap(), [("L", &Basis::Inferred(Evidence::Touch))]);
}

#[test]
fn a_line_drawn_through_an_open_point_between_two_sources_is_asked_about() {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("S2", Role::Source, "station", c(100.0, 0.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    net.add(Element::point("X", Role::Device, "switch", c(50.0, 0.0)).with_open(true)).unwrap();
    net.set_reach(Reach::new().through("switch"));
    assert!(net.check().iter().any(|q| q.id == "several-sources:S1"), "{:?}", net.check());
}

// Weights.

#[test]
fn consumers_count_by_weight() {
    let mut net = Network::new();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(20.0, 0.0)])).unwrap();
    net.add(Element::point("A", Role::Consumer, "hüp", c(20.0, 0.0)).with_weight(6)).unwrap();
    net.add(Element::point("B", Role::Consumer, "hüp", c(0.0, 0.0))).unwrap();
    net.add(Element::point("Z", Role::Consumer, "hüp", c(500.0, 0.0)).with_weight(0)).unwrap();
    let q = net.check().into_iter().find(|q| q.id == "no-source:A").unwrap();
    assert_eq!(q.consumers, 7);
    assert_eq!(net.check().into_iter().find(|q| q.id == "no-source:Z").unwrap().consumers, 0);

    net.add(Element::point("S", Role::Source, "station", c(-10.0, 0.0))).unwrap();
    net.add(Element::line("D", "cable", vec![c(-10.0, 0.0), c(0.0, 0.0)])).unwrap();
    assert_eq!(net.count_behind("D").unwrap(), 7);
    assert_eq!(net.count_behind("C").unwrap(), 6);
    assert_eq!(net.consumers_behind("C").unwrap(), ["A"]);
}

// Tracing through points on lines.

/// Cable C from PoP to H drawn through closure M, a branch B from M to H2.
fn closure(open: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "pop", c(0.0, 0.0))).unwrap();
    net.add(Element::line("C", "fibre", vec![c(0.0, 0.0), c(40.0, 0.0), c(100.0, 0.0)])).unwrap();
    net.add(Element::point("M", Role::Device, "closure", c(40.0, 0.0)).with_open(open)).unwrap();
    net.add(Element::point("H", Role::Consumer, "hüp", c(100.0, 0.0))).unwrap();
    net.add(Element::line("B", "fibre", vec![c(40.0, 0.0), c(40.0, 20.0)])).unwrap();
    net.add(Element::point("H2", Role::Consumer, "hüp", c(40.0, 20.0)).with_weight(3)).unwrap();
    net.set_reach(Reach::new().through("closure"));
    net
}

#[test]
fn a_path_names_the_points_a_line_passes() {
    let net = closure(false);
    assert_eq!(net.path_to_source("H").unwrap().unwrap(), ["H", "C", "M", "C", "PoP"]);
    assert_eq!(net.path_to_source("H2").unwrap().unwrap(), ["H2", "B", "M", "C", "PoP"]);
    assert_eq!(net.path_to_source("C").unwrap().unwrap(), ["C", "PoP"]);
}

#[test]
fn a_point_on_a_line_carries_what_lies_behind_it() {
    let net = closure(false);
    assert_eq!(net.consumers_behind("M").unwrap(), ["H", "H2"]);
    assert_eq!(net.count_behind("M").unwrap(), 4);
    // Without the whole line, both are lost, each counted once.
    assert_eq!(net.consumers_behind("C").unwrap(), ["H", "H2"]);
    assert_eq!(net.count_behind("C").unwrap(), 4);
    assert_eq!(net.count_behind("B").unwrap(), 3);
}

#[test]
fn an_open_point_on_a_line_does_not_cut_it() {
    let net = closure(true);
    assert_eq!(net.path_to_source("H").unwrap().unwrap(), ["H", "C", "PoP"]);
    assert!(net.consumers_behind("M").unwrap().is_empty());
    assert!(net.sources_of("H2").unwrap().is_empty(), "an open closure still stops the branch");
}

#[test]
fn in_a_ring_a_point_carries_only_what_it_alone_feeds() {
    // C runs from PoP through M and M2 to PoP2; H2 hangs on M, H3 on M2.
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "pop", c(0.0, 0.0))).unwrap();
    net.add(Element::point("PoP2", Role::Source, "pop", c(100.0, 0.0))).unwrap();
    net.add(Element::line("C", "fibre", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    for (m, h, b, x) in [("M", "H2", "B", 40.0), ("M2", "H3", "B2", 70.0)] {
        net.add(Element::point(m, Role::Device, "closure", c(x, 0.0))).unwrap();
        net.add(Element::line(b, "fibre", vec![c(x, 0.0), c(x, 20.0)])).unwrap();
        net.add(Element::point(h, Role::Consumer, "hüp", c(x, 20.0))).unwrap();
    }
    net.set_reach(Reach::new().through("closure"));
    assert_eq!(net.consumers_behind("M").unwrap(), ["H2"]);
    assert_eq!(net.consumers_behind("M2").unwrap(), ["H3"]);
    assert_eq!(net.consumers_behind("C").unwrap(), ["H2", "H3"]);
    assert_eq!(net.path_to_source("H3").unwrap().unwrap(), ["H3", "B2", "M2", "C", "PoP2"]);
}

/// A cable through two closures with a branch at each, a recorded tee between them and a tee beside it: once with
/// the closures passed through, once with the cable cut by hand into C#0, C#1, C#2.
fn closures(by_hand: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "pop", c(0.0, 0.0))).unwrap();
    let cable = [c(0.0, 0.0), c(30.0, 0.0), c(60.0, 0.0), c(90.0, 0.0)];
    if by_hand {
        for (k, w) in [(0, [cable[0], cable[1]]), (1, [cable[1], cable[2]]), (2, [cable[2], cable[3]])] {
            net.add(Element::line(format!("C#{k}"), "fibre", w.to_vec())).unwrap();
        }
    } else {
        net.add(Element::line("C", "fibre", cable.to_vec())).unwrap();
    }
    for (m, x) in [("M1", 30.0), ("M2", 60.0)] {
        net.add(Element::point(m, Role::Device, "closure", c(x, 0.0))).unwrap();
        net.add(Element::line(format!("B-{m}"), "fibre", vec![c(x, 0.0), c(x, 20.0)])).unwrap();
        net.add(Element::point(format!("H-{m}"), Role::Consumer, "hüp", c(x, 20.0))).unwrap();
    }
    net.add(Element::point("H", Role::Consumer, "hüp", c(90.0, 0.0))).unwrap();
    // A recorded tee at 45 m and one inferred beside the cable at 75 m.
    net.add(Element::line("R", "fibre", vec![c(45.0, -3.0), c(45.0, -20.0)])).unwrap();
    net.add(Element::point("H-R", Role::Consumer, "hüp", c(45.0, -20.0))).unwrap();
    net.add(Element::line("T", "fibre", vec![c(75.0, -0.5), c(75.0, -20.0)])).unwrap();
    net.add(Element::point("H-T", Role::Consumer, "hüp", c(75.0, -20.0)).with_weight(5)).unwrap();
    net.link("R", if by_hand { "C#1" } else { "C" }).unwrap();
    net.set_reach(Reach::new().through("closure").lines(1.0));
    net
}

#[test]
fn tracing_through_points_equals_lines_cut_by_hand() {
    for ring in [false, true] {
        let (mut net, mut cut) = (closures(false), closures(true));
        if ring {
            // A second source feeds the far end through the last house: a ring.
            for n in [&mut net, &mut cut] {
                n.add(Element::point("PoP2", Role::Source, "pop", c(120.0, 0.0))).unwrap();
                n.link("PoP2", "H").unwrap();
            }
        }
        same_traces(&net, &cut);
    }
    let net = closures(false);
    assert!(net.check().is_empty(), "{:?}", net.check());
    assert_eq!(net.path_to_source("H-T").unwrap().unwrap(), ["H-T", "T", "C", "M2", "C", "M1", "C", "PoP"]);
    assert_eq!(net.consumers_behind("M2").unwrap(), ["H", "H-M2", "H-T"]);
}

/// Paths, consumers behind and counts behind of `net` equal those of `cut`, its cable C cut by hand into C#0..C#2.
/// Without the whole cable: the consumers that lose every source once all three pieces are opened.
fn same_traces(net: &Network, cut: &Network) {
    let whole = |id: &str| if id.starts_with("C#") { "C" } else { id }.to_string();
    let mapped = |list: Vec<&str>| {
        let mut out: Vec<String> = Vec::new();
        for id in list.into_iter().map(whole) {
            if out.last() != Some(&id) {
                out.push(id);
            }
        }
        out
    };
    for e in net.elements().filter(|e| e.id != "C") {
        let id = e.id.as_str();
        assert_eq!(
            mapped(net.path_to_source(id).unwrap().unwrap()),
            mapped(cut.path_to_source(id).unwrap().unwrap()),
            "path from {id}"
        );
        assert_eq!(net.consumers_behind(id).unwrap(), cut.consumers_behind(id).unwrap(), "behind {id}");
        assert_eq!(net.count_behind(id).unwrap(), cut.count_behind(id).unwrap(), "count behind {id}");
    }
    let fed = |n: &Network| -> Vec<String> {
        n.elements()
            .filter(|e| e.role == Role::Consumer && !n.sources_of(&e.id).unwrap().is_empty())
            .map(|e| e.id.clone())
            .collect()
    };
    let mut without = cut.clone();
    for piece in ["C#0", "C#1", "C#2"] {
        without.set_open(piece, true).unwrap();
    }
    let still = fed(&without);
    let mut lost: Vec<String> = fed(cut).into_iter().filter(|id| !still.contains(id)).collect();
    lost.sort();
    assert_eq!(net.consumers_behind("C").unwrap(), lost);
    let weight: u64 = lost.iter().map(|id| u64::from(net.element(id).unwrap().weight)).sum();
    assert_eq!(net.count_behind("C").unwrap(), weight);
}

#[test]
fn points_on_lines_change_no_sources_and_no_questions() {
    // The same networks, the closures joined by a recorded link instead: no pieces, the same reach of every source.
    for open in [false, true] {
        let net = closure(open);
        let mut plain = closure(open);
        plain.set_reach(Reach::new());
        plain.link("M", "C").unwrap();
        let ids = |n: &Network| n.check().into_iter().map(|q| q.id).collect::<Vec<_>>();
        assert_eq!(ids(&net), ids(&plain));
        for e in net.elements() {
            assert_eq!(net.sources_of(&e.id).unwrap(), plain.sources_of(&e.id).unwrap(), "{}", e.id);
        }
    }
}

// Sites within a distance.

/// PoP and OLT 2 mm apart, a cable F ending 1.5 m before them, a house at its other end.
fn pop_site(reach: Reach) -> Network {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "pop", c(0.0, 0.0))).unwrap();
    net.add(Element::point("OLT", Role::Device, "olt", c(0.0, 0.002))).unwrap();
    net.add(Element::line("F", "fibre", vec![c(1.5, 0.0), c(50.0, 0.0)])).unwrap();
    net.add(Element::point("H", Role::Consumer, "hüp", c(50.0, 0.0))).unwrap();
    net.set_reach(reach);
    net
}

#[test]
fn a_line_end_within_reach_of_a_site_joins_every_point_of_it() {
    let net = pop_site(Reach::new().object("pop", 3.0).sites(0.01));
    assert!(net.check().is_empty(), "{:?}", net.check());
    let at_f = net.neighbours("F").unwrap();
    assert_eq!(at_f.len(), 3);
    assert!(matches!(at_f[0], ("H", Basis::Inferred(Evidence::Touch))));
    assert!(
        matches!(at_f[1], ("OLT", Basis::Inferred(Evidence::NearObject { metres })) if (metres - 1.5).abs() < 0.01)
    );
    assert!(matches!(at_f[2], ("PoP", Basis::Inferred(Evidence::NearObject { metres })) if *metres == 1.5));
    assert_eq!(net.sites(), [["OLT", "PoP"]]);
}

#[test]
fn a_line_end_touching_one_point_of_a_site_joins_every_point_of_it() {
    let mut net = pop_site(Reach::new().sites(0.01));
    net.add(Element::line("G", "fibre", vec![c(0.0, 0.002), c(0.0, 30.0)])).unwrap();
    let at_g = net.neighbours("G").unwrap();
    assert!(at_g.contains(&("OLT", &Basis::Inferred(Evidence::Touch))));
    assert!(at_g.contains(&("PoP", &Basis::Inferred(Evidence::NearObject { metres: 0.002 }))));
}

#[test]
fn a_line_end_reaching_a_site_and_another_object_is_a_question() {
    let mut net = pop_site(Reach::new().object("pop", 3.0).sites(0.01));
    net.add(Element::point("K", Role::Device, "pop", c(2.5, 1.0))).unwrap();
    let q = net.check().into_iter().find(|q| q.id == "several-candidates:F:start").unwrap();
    assert_eq!(q.elements, ["F", "K", "PoP"]);
}

#[test]
fn without_sites_a_line_end_joins_the_one_object_in_reach() {
    let net = pop_site(Reach::new().object("pop", 3.0));
    let at_f: Vec<_> = net.neighbours("F").unwrap().into_iter().map(|n| n.0).collect();
    assert_eq!(at_f, ["H", "PoP"]);
    assert!(net.sites().is_empty());
}

#[test]
fn a_row_of_more_points_than_candidates_is_no_site() {
    let mut net = Network::new();
    for k in 0..=CANDIDATES {
        net.add(Element::point(format!("P{k}"), Role::Device, "pop", c(k as f64 * 0.005, 0.0))).unwrap();
    }
    net.add(Element::line("F", "fibre", vec![c(0.0, 0.0), c(0.0, 50.0)])).unwrap();
    net.set_reach(Reach::new().sites(0.01));
    assert!(net.sites().is_empty());
    assert!(net.check().iter().any(|q| q.id == "several-candidates:F:start"));
    assert!(net.connections().is_empty());
}

#[test]
fn a_separated_member_of_a_site_is_not_joined() {
    let mut net = pop_site(Reach::new().object("pop", 3.0).sites(0.01));
    net.separate("F", "OLT").unwrap();
    let at_f: Vec<_> = net.neighbours("F").unwrap().into_iter().map(|n| n.0).collect();
    assert_eq!(at_f, ["H", "PoP"]);
}

// Sources at one site.

/// PoP and its handover point UeP 5 mm apart, both sources; a cable C from 1.5 m before them to a home H.
fn site_of_sources(sites: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::point("PoP", Role::Source, "source", c(0.0, 0.0))).unwrap();
    net.add(Element::point("UeP", Role::Source, "source", c(0.005, 0.0))).unwrap();
    net.add(Element::point("H", Role::Consumer, "entry", c(80.0, 0.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(1.5, 0.0), c(80.0, 0.0)])).unwrap();
    let reach = Reach::new().object("source", 3.0);
    net.set_reach(if sites { reach.sites(0.01) } else { reach });
    net
}

#[test]
fn the_sources_of_one_site_are_one_feed() {
    let net = site_of_sources(true);
    assert!(net.check().is_empty(), "{:?}", net.check());
    let feeders = net.feeders();
    assert_eq!(feeders.len(), 1);
    assert_eq!(feeders[0].sources, ["PoP", "UeP"]);
    assert!(feeders[0].is_complete());
    // What hangs on the site hangs on each of its sources.
    for source in ["PoP", "UeP"] {
        assert_eq!(net.consumers_behind(source).unwrap(), ["H"], "{source}");
        assert_eq!(net.count_behind(source).unwrap(), 1, "{source}");
    }
    assert_eq!(net.sources_of("H").unwrap(), ["PoP", "UeP"]);
    assert_eq!(net.path_to_source("H").unwrap().unwrap(), ["H", "C", "PoP"]);
}

#[test]
fn a_source_elsewhere_in_the_part_still_asks() {
    let mut net = site_of_sources(true);
    net.add(Element::line("C2", "cable", vec![c(80.0, 0.0), c(160.0, 0.0)])).unwrap();
    net.add(Element::point("S2", Role::Source, "source", c(160.0, 0.0))).unwrap();
    let q = net.check().into_iter().find(|q| q.id == "several-sources:PoP").unwrap();
    assert_eq!(q.elements, ["PoP", "S2", "UeP"]);
    assert_eq!(q.consumers, 1);
    // S2 still feeds H without the site.
    assert!(net.consumers_behind("PoP").unwrap().is_empty());
    assert_eq!(net.count_behind("UeP").unwrap(), 0);
}

#[test]
fn without_sites_two_sources_still_ask() {
    let mut net = site_of_sources(false);
    net.link("C", "PoP").unwrap();
    net.link("C", "UeP").unwrap();
    assert_eq!(ids(&net.check()), ["several-sources:PoP"]);
}

#[test]
fn a_loose_end_in_a_part_with_one_feed_leaves_no_one_in_doubt() {
    let mut net = site_of_sources(true);
    net.add(Element::line("L", "cable", vec![c(80.0, 0.0), c(80.0, 30.0)])).unwrap();
    let questions = net.check();
    assert_eq!(ids(&questions), ["loose-end:L:end"]);
    assert_eq!(questions[0].consumers, 0);
}

#[test]
fn an_open_source_at_a_site_counts_with_it() {
    let mut net = site_of_sources(true);
    net.set_open("UeP", true).unwrap();
    assert!(net.check().is_empty(), "{:?}", net.check());
    assert_eq!(net.count_behind("UeP").unwrap(), 1);
    assert_eq!(net.count_behind("PoP").unwrap(), 1);
}

/// A transfer point drawn open, a cable, a house.
fn open_source() -> Network {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "transfer", c(0.0, 0.0)).with_open(true)).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(10.0, 0.0)])).unwrap();
    net.add(Element::point("H", Role::Consumer, "house", c(10.0, 0.0))).unwrap();
    net.set_reach(Reach::new());
    net
}

#[test]
fn an_open_source_feeds_in_check_as_in_tracing() {
    let net = open_source();
    assert_eq!(net.sources_of("H").unwrap(), ["S"]);
    assert!(net.check().is_empty(), "{:?}", net.check());
    let feeders = net.feeders();
    assert_eq!(feeders.len(), 1);
    assert_eq!(feeders[0].sources, ["S"]);
    assert!(feeders[0].is_complete());
}

#[test]
fn an_open_and_a_closed_source_beside_one_part_ask() {
    let mut net = open_source();
    net.add(Element::point("T", Role::Source, "station", c(20.0, 0.0))).unwrap();
    net.add(Element::line("C2", "cable", vec![c(10.0, 0.0), c(20.0, 0.0)])).unwrap();
    let q = net.check().into_iter().find(|q| q.kind == QuestionKind::SeveralSources).unwrap();
    // Named by the closed source in the part; it lists the open one beside it too.
    assert_eq!(q.id, "several-sources:T");
    assert_eq!(q.elements, ["S", "T"]);
    assert_eq!(q.consumers, 1);
    assert!(!net.feeders()[0].is_complete());
}

#[test]
fn two_open_sources_alone_beside_a_part_ask_and_accepting_settles_it() {
    let mut net = open_source();
    net.add(Element::point("T", Role::Source, "transfer", c(20.0, 0.0)).with_open(true)).unwrap();
    net.add(Element::line("C2", "cable", vec![c(10.0, 0.0), c(20.0, 0.0)])).unwrap();
    let q = net.check().into_iter().find(|q| q.kind == QuestionKind::SeveralSources).unwrap();
    assert_eq!(q.elements, ["S", "T"]);
    assert_eq!(q.id, "several-sources:C", "fed only from beside: named by its first element");
    net.accept("several-sources:C").unwrap();
    assert!(net.check().is_empty(), "{:?}", net.check());
}

#[test]
fn an_open_source_between_two_parts_gives_each_its_own_question() {
    // Found by the generated networks: both parts named their question after the open source between them.
    let mut net = Network::new();
    net.add(Element::point("A", Role::Source, "transfer", c(0.0, 0.0)).with_open(true)).unwrap();
    for (k, x) in [(1, 30.0), (2, -30.0)] {
        net.add(Element::line(format!("C{k}"), "cable", vec![c(0.0, 0.0), c(x, 0.0)])).unwrap();
        net.add(Element::point(format!("S{k}"), Role::Source, "station", c(x, 0.0))).unwrap();
    }
    net.set_reach(Reach::new());
    let ids: Vec<String> = net.check().into_iter().map(|q| q.id).collect();
    assert_eq!(ids, ["several-sources:S1", "several-sources:S2"]);
}

#[test]
fn an_open_source_joined_to_nothing_asks_nothing() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "transfer", c(0.0, 0.0)).with_open(true)).unwrap();
    assert!(net.check().is_empty());
    assert!(net.feeders().is_empty());
}

#[test]
fn an_open_and_a_closed_source_at_one_site_are_one_feed() {
    let mut net = site_of_sources(true);
    net.set_open("PoP", true).unwrap();
    assert!(net.check().is_empty(), "{:?}", net.check());
    assert!(net.feeders()[0].is_complete());
}

#[test]
fn two_sites_of_sources_in_one_part_ask() {
    let mut net = site_of_sources(true);
    net.add(Element::point("S2", Role::Source, "source", c(160.0, 0.0))).unwrap();
    net.add(Element::point("S3", Role::Source, "source", c(160.0, 0.005))).unwrap();
    net.add(Element::line("C2", "cable", vec![c(80.0, 0.0), c(158.5, 0.0)])).unwrap();
    let q = net.check().into_iter().find(|q| q.kind == QuestionKind::SeveralSources).unwrap();
    assert_eq!(q.id, "several-sources:PoP");
    assert_eq!(q.elements, ["PoP", "S2", "S3", "UeP"]);
    assert_eq!(net.sites(), [["PoP", "UeP"], ["S2", "S3"]]);
}

#[test]
fn a_crowd_of_sources_is_no_site_and_asks() {
    let mut net = Network::new();
    for k in 0..=CANDIDATES {
        net.add(Element::point(format!("P{k}"), Role::Source, "source", c(k as f64 * 0.005, 0.0))).unwrap();
    }
    net.add(Element::line("F", "fibre", vec![c(0.0, 1.0), c(0.0, 50.0)])).unwrap();
    for k in 0..=CANDIDATES {
        net.link("F", &format!("P{k}")).unwrap();
    }
    net.set_reach(Reach::new().sites(0.01));
    assert!(net.sites().is_empty());
    assert!(net.check().iter().any(|q| q.id == "several-sources:P0"), "{:?}", net.check());
}

#[test]
fn a_site_of_two_sources_traces_as_one_source() {
    // PoP (and UeP) — F through closure M — H1, a branch B at M to H2, and a ring R from H2 back to the site.
    let build = |both: bool| {
        let mut net = Network::new();
        net.add(Element::point("PoP", Role::Source, "source", c(0.0, 0.0))).unwrap();
        let role = if both { Role::Source } else { Role::Device };
        net.add(Element::point("UeP", role, "source", c(0.0, 0.005))).unwrap();
        net.add(Element::point("M", Role::Device, "closure", c(50.0, 0.0))).unwrap();
        net.add(Element::point("H1", Role::Consumer, "entry", c(100.0, 0.0))).unwrap();
        net.add(Element::point("H2", Role::Consumer, "entry", c(50.0, 40.0)).with_weight(3)).unwrap();
        net.add(Element::line("F", "fibre", vec![c(1.5, 0.0), c(100.0, 0.0)])).unwrap();
        net.add(Element::line("B", "fibre", vec![c(50.0, 0.0), c(50.0, 40.0)])).unwrap();
        net.add(Element::line("R", "fibre", vec![c(50.0, 40.0), c(0.0, 40.0), c(0.0, 1.5)])).unwrap();
        net.set_reach(Reach::new().object("source", 3.0).sites(0.01).through("closure"));
        net
    };
    let (two, one) = (build(true), build(false));
    assert!(two.check().is_empty(), "{:?}", two.check());
    for e in one.elements().filter(|e| e.id != "UeP") {
        let id = e.id.as_str();
        assert_eq!(two.path_to_source(id).unwrap(), one.path_to_source(id).unwrap(), "{id}");
        assert_eq!(two.consumers_behind(id).unwrap(), one.consumers_behind(id).unwrap(), "{id}");
        assert_eq!(two.count_behind(id).unwrap(), one.count_behind(id).unwrap(), "{id}");
    }
    assert_eq!(two.count_behind("UeP").unwrap(), two.count_behind("PoP").unwrap());
    assert_eq!(two.count_behind("PoP").unwrap(), 4);
}

#[cfg(feature = "serde")]
#[test]
fn sparse_reach_settings() {
    use serde_json::{from_value, json, to_value};
    for (reach, wire) in [
        (Reach::new(), json!({})),
        (Reach::new().lines(0.), json!({"lines":0.0})),
        (
            Reach::new().object("joint", 0.).sites(0.01).lines(1.).through("tap"),
            json!({"objects":{"joint":0.0},"sites":0.01,"lines":1.0,"through":["tap"]}),
        ),
    ] {
        assert_eq!(to_value(&reach).unwrap(), wire);
        assert_eq!(from_value::<Reach>(wire).unwrap(), reach);
    }
    let off = from_value::<Reach>(json!({"lines":null,"sites":null})).unwrap();
    let mut n = Network::new();
    n.add(Element::line("main", "line", vec![c(-2., 0.), c(2., 0.)])).unwrap();
    n.add(Element::line("tap", "line", vec![c(0., 0.), c(0., 2.)])).unwrap();
    n.set_reach(off);
    assert_eq!(n.connection_count(), 0);
    n.set_reach(from_value(json!({"lines":0})).unwrap());
    assert_eq!(n.basis("main", "tap").unwrap(), Some(&Basis::Inferred(Evidence::NearLine { metres: 0. })));
}

#[cfg(feature = "serde")]
#[test]
fn reach_input_bounds() {
    use serde_json::{from_value, json};
    for d in [-1., 300_000_001.] {
        for wire in [json!({"objects":{"joint":d}}), json!({"lines":d}), json!({"sites":d})] {
            assert!(from_value::<Reach>(wire.clone()).is_err(), "{wire}");
        }
    }
    assert!(from_value::<Reach>(json!({"site":1})).is_err());
    let mut net = Network::new();
    net.add(Element::point("A", Role::Device, "joint", c(1., 1.))).unwrap();
    net.add(Element::point("B", Role::Device, "joint", c(1.0005, 1.))).unwrap();
    for d in [0., 1e-20, utilnet::TOUCH] {
        let reach = from_value::<Reach>(json!({"sites":d})).unwrap();
        assert_eq!(reach, Reach::new().sites(d));
        net.set_reach(reach);
        assert_eq!(net.sites(), [["A", "B"]]);
    }
}

#[test]
fn unused_reach_kinds_do_not_change_inference() {
    let mut net = feeder(true);
    let mut settings = reach();
    net.set_reach(settings.clone());
    let pairs = net.connections();
    let questions = net.check();
    for i in 0..2000 {
        settings = settings.object(format!("unused-{i}"), 3e8);
    }
    net.set_reach(settings);
    assert_eq!(net.connections(), pairs);
    assert_eq!(net.check(), questions);
}
