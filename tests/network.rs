//! Invented networks: a low-voltage feeder between two stations and a small fibre network.

use utilnet::{Basis, Coord, Element, Error, Evidence, Network, Question, QuestionKind, Reach, Role};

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
    let mut out: Vec<String> =
        net.check().into_iter().filter(|q| q.kind == QuestionKind::LooseEnd).map(|q| q.id).collect();
    out.sort();
    out
}

#[test]
fn a_feeder_with_an_open_point() {
    let mut net = feeder(true);
    net.connect(&reach());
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
    net.connect(&reach());
    let questions = net.check();
    assert_eq!(ids(&questions), ["several-sources:S1"]);
    assert_eq!(questions[0].elements, ["S1", "S2"]);
    assert_eq!(questions[0].kind, QuestionKind::SeveralSources);
    assert_eq!(questions[0].consumers, 2);
}

#[test]
fn without_reach_cables_stop_short() {
    let mut net = feeder(true);
    net.connect(&Reach::new());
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
    net.connect(&reach());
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
    net.connect(&Reach::new());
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
    net.connect(&reach());
    assert_eq!(ids(&net.check()), ["no-source:K2"]);
    let c1: Vec<_> = net.neighbours("C1").unwrap();
    assert!(c1.contains(&("K1", &Basis::Recorded)));
    assert_eq!(c1.len(), 2);
    // Inferred connections are replaced on the next run, recorded ones stay.
    net.connect(&Reach::new());
    assert_eq!(net.neighbours("C1").unwrap(), [("K1", &Basis::Recorded)]);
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
    net.connect(&Reach::new());
    let neighbours: Vec<&str> = net.neighbours("C").unwrap().into_iter().map(|n| n.0).collect();
    assert_eq!(neighbours, ["K1", "K2", "T1", "T2"]);
    // The tees' own ends at C are covered; their other ends are loose.
    assert_eq!(net.neighbours("T1").unwrap(), [("C", &Basis::Recorded)]);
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

    net.connect(&Reach::new());
    assert_eq!(
        loose_ends(&net),
        ["loose-end:A:end", "loose-end:B:start", "loose-end:D:end", "loose-end:D:start"]
    );
    net.connect(&Reach::new().lines(0.5));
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
        net.connect(&Reach::new().lines(0.5));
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
    net.connect(&Reach::new());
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

    net.connect(&Reach::new());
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
    net.connect(&reach());
    assert_eq!(net.consumers_behind("C4").unwrap(), ["H1", "H2"]);

    // A new house on C5's end: seen at once, unfed until it is joined.
    net.add(Element::point("H3", Role::Consumer, "house", c(130.0, 41.0))).unwrap();
    assert!(net.sources_of("H3").unwrap().is_empty());
    assert_eq!(net.count_behind("H3").unwrap(), 0);
    assert!(net.check().iter().any(|q| q.id == "no-source:H3"));
    assert!(net.feeders().iter().any(|f| f.id == "H3" && f.sources.is_empty()));
    assert_eq!(net.consumers_behind("C4").unwrap(), ["H1", "H2"]);
    // A new house on C5's end, joined by recording.
    net.link("H3", "C5").unwrap();
    assert_eq!(net.consumers_behind("C4").unwrap(), ["H1", "H2", "H3"]);

    // Connecting again without reach cuts C4 off at the cabinet.
    net.connect(&Reach::new());
    assert!(net.consumers_behind("C4").unwrap().is_empty());
    assert_eq!(net.path_to_source("H1").unwrap(), None);
}

#[cfg(feature = "serde")]
#[test]
fn questions_as_json() {
    let mut net = feeder(true);
    net.connect(&Reach::new());
    let question = net.check().into_iter().find(|q| q.id == "loose-end:C1:start").unwrap();
    let json = serde_json::to_string(&question).unwrap();
    assert_eq!(
        json,
        r#"{"id":"loose-end:C1:start","kind":"LooseEnd","elements":["C1"],"at":{"x":1.5,"y":0.0},"consumers":0}"#
    );
    let reach: Reach = serde_json::from_str(&serde_json::to_string(&reach()).unwrap()).unwrap();
    assert_eq!(reach, self::reach());
}

#[test]
fn counts_match_the_lists() {
    for open in [true, false] {
        let mut net = feeder(open);
        net.connect(&reach());
        for e in net.elements().map(|e| e.id.clone()).collect::<Vec<_>>() {
            assert_eq!(net.count_behind(&e).unwrap(), net.consumers_behind(&e).unwrap().len(), "{e}");
        }
    }
}
