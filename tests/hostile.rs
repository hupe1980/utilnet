//! Inputs from files nobody vouches for: absurd lengths, stacked elements, degenerate shapes, control characters.

use std::time::{Duration, Instant};

use utilnet::{Basis, CANDIDATES, Coord, Element, Error, Evidence, Network, QuestionKind, Reach, Role};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

/// Debug builds are slower; the bounds are for a release build and generous here.
fn limit(release: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) { release * 10 } else { release })
}

#[test]
fn a_line_across_the_whole_range_is_cheap() {
    let mut net = Network::new();
    net.add(Element::line("Huge", "x", vec![c(-1e8, -1e8), c(1e8, 1e8)])).unwrap();
    net.add(Element::line("A", "cable", vec![c(10.0, 0.0), c(1000.0, 0.0)])).unwrap();
    net.add(Element::line("B", "cable", vec![c(500.0, 0.3), c(500.0, 50.0)])).unwrap();
    let start = Instant::now();
    net.set_reach(Reach::new().lines(0.5));
    net.check();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    assert!(matches!(net.neighbours("B").unwrap()[..], [("A", Basis::Inferred(Evidence::NearLine { .. }))]));
}

#[test]
fn a_long_diagonal_is_found_in_the_middle() {
    let mut net = Network::new();
    net.add(Element::line("L", "x", vec![c(0.0, 0.0), c(1e7, 1e7)])).unwrap();
    net.add(Element::line("M", "x", vec![c(5e6, 5e6 + 0.2), c(0.0, 1e7)])).unwrap();
    net.set_reach(Reach::new().lines(0.5));
    assert_eq!(net.neighbours("M").unwrap()[0].0, "L");
}

#[test]
fn stacked_points_make_short_questions() {
    let mut net = Network::new();
    for k in 0..2000 {
        net.add(Element::point(format!("K{k}"), Role::Device, "cabinet", c(0.0, 0.0))).unwrap();
        net.add(Element::line(format!("C{k}"), "cable", vec![c(0.0, 0.0), c(100.0, k as f64)])).unwrap();
    }
    let start = Instant::now();
    net.set_reach(Reach::new().object("cabinet", 1.0));
    let questions = net.check();
    assert!(start.elapsed() < limit(5000), "{:?}", start.elapsed());
    assert!(net.connections().is_empty());
    let several: Vec<_> =
        questions.iter().filter(|q| matches!(q.kind, QuestionKind::SeveralCandidates { .. })).collect();
    assert_eq!(several.len(), 2000);
    assert!(several.iter().all(|q| q.elements.len() == 1 + CANDIDATES));
}

#[test]
fn a_crowd_of_line_ends_is_a_question_and_a_joint_is_not() {
    let star = |n: usize| {
        let mut net = Network::new();
        for k in 0..n {
            let angle = k as f64;
            net.add(Element::line(
                format!("C{k:02}"),
                "cable",
                vec![c(0.0, 0.0), c(angle.cos() * 50.0, angle.sin() * 50.0)],
            ))
            .unwrap();
        }
        net.set_reach(Reach::new());
        net
    };
    let joint = star(3);
    assert_eq!(joint.connections().len(), 3);

    let crowd = star(20);
    assert!(crowd.connections().is_empty());
    let questions = crowd.check();
    for k in 0..20 {
        let q = questions.iter().find(|q| q.id == format!("several-candidates:C{k:02}:start")).unwrap();
        assert_eq!(q.elements.len(), 1 + CANDIDATES);
    }
}

