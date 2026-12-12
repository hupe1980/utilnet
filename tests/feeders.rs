//! Feeders, and the feeder the export states as a second opinion.

use utilnet::{Coord, Element, Network, QuestionKind, Reach, Role};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

/// A street from the station at the origin along one axis: cable sections of 30 m, and at each joint a service cable
/// of 10 m to a house. Every element states `label`, if given.
fn street(net: &mut Network, name: &str, sections: usize, north: bool, label: Option<&str>) {
    let at = |along: f64, across: f64| if north { c(across, along) } else { c(along, across) };
    let mut add = |e: Element| net.add(if let Some(l) = label { e.with_feeder(l) } else { e }).unwrap();
    for k in 1..=sections {
        let (a, b) = ((k - 1) as f64 * 30.0, k as f64 * 30.0);
        add(Element::line(format!("C{name}{k}"), "cable", vec![at(a, 0.0), at(b, 0.0)]));
        add(Element::line(format!("L{name}{k}"), "service", vec![at(b, 0.0), at(b, 10.0)]));
        add(Element::point(format!("H{name}{k}"), Role::Consumer, "house", at(b, 10.0)));
    }
}

fn town(north: usize, east: usize, labels: bool, wrong_join: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    street(&mut net, "N", north, true, labels.then_some("N"));
    street(&mut net, "E", east, false, labels.then_some("E"));
    if wrong_join {
        // A cable from the north street's end to the east street's end, as an export might draw by mistake.
        net.add(Element::line("W", "cable", vec![c(0.0, north as f64 * 30.0), c(east as f64 * 30.0, 0.0)]))
            .unwrap();
    }
    net.set_reach(Reach::new());
    net
}

#[test]
fn two_streets_from_one_station_are_two_feeders() {
    let net = town(3, 2, false, false);
    let feeders = net.feeders();
    assert_eq!(feeders.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["CE1", "CN1"]);
    for f in &feeders {
        assert_eq!(f.sources, ["S"]);
        assert!(f.is_complete(), "{f:?}");
    }
    // Nearest to the source first; each element after one it hangs on.
    assert_eq!(feeders[0].elements, ["CE1", "CE2", "LE1", "HE1", "LE2", "HE2"]);
}

#[test]
fn a_ring_behind_one_station_is_one_feeder() {
    let net = town(3, 2, false, true);
    let feeders = net.feeders();
    assert_eq!(feeders.len(), 1);
    assert_eq!(feeders[0].elements.len(), 16);
    assert!(feeders[0].is_complete());
    assert!(net.consumers_behind("CN1").unwrap().is_empty());
}

#[test]
fn a_loose_end_blocks_its_feeder_and_an_unfed_part_has_no_source() {
    let mut net = town(3, 2, false, false);
    net.add(Element::line("Z", "cable", vec![c(10.0, 90.0), c(10.0, 120.0)])).unwrap();
    net.add(Element::line("U", "cable", vec![c(500.0, 0.0), c(510.0, 0.0)])).unwrap();
    net.add(Element::point("HU", Role::Consumer, "house", c(510.0, 0.0))).unwrap();
    net.set_reach(Reach::new());
    let feeders = net.feeders();
    let north = feeders.iter().find(|f| f.id == "CN1").unwrap();
    assert!(!north.is_complete());
    assert_eq!(north.questions, ["loose-end:Z:end"]);
    let unfed = feeders.iter().find(|f| f.id == "HU").unwrap();
    assert!(unfed.sources.is_empty());
    assert_eq!(unfed.questions, ["loose-end:U:start", "no-source:HU"]);
    assert!(feeders.iter().find(|f| f.id == "CE1").unwrap().is_complete());
}

#[test]
fn open_and_closed_points_bound_feeders() {
    let build = |open: bool| {
        let mut net = Network::new();
        net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
        net.add(Element::point("S2", Role::Source, "station", c(100.0, 0.0))).unwrap();
        net.add(Element::point("X", Role::Device, "switch", c(50.0, 0.0)).with_open(open)).unwrap();
        net.add(Element::line("C1", "cable", vec![c(0.0, 0.0), c(50.0, 0.0)])).unwrap();
        net.add(Element::line("C2", "cable", vec![c(50.0, 0.0), c(100.0, 0.0)])).unwrap();
        net.set_reach(Reach::new());
        net
    };
    let open = build(true).feeders();
    assert_eq!(open.len(), 2);
    assert!(open.iter().all(|f| f.open_points == ["X"] && f.is_complete()));
    assert_eq!(open[1].sources, ["S2"]);

    let closed = build(false).feeders();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].sources, ["S1", "S2"]);
    assert_eq!(closed[0].questions, ["several-sources:S1"]);
    assert!(!closed[0].is_complete());
}

