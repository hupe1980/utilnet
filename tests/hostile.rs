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
    net.connect(&Reach::new().lines(0.5));
    net.check();
    assert!(start.elapsed() < limit(1000), "{:?}", start.elapsed());
    assert!(matches!(net.neighbours("B").unwrap()[..], [("A", Basis::Inferred(Evidence::NearLine { .. }))]));
}

#[test]
fn a_long_diagonal_is_found_in_the_middle() {
    let mut net = Network::new();
    net.add(Element::line("L", "x", vec![c(0.0, 0.0), c(1e7, 1e7)])).unwrap();
    net.add(Element::line("M", "x", vec![c(5e6, 5e6 + 0.2), c(0.0, 1e7)])).unwrap();
    net.connect(&Reach::new().lines(0.5));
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
    net.connect(&Reach::new().object("cabinet", 1.0));
    let questions = net.check();
    assert!(start.elapsed() < limit(5000), "{:?}", start.elapsed());
    assert!(net.connections().is_empty());
    let several: Vec<_> = questions.iter().filter(|q| q.kind == QuestionKind::SeveralCandidates).collect();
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
        net.connect(&Reach::new());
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
    empty.connect(&Reach::new());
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
        net.connect(&reach);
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
    net.connect(&Reach::new());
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
    net.connect(&Reach::new());
    let ids: Vec<String> = net.elements().map(|e| e.id.clone()).collect();
    let start = Instant::now();
    let total: usize = ids.iter().map(|id| net.count_behind(id).unwrap()).sum();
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
    net.connect(&Reach::new());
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