#[test]
fn degenerate_inputs_do_not_panic() {
    let mut empty = Network::new();
    empty.set_reach(Reach::new());
    assert!(empty.check().is_empty());
    assert!(empty.feeders().is_empty());

    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0)).with_open(true)).unwrap();
    net.add(Element::line("Zero", "x", vec![c(5.0, 5.0), c(5.0, 5.0)])).unwrap();
    net.add(Element::line("Loop", "x", vec![c(0.0, 0.0), c(10.0, 0.0), c(0.0, 0.0)])).unwrap();
    net.add(Element::container("T", "trench", vec![c(0.0, 0.0), c(0.0, 0.0)])).unwrap();
    for reach in [
        Reach::new().object("station", f64::NAN).lines(f64::INFINITY),
        Reach::new().object("station", -1.0).lines(f64::NEG_INFINITY),
        Reach::new().object("x", f64::INFINITY),
    ] {
        net.set_reach(reach.clone());
        net.check();
        net.feeders();
        for id in ["S", "Zero", "Loop", "T"] {
            net.sources_of(id).unwrap();
            net.path_to_source(id).unwrap();
            net.consumers_behind(id).unwrap();
        }
    }
    assert_eq!(net.sources_of("S").unwrap(), ["S"]);
}

#[test]
fn control_characters_are_escaped_in_text() {
    let id = "C\u{1b}[2J\nforged";
    let mut net = Network::new();
    net.add(Element::line(id, "cable", vec![c(0.0, 0.0), c(10.0, 0.0)])).unwrap();
    net.set_reach(Reach::new());
    let text: String = net.check().iter().map(|q| q.to_string()).collect::<Vec<_>>().join("|");
    assert!(!text.chars().any(char::is_control), "{text:?}");
    assert!(text.contains(r"C\u{1b}[2J\nforged"), "{text}");
    let error = Error::UnknownId(id.into()).to_string();
    assert!(!error.chars().any(char::is_control), "{error:?}");
    // The id itself is the caller's data and stays as given.
    assert!(net.check().iter().any(|q| q.elements[0] == id));
}

#[test]
fn counting_behind_every_element_is_near_linear() {
    // A chain of 50,000 cables, each with a house: listing behind every element would return 1.25 billion ids.
    let n = 50_000;
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    for k in 0..n {
        let x = k as f64 * 10.0;
        net.add(Element::line(format!("C{k:05}"), "cable", vec![c(x, 0.0), c(x + 10.0, 0.0)])).unwrap();
        net.add(Element::line(format!("L{k:05}"), "service", vec![c(x + 10.0, 0.0), c(x + 10.0, 5.0)]))
            .unwrap();
        net.add(Element::point(format!("H{k:05}"), Role::Consumer, "house", c(x + 10.0, 5.0))).unwrap();
    }
    net.set_reach(Reach::new());
    let ids: Vec<String> = net.elements().map(|e| e.id.clone()).collect();
    let start = Instant::now();
    let total: u64 = ids.iter().map(|id| net.count_behind(id).unwrap()).sum();
    assert!(start.elapsed() < limit(5000), "{:?}", start.elapsed());
    // The station carries every house, cable k the houses from k on, each service and house its own.
    assert_eq!(total, n + n * (n + 1) / 2 + 2 * n);
}

#[test]
fn replaying_ten_thousand_answers_is_cheap() {
    // 10,000 cables that end nowhere: 20,000 loose ends and 10,000 parts without a source.
    let mut net = Network::new();
    for k in 0..10_000 {
        let x = k as f64 * 10.0;
        net.add(Element::line(format!("C{k:05}"), "cable", vec![c(x, 0.0), c(x + 5.0, 0.0)])).unwrap();
    }
    net.set_reach(Reach::new());
    let saved: Vec<String> = (0..10_000).map(|k| format!("loose-end:C{k:05}:start")).collect();
    let start = Instant::now();
    for (k, id) in saved.iter().enumerate() {
        net.accept(id).unwrap();
        // A reviewer looks at the list now and then.
        if k % 100 == 0 {
            net.check();
        }
    }
    let left = net.check().len();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    assert_eq!(left, 20_000);
    assert_eq!(net.accepted().len(), 10_000);
}

#[test]
fn a_long_line_with_many_points_on_it_is_cheap() {
    // 100,000 vertices, a passed-through point on every tenth: each point measures only the segments in its cells.
    let mut net = Network::new();
    let vertices: Vec<Coord> =
        (0..100_000).map(|k| c(k as f64, if k % 2 == 0 { 0.0 } else { 0.0001 })).collect();
    net.add(Element::line("L", "cable", vertices)).unwrap();
    for k in (5..100_000).step_by(10) {
        net.add(Element::point(format!("J{k}"), Role::Device, "joint", c(k as f64, 0.0))).unwrap();
    }
    let start = Instant::now();
    net.set_reach(Reach::new().through("joint").lines(1.0));
    let questions = net.check();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    assert_eq!(net.neighbours("L").unwrap().len(), 10_000);
    assert_eq!(questions.len(), 3, "two loose ends and no source");
}