#[test]
fn two_sources_joined_directly() {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("S2", Role::Source, "station", c(9.0, 0.0))).unwrap();
    net.link("S1", "S2").unwrap();
    assert_eq!(net.check()[0].id, "several-sources:S1");
    assert!(net.feeders().is_empty());
}

#[test]
fn a_wrong_join_shows_as_mixed_feeders() {
    let net = town(3, 2, true, true);
    let questions = net.check();
    assert_eq!(questions.len(), 1, "{questions:?}");
    let q = &questions[0];
    assert_eq!(q.id, "mixed-feeders:CE1");
    assert_eq!(q.kind, QuestionKind::MixedFeeders { labels: vec![("N".into(), 9), ("E".into(), 6)] });
    assert_eq!(q.elements, ["CE1", "CE2", "HE1", "HE2", "LE1", "LE2"]);
    assert_eq!(q.consumers, 2);
    assert_eq!(net.feeders()[0].questions, ["mixed-feeders:CE1"]);
    assert_eq!(
        q.to_string(),
        "mixed-feeders:CE1: one feeder, stated as N (9), E (6); 6 element(s) disagree, among them CE1"
    );

    // The sound town raises nothing.
    assert!(town(3, 2, true, false).check().is_empty());
}

#[test]
fn without_a_majority_every_labelled_element_is_named() {
    let net = town(2, 2, true, true);
    let q = &net.check()[0];
    assert_eq!(q.kind, QuestionKind::MixedFeeders { labels: vec![("E".into(), 6), ("N".into(), 6)] });
    assert_eq!(q.elements.len(), 12);
    assert_eq!(q.consumers, 4);
}

#[test]
fn unlabelled_elements_and_sources_do_not_count() {
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0)).with_feeder("other")).unwrap();
    street(&mut net, "N", 2, true, Some("N"));
    net.add(Element::line("CX", "cable", vec![c(0.0, 60.0), c(0.0, 90.0)])).unwrap();
    net.add(Element::point("HX", Role::Consumer, "house", c(0.0, 90.0))).unwrap();
    net.set_reach(Reach::new());
    assert!(net.check().is_empty(), "{:?}", net.check());
}

#[test]
fn a_wrong_label_counts_the_consumers_behind_it_once() {
    // One street of five sections; the second and fourth cables state another feeder. Behind the second hang four
    // houses, the fourth's two among them: four consumers in doubt, not six and not none.
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", c(0.0, 0.0))).unwrap();
    for k in 1..=5 {
        let (a, b) = ((k - 1) as f64 * 30.0, k as f64 * 30.0);
        let label = if k == 2 || k == 4 { "E" } else { "N" };
        net.add(Element::line(format!("C{k}"), "cable", vec![c(a, 0.0), c(b, 0.0)]).with_feeder(label))
            .unwrap();
        net.add(Element::line(format!("L{k}"), "service", vec![c(b, 0.0), c(b, 10.0)]).with_feeder("N"))
            .unwrap();
        net.add(Element::point(format!("H{k}"), Role::Consumer, "house", c(b, 10.0))).unwrap();
    }
    net.set_reach(Reach::new());
    let q = &net.check()[0];
    assert_eq!(q.elements, ["C2", "C4"]);
    assert_eq!(q.consumers, 4);
    assert_eq!(q.consumers, net.count_behind("C2").unwrap());
}

#[test]
fn a_feeder_from_two_sources_at_one_site_is_complete() {
    let mut net = Network::new();
    net.add(Element::point("T1", Role::Source, "transformer", c(0.0, 0.0))).unwrap();
    net.add(Element::point("T2", Role::Source, "transformer", c(0.0, 0.004))).unwrap();
    street(&mut net, "E", 3, false, None);
    net.set_reach(Reach::new().sites(0.01));
    let feeders = net.feeders();
    assert_eq!(feeders.len(), 1);
    assert_eq!(feeders[0].sources, ["T1", "T2"]);
    assert!(feeders[0].is_complete(), "{:?}", feeders[0]);
}
