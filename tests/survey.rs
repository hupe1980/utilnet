//! The survey of line ends: how far lines stop from what lies around them, per kind. It joins and changes nothing.

use utilnet::{Coord, Element, EndSurvey, LineEnd, Near, Nearest, Network, Reach, Role};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

/// (id, near, metres) of an end's entries.
fn listed(end: &EndSurvey) -> Vec<(&str, Near, f64)> {
    end.nearest.iter().map(|n: &Nearest| (n.id.as_str(), n.near, n.metres)).collect()
}

fn end<'a>(survey: &'a [EndSurvey], line: &str, which: LineEnd) -> &'a EndSurvey {
    survey.iter().find(|s| s.line == line && s.end == which).unwrap()
}

// User story 1: how far cables stop, per kind.

#[test]
fn an_end_lists_the_nearest_point_of_each_kind_nearest_first() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(-1.5, 0.0))).unwrap();
    net.add(Element::point("K", Role::Device, "cabinet", c(0.0, 7.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    let survey = net.survey(10.0);
    assert_eq!(survey.len(), 2);
    let start = end(&survey, "C", LineEnd::Start);
    assert_eq!(start.at, c(0.0, 0.0));
    assert_eq!(listed(start), [("S", Near::Point, 1.5), ("K", Near::Point, 7.0)]);
    assert_eq!(start.nearest[0].kind, "station");
}

#[test]
fn of_two_points_of_one_kind_only_the_nearer_is_listed() {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(-4.0, 0.0))).unwrap();
    net.add(Element::point("S2", Role::Source, "station", c(-2.0, 0.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    assert_eq!(listed(end(&net.survey(10.0), "C", LineEnd::Start)), [("S2", Near::Point, 2.0)]);
}

#[test]
fn an_end_meeting_another_cables_end_lists_it_at_zero() {
    let mut net = Network::new();
    net.add(Element::line("A", "cable", vec![c(0.0, 0.0), c(50.0, 0.0)])).unwrap();
    net.add(Element::line("B", "cable", vec![c(50.0, 0.0), c(100.0, 0.0)])).unwrap();
    let survey = net.survey(1.0);
    assert_eq!(listed(end(&survey, "A", LineEnd::End)), [("B", Near::LineEnd, 0.0), ("B", Near::Line, 0.0)]);
    assert_eq!(
        listed(end(&survey, "B", LineEnd::Start)),
        [("A", Near::LineEnd, 0.0), ("A", Near::Line, 0.0)]
    );
}

#[test]
fn an_end_beside_another_cable_lists_that_line() {
    let mut net = Network::new();
    net.add(Element::line("M", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    net.add(Element::line("T", "service", vec![c(50.0, 0.3), c(50.0, 30.0)])).unwrap();
    let survey = net.survey(1.0);
    let start = end(&survey, "T", LineEnd::Start);
    assert_eq!(start.nearest.len(), 1);
    assert_eq!(start.nearest[0].id, "M");
    assert_eq!(start.nearest[0].near, Near::Line);
    assert!((start.nearest[0].metres - 0.3).abs() < 1e-12);
    assert_eq!(start.nearest[0].kind, "cable");
}

#[test]
fn an_end_with_nothing_near_is_listed_empty() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(-20.0, 0.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    let survey = net.survey(5.0);
    assert_eq!(survey.len(), 2);
    assert!(survey.iter().all(|s| s.nearest.is_empty()));
}

// Edge cases.

#[test]
fn a_lines_own_ends_are_never_listed_but_a_ring_of_two_lines_is() {
    let mut net = Network::new();
    // One line closed on itself.
    net.add(Element::line("R", "cable", vec![c(0.0, 0.0), c(10.0, 0.0), c(10.0, 10.0), c(0.0, 0.0)]))
        .unwrap();
    // Two lines closing a ring.
    net.add(Element::line("A", "cable", vec![c(100.0, 0.0), c(110.0, 0.0)])).unwrap();
    net.add(Element::line("B", "cable", vec![c(110.0, 0.0), c(110.0, 10.0), c(100.0, 0.0)])).unwrap();
    let survey = net.survey(1.0);
    assert!(end(&survey, "R", LineEnd::Start).nearest.is_empty());
    assert!(end(&survey, "R", LineEnd::End).nearest.is_empty());
    assert_eq!(end(&survey, "A", LineEnd::Start).nearest[0].id, "B");
    assert_eq!(end(&survey, "B", LineEnd::End).nearest[0].id, "A");
}

#[test]
fn a_point_at_exactly_the_distance_is_listed_and_beyond_it_not() {
    let mut net = Network::new();
    net.add(Element::point("IN", Role::Device, "cabinet", c(-2.0, 0.0))).unwrap();
    net.add(Element::point("OUT", Role::Device, "joint", c(0.0, 2.000001))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    assert_eq!(listed(end(&net.survey(2.0), "C", LineEnd::Start)), [("IN", Near::Point, 2.0)]);
}

#[test]
fn containers_are_neither_surveyed_nor_listed_and_open_points_are() {
    let mut net = Network::new();
    net.add(Element::container("T", "trench", vec![c(-1.0, -1.0), c(101.0, -1.0)])).unwrap();
    net.add(Element::point("X", Role::Device, "switch", c(-0.5, 0.0)).with_open(true)).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    let survey = net.survey(5.0);
    assert_eq!(survey.len(), 2, "the trench is not surveyed");
    assert_eq!(listed(end(&survey, "C", LineEnd::Start)), [("X", Near::Point, 0.5)]);
}

#[test]
fn the_distance_is_clamped() {
    let mut net = Network::new();
    net.add(Element::point("P", Role::Device, "joint", c(0.0005, 0.0))).unwrap();
    net.add(Element::point("FAR", Role::Device, "cabinet", c(-150.0, 0.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(1000.0, 0.0)])).unwrap();
    for metres in [f64::NAN, -1.0, 0.0, 1e-9] {
        assert_eq!(
            listed(end(&net.survey(metres), "C", LineEnd::Start)),
            [("P", Near::Point, 0.0005)],
            "{metres}"
        );
    }
    for metres in [1e300, f64::INFINITY] {
        let survey = net.survey(metres);
        let start = end(&survey, "C", LineEnd::Start);
        assert!(start.nearest.iter().all(|n| n.id != "FAR"), "beyond 100 m: {metres}");
    }
}

#[test]
fn ties_go_by_id() {
    let mut net = Network::new();
    net.add(Element::point("K2", Role::Device, "cabinet", c(-1.0, 0.0))).unwrap();
    net.add(Element::point("K1", Role::Device, "cabinet", c(0.0, 1.0))).unwrap();
    net.add(Element::point("J", Role::Device, "joint", c(0.0, -1.0))).unwrap();
    net.add(Element::line("C", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    assert_eq!(
        listed(end(&net.survey(2.0), "C", LineEnd::Start)),
        [("K1", Near::Point, 1.0), ("J", Near::Point, 1.0)]
    );
}

#[test]
fn answers_and_reach_do_not_change_the_survey() {
    let mut net = street();
    let before = net.survey(5.0);
    net.set_reach(Reach::new().object("cabinet", 2.0).object("station", 2.0).sites(0.5).lines(0.5));
    net.separate("C1", "K1").unwrap();
    net.link_by("C3", "K2", "answer").unwrap();
    net.set_open("K2", true).unwrap();
    assert_eq!(net.survey(5.0), before);
}

// User story 2: the counts trasse's `look` shows.

/// A station and two cabinets; seven cables: two meet end to end, three stop near a cabinet or the station, two stray.
///
/// ```text
/// S ·1.5· C1 ──── C2(touches C1) ····· K1(0.4 from C3) ·· K2(1.9 from C4)    C5, C6 stray, C7 2 m from S
/// ```
fn street() -> Network {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("K1", Role::Device, "cabinet", c(200.0, 0.0))).unwrap();
    net.add(Element::point("K2", Role::Device, "cabinet", c(400.0, 0.0))).unwrap();
    net.add(Element::line("C1", "cable", vec![c(1.5, 0.0), c(100.0, 0.0)])).unwrap();
    net.add(Element::line("C2", "cable", vec![c(100.0, 0.0), c(150.0, 50.0)])).unwrap();
    net.add(Element::line("C3", "cable", vec![c(200.4, 0.0), c(300.0, 30.0)])).unwrap();
    net.add(Element::line("C4", "cable", vec![c(400.0, 1.9), c(400.0, 100.0)])).unwrap();
    net.add(Element::line("C5", "cable", vec![c(600.0, 0.0), c(700.0, 0.0)])).unwrap();
    net.add(Element::line("C6", "cable", vec![c(800.0, 0.0), c(900.0, 0.0)])).unwrap();
    net.add(Element::line("C7", "cable", vec![c(0.0, -2.0), c(0.0, -100.0)])).unwrap();
    net
}

#[test]
fn the_counts_of_look_come_from_the_survey() {
    let survey = street().survey(5.0);
    assert_eq!(survey.len(), 14);
    let touching =
        survey.iter().filter(|s| s.nearest.iter().any(|n| n.near == Near::LineEnd && n.metres <= 0.001));
    assert_eq!(touching.count(), 2, "C1's end and C2's start");
    let near_station_or_cabinet = survey
        .iter()
        .filter(|s| s.nearest.iter().any(|n| n.near == Near::Point && n.metres <= 2.0))
        .map(|s| s.line.as_str())
        .collect::<Vec<_>>();
    assert_eq!(near_station_or_cabinet, ["C1", "C3", "C4", "C7"]);
    let stray = survey.iter().filter(|s| s.nearest.is_empty()).count();
    assert_eq!(stray, 14 - 2 - 4, "every other end has nothing within 5 m");
}

#[test]
fn surveying_changes_no_answer() {
    let mut net = street();
    net.set_reach(Reach::new().object("cabinet", 2.0).object("station", 2.0));
    let before = (net.connections(), net.check(), net.feeders());
    let _ = net.survey(100.0);
    assert_eq!((net.connections(), net.check(), net.feeders()), before);
}

#[test]
fn exact_stack_representatives_are_local_to_the_survey() {
    let build = |reverse| {
        let mut net = Network::new();
        net.add(Element::line("L", "line", vec![c(0., 0.), c(10., 0.)])).unwrap();
        let mut points =
            [("z", "joint", 0.), ("a", "joint", -0.), ("b", "station", 0.), ("w", "joint", 9.9999)];
        if reverse {
            points.reverse();
        }
        for (id, kind, x) in points {
            net.add(Element::point(id, Role::Device, kind, c(x, 0.))).unwrap();
        }
        let results = net.survey(12.);
        assert_eq!(listed(&results[0]), [("a", Near::Point, 0.), ("b", Near::Point, 0.)]);
        assert_eq!(results[1].nearest[0].id, "w");
        let question = net.check().into_iter().find(|q| q.id == "several-candidates:L:start").unwrap();
        assert_eq!(question.elements, ["L", "a", "b", "z"]);
        results
    };
    assert_eq!(build(false), build(true));
}