#[test]
fn a_site_of_thousands_of_points_is_a_short_question() {
    let mut net = Network::new();
    for k in 0..10_000 {
        net.add(Element::point(format!("P{k}"), Role::Device, "pop", c(0.0, 0.0))).unwrap();
    }
    net.add(Element::line("F", "fibre", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    let start = Instant::now();
    net.set_reach(Reach::new().sites(0.01));
    let questions = net.check();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    let q = questions.iter().find(|q| q.id == "several-candidates:F:start").unwrap();
    assert_eq!(q.elements.len(), 1 + CANDIDATES);
    assert!(net.connections().is_empty());
}

#[test]
fn a_lattice_of_points_at_the_site_distance_is_cheap() {
    // 100,000 points 9 mm apart: one crowd, no site, found in time proportional to the points.
    let mut net = Network::new();
    for k in 0..100_000 {
        let at = c((k % 316) as f64 * 0.009, (k / 316) as f64 * 0.009);
        net.add(Element::point(format!("P{k}"), Role::Device, "pop", at)).unwrap();
    }
    net.add(Element::line("F", "fibre", vec![c(0.0, 0.0), c(-50.0, 0.0)])).unwrap();
    let start = Instant::now();
    net.set_reach(Reach::new().sites(0.01));
    let questions = net.check();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    assert!(net.sites().is_empty());
    assert!(questions.iter().any(|q| q.id == "several-candidates:F:start"));
}

#[test]
fn absurd_site_distances_are_bounded() {
    for metres in [f64::NAN, -1.0, f64::INFINITY, 1e300] {
        let mut net = Network::new();
        for k in 0..10_000 {
            let at = c((k * 7919 % 10_007) as f64, (k * 104_729 % 10_009) as f64);
            net.add(Element::point(format!("P{k}"), Role::Device, "pop", at)).unwrap();
        }
        net.add(Element::point("A", Role::Device, "pop", c(-100.0, 0.0))).unwrap();
        net.add(Element::point("B", Role::Device, "pop", c(-100.0, 0.0005))).unwrap();
        let start = Instant::now();
        net.set_reach(Reach::new().sites(metres));
        let sites = net.sites();
        assert!(start.elapsed() < limit(1000), "{metres}: {:?}", start.elapsed());
        // NaN and negative are 1 mm: only A and B; the huge ones make everything one crowd.
        let expected: Vec<Vec<&str>> =
            if metres.is_nan() || metres < 1.0 { vec![vec!["A", "B"]] } else { vec![] };
        assert_eq!(sites, expected, "{metres}");
    }
}

#[test]
fn ten_thousand_sites_of_eight_sources_are_cheap() {
    let mut net = Network::new();
    for s in 0..10_000 {
        let x = s as f64 * 100.0;
        for k in 0..8 {
            net.add(Element::point(format!("S{s}-{k}"), Role::Source, "source", c(x, k as f64 * 0.001)))
                .unwrap();
        }
        net.add(Element::line(format!("C{s}"), "cable", vec![c(x + 1.0, 0.0), c(x + 50.0, 0.0)])).unwrap();
        net.add(Element::point(format!("H{s}"), Role::Consumer, "house", c(x + 50.0, 0.0))).unwrap();
    }
    let start = Instant::now();
    net.set_reach(Reach::new().object("source", 2.0).sites(0.01));
    let questions = net.check();
    let total: u64 = net.elements().map(|e| net.count_behind(&e.id).unwrap()).sum();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    assert!(questions.is_empty(), "{:?}", &questions[..1]);
    // Each house is behind its cable, itself and each of the eight sources of its site.
    assert_eq!(total, 10_000 * 10);
}

#[test]
fn tracing_a_long_line_through_many_points_with_many_tees_is_cheap() {
    // 100,000 vertices, a closure on every tenth, a tee beside every tenth between them, a house on each.
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    let vertices: Vec<Coord> = (0..100_000).map(|k| c(k as f64, 0.0)).collect();
    net.add(Element::line("L", "cable", vertices)).unwrap();
    for k in (5..100_000).step_by(10) {
        net.add(Element::point(format!("J{k}"), Role::Device, "joint", c(k as f64, 0.0))).unwrap();
        let x = (k + 3) as f64;
        net.add(Element::line(format!("T{k}"), "cable", vec![c(x, 0.5), c(x, 10.0)])).unwrap();
        net.add(Element::point(format!("H{k}"), Role::Consumer, "house", c(x, 10.0))).unwrap();
    }
    let start = Instant::now();
    net.set_reach(Reach::new().through("joint").lines(1.0));
    let questions = net.check();
    let total: u64 = net.elements().map(|e| net.count_behind(&e.id).unwrap()).sum();
    let path = net.path_to_source("H99995").unwrap().unwrap();
    assert!(start.elapsed() < limit(1500), "{:?}", start.elapsed());
    assert_eq!(questions.len(), 1, "the far end of L: {questions:?}");
    assert_eq!(path.len(), 4 + 2 * 10_000, "{:?}", &path[..6]);
    assert_eq!(net.count_behind("J5").unwrap(), 10_000);
    assert!(total > 0);
}

#[test]
fn the_largest_weights_do_not_overflow() {
    let mut net = Network::new();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(10.0, 0.0)])).unwrap();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("K", Role::Device, "cabinet", c(10.0, 0.0))).unwrap();
    for k in 0..1000 {
        let at = c(10.0, 10.0 + k as f64 * 10.0);
        net.add(Element::line(format!("D{k}"), "cable", vec![c(10.0, 0.0), at])).unwrap();
        net.add(Element::point(format!("H{k}"), Role::Consumer, "house", at).with_weight(u32::MAX)).unwrap();
    }
    let all = 1000 * u64::from(u32::MAX);
    net.set_reach(Reach::new());
    assert_eq!(net.count_behind("C").unwrap(), all);
    net.separate("C", "S").unwrap();
    assert_eq!(net.check().iter().map(|q| q.consumers).max(), Some(all));
}

#[test]
fn a_question_with_no_elements_displays_without_panicking() {
    use utilnet::Question;
    let kinds = [
        QuestionKind::LooseEnd { end: utilnet::LineEnd::Start },
        QuestionKind::SeveralCandidates {
            end: utilnet::LineEnd::End,
            reason: utilnet::Ambiguity::MultipleTargets,
            total: 0,
            candidates: vec![],
        },
        QuestionKind::NoSource,
        QuestionKind::SeveralSources,
        QuestionKind::ShorterThanEnds { recorded: 1.0, ends: 2.0 },
        QuestionKind::MixedFeeders { labels: vec![] },
    ];
    for kind in kinds {
        let q = Question { id: "q".into(), kind, elements: vec![], at: None, consumers: 0 };
        assert!(q.to_string().starts_with("q:"), "{q}");
    }
}

#[test]
fn a_survey_of_stacked_points_and_crowded_ends_is_bounded() {
    let mut net = Network::new();
    for k in 0..10_000 {
        net.add(Element::point(format!("P{k}"), Role::Device, "joint", c(0.0, 0.0))).unwrap();
    }
    for k in 0..1_000 {
        let a = k as f64 * std::f64::consts::TAU / 1000.0;
        let at = c(0.5 * a.cos(), 0.5 * a.sin());
        net.add(Element::line(format!("L{k}"), "cable", vec![at, c(at.x * 200.0, at.y * 200.0)])).unwrap();
    }
    let t = Instant::now();
    let survey = net.survey(1e300);
    assert!(t.elapsed() < limit(1000), "{:?}", t.elapsed());
    assert_eq!(survey.len(), 2000);
    let start = &survey[0];
    let joints: Vec<&str> =
        start.nearest.iter().filter(|n| n.kind == "joint").map(|n| n.id.as_str()).collect();
    assert_eq!(joints, ["P0"], "one entry per kind, ties by id");
}
