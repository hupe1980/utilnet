//! Answers: accepted questions, separated pairs and open points, kept across changes and replayed.

use utilnet::{Basis, Coord, Element, Error, Evidence, Network, QuestionKind, Reach, Role};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

fn ids(net: &Network) -> Vec<String> {
    net.check().into_iter().map(|q| q.id).collect()
}

fn asks(net: &Network, id: &str) -> bool {
    net.check().iter().any(|q| q.id == id)
}

/// A station, a cable to cabinet K1 that stops 1.5 m short of it, a second cabinet K2 that may or may not be in reach,
/// a house behind K1, and a cable C9 that ends nowhere.
fn street(k2_near: bool) -> (Network, Reach) {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::line("C1", "cable", vec![c(0.0, 0.0), c(98.5, 0.0)])).unwrap();
    net.add(Element::point("K1", Role::Device, "cabinet", c(100.0, 0.0))).unwrap();
    let k2 = if k2_near { c(98.5, 1.0) } else { c(300.0, 0.0) };
    net.add(Element::point("K2", Role::Device, "cabinet", k2)).unwrap();
    net.add(Element::line("C2", "cable", vec![c(100.0, 0.0), c(100.0, 30.0)])).unwrap();
    net.add(Element::point("H1", Role::Consumer, "house", c(100.0, 30.0))).unwrap();
    net.add(Element::line("C9", "cable", vec![c(0.0, 0.0), c(0.0, -40.0)])).unwrap();
    let reach = Reach::new().object("cabinet", 2.0);
    net.set_reach(reach.clone());
    (net, reach)
}

// Accept.

#[test]
fn an_accepted_question_is_no_longer_asked_and_the_others_keep_their_consumers() {
    let (mut net, _) = street(false);
    let before = net.check();
    assert!(asks(&net, "loose-end:C9:end"));
    net.accept("loose-end:C9:end").unwrap();
    let after = net.check();
    assert!(!asks(&net, "loose-end:C9:end"));
    assert_eq!(net.accepted(), ["loose-end:C9:end"]);
    let kept: Vec<_> = before.into_iter().filter(|q| q.id != "loose-end:C9:end").collect();
    assert_eq!(after, kept);
}

#[test]
fn an_id_the_check_does_not_ask_is_refused_and_nothing_is_recorded() {
    let (mut net, _) = street(false);
    for id in ["loose-end:C9:start", "loose-end:C99:end", "", "loose-end:C9:end\n\x1b[2J"] {
        let err = net.accept(id).unwrap_err();
        assert_eq!(err, Error::UnknownQuestion(id.to_string()));
        assert!(!err.to_string().contains(['\n', '\x1b']), "{err}");
    }
    assert!(net.accepted().is_empty());
    // Inference needs no call: a fresh network asks about its line ends at once.
    let mut fresh = Network::new();
    fresh.add(Element::line("C9", "cable", vec![c(0.0, 0.0), c(0.0, -40.0)])).unwrap();
    fresh.accept("loose-end:C9:end").unwrap();
}

#[test]
fn reopening_asks_again_and_says_whether_anything_changed() {
    let (mut net, _) = street(false);
    net.accept("loose-end:C9:end").unwrap();
    net.accept("loose-end:C9:end").unwrap();
    assert_eq!(net.accepted(), ["loose-end:C9:end"]);
    assert!(net.reopen("loose-end:C9:end"));
    assert!(!net.reopen("loose-end:C9:end"));
    assert!(asks(&net, "loose-end:C9:end"));
    assert!(net.accepted().is_empty());
}

#[test]
fn an_acceptance_outlives_its_cause_until_reopened() {
    let (mut net, _) = street(false);
    net.accept("loose-end:C9:end").unwrap();
    net.add(Element::point("H9", Role::Consumer, "house", c(0.0, -40.0))).unwrap();
    assert!(!asks(&net, "loose-end:C9:end"));
    assert_eq!(net.accepted(), ["loose-end:C9:end"]);
    assert!(net.reopen("loose-end:C9:end"));
    assert!(!asks(&net, "loose-end:C9:end"), "the cause is gone");
}

#[test]
fn accepted_and_asked_together_are_every_question() {
    let (mut net, _) = street(false);
    let mut all = ids(&net);
    assert!(all.len() >= 2, "{all:?}");
    for id in all.iter().step_by(2) {
        net.accept(id).unwrap();
    }
    let mut seen = ids(&net);
    seen.extend(net.accepted().into_iter().map(String::from));
    seen.sort();
    all.sort();
    assert_eq!(seen, all);
}

#[test]
fn answers_replayed_on_the_same_data_in_another_order_give_the_same_answers() {
    let (mut net, reach) = street(true);
    net.separate("C1", "K2").unwrap();
    net.set_open("K2", true).unwrap();
    for id in ids(&net) {
        net.accept(&id).unwrap();
    }
    assert!(net.check().is_empty());

    let mut elements: Vec<Element> = net.elements().cloned().collect();
    for e in &mut elements {
        e.open = false;
    }
    elements.reverse();
    let mut again = Network::new();
    for e in elements {
        again.add(e).unwrap();
    }
    for (a, b) in net.separations() {
        again.separate(b, a).unwrap();
    }
    again.set_reach(reach.clone());
    again.set_open("K2", true).unwrap();
    for id in net.accepted() {
        again.accept(id).unwrap();
    }
    assert_eq!(again.connections(), net.connections());
    assert_eq!(again.check(), net.check());
    assert_eq!(again.feeders(), net.feeders());
    assert_eq!(again.accepted(), net.accepted());
    assert_eq!(again.separations(), net.separations());
}

// Separate.

#[test]
fn a_separated_join_goes_at_once_and_never_comes_back() {
    let (mut net, _) = street(false);
    assert_eq!(net.neighbours("C1").unwrap()[0].0, "K1");
    net.separate("K1", "C1").unwrap();
    assert!(net.neighbours("C1").unwrap().iter().all(|n| n.0 != "K1"));
    assert_eq!(net.separations(), [("C1", "K1")]);
    for _ in 0..2 {
        assert!(net.neighbours("C1").unwrap().iter().all(|n| n.0 != "K1"));
        assert!(asks(&net, "loose-end:C1:end"), "{:?}", ids(&net));
    }
}

#[test]
fn with_one_candidate_ruled_out_the_end_joins_the_other_with_its_evidence() {
    let (mut net, _) = street(true);
    assert!(asks(&net, "several-candidates:C1:end"));
    net.separate("C1", "K2").unwrap();
    assert!(!asks(&net, "several-candidates:C1:end"));
    assert_eq!(
        net.neighbours("C1").unwrap()[0],
        ("K1", &Basis::Inferred(Evidence::NearObject { metres: 1.5 }))
    );
    assert_eq!(net.consumers_behind("C1").unwrap(), ["H1"]);
}

#[test]
fn the_later_of_link_and_separate_wins() {
    let (mut net, _) = street(false);
    net.link("C9", "K2").unwrap();
    net.separate("C9", "K2").unwrap();
    assert!(net.neighbours("C9").unwrap().iter().all(|n| n.0 != "K2"));
    net.link("K2", "C9").unwrap();
    assert!(net.separations().is_empty());
    assert!(net.neighbours("C9").unwrap().contains(&("K2", &Basis::Recorded { by: None })));
}

#[test]
fn a_separated_pair_leaves_the_rest_of_a_joint() {
    let mut net = Network::new();
    for (id, to) in [("A", c(-10.0, 0.0)), ("B", c(10.0, 0.0)), ("C", c(0.0, 10.0))] {
        net.add(Element::line(id, "cable", vec![c(0.0, 0.0), to])).unwrap();
    }
    assert_eq!(net.connections().len(), 3);
    net.separate("A", "B").unwrap();
    let pairs: Vec<(String, String)> = net.connections().into_iter().map(|c| (c.a, c.b)).collect();
    assert_eq!(pairs, [("A".into(), "C".into()), ("B".into(), "C".into())]);
}

#[test]
fn separation_works_at_every_step_of_the_evidence() {
    // Touch: an end on a point, and the end with every candidate ruled out is a loose end.
    let mut net = Network::new();
    net.add(Element::point("P", Role::Device, "joint", c(10.0, 0.0))).unwrap();
    net.add(Element::line("L", "cable", vec![c(0.0, 0.0), c(10.0, 0.0)])).unwrap();
    net.add(Element::line("M", "cable", vec![c(10.5, -20.0), c(10.5, 20.0)])).unwrap();
    net.set_reach(Reach::new().lines(0.75));
    assert_eq!(net.neighbours("L").unwrap(), [("P", &Basis::Inferred(Evidence::Touch))]);
    net.separate("L", "P").unwrap();
    // With the point ruled out, the end stops 0.5 m beside cable M.
    assert_eq!(net.neighbours("L").unwrap(), [("M", &Basis::Inferred(Evidence::NearLine { metres: 0.5 }))]);
    net.separate("L", "M").unwrap();
    assert!(net.neighbours("L").unwrap().is_empty());
    assert!(asks(&net, "loose-end:L:end"));
}

#[test]
fn separation_is_refused_as_linking_is_and_needs_no_join() {
    let (mut net, _) = street(false);
    net.add(Element::container("D", "duct", vec![c(0.0, 0.0), c(50.0, 0.0)])).unwrap();
    assert_eq!(net.separate("C1", "X"), Err(Error::UnknownId("X".into())));
    assert_eq!(net.separate("C1", "C1"), Err(Error::ToItself("C1".into())));
    assert_eq!(net.separate("C1", "D"), Err(Error::NotConnectable("D".into())));
    let before = net.connections();
    net.separate("H1", "C9").unwrap();
    assert_eq!(net.connections(), before);
    assert_eq!(net.separations(), [("C9", "H1")]);
}

// Set open.

/// Two stations joined through switch SW; `services` houses hang on the joint K, and cable D ends loose.
fn meshed(services: usize) -> Network {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::point("S2", Role::Source, "station", c(300.0, 0.0))).unwrap();
    net.add(Element::point("K", Role::Device, "joint", c(100.0, 0.0))).unwrap();
    net.add(Element::point("SW", Role::Device, "switch", c(200.0, 0.0))).unwrap();
    net.add(Element::line("C1", "cable", vec![c(0.0, 0.0), c(100.0, 0.0)])).unwrap();
    net.add(Element::line("C2", "cable", vec![c(100.0, 0.0), c(200.0, 0.0)])).unwrap();
    net.add(Element::line("C3", "cable", vec![c(200.0, 0.0), c(300.0, 0.0)])).unwrap();
    net.add(Element::line("D", "cable", vec![c(100.0, 0.0), c(100.0, -50.0)])).unwrap();
    for k in 1..=services {
        let at = c(50.0 + 10.0 * k as f64, 50.0);
        net.add(Element::line(format!("L{k}"), "service", vec![c(100.0, 0.0), at])).unwrap();
        net.add(Element::point(format!("H{k}"), Role::Consumer, "house", at)).unwrap();
    }
    net.set_reach(Reach::new());
    net
}

#[test]
fn opening_the_switch_between_two_stations_answers_several_sources() {
    let mut net = meshed(2);
    net.accept("loose-end:D:end").unwrap();
    assert_eq!(ids(&net), ["several-sources:S1"]);
    assert_eq!(net.feeders().len(), 1);
    net.set_open("SW", true).unwrap();
    assert!(net.check().is_empty());
    let feeders = net.feeders();
    assert_eq!(feeders.len(), 2);
    assert!(feeders.iter().all(|f| f.open_points == ["SW"] && f.is_complete()), "{feeders:?}");
    assert_eq!(net.connections().len(), meshed(2).connections().len(), "connections stay");

    net.set_open("SW", false).unwrap();
    assert_eq!(ids(&net), ["several-sources:S1"]);
    assert_eq!(net.set_open("SW9", true), Err(Error::UnknownId("SW9".into())));
}

#[test]
fn a_source_set_open_stays_a_source() {
    let mut net = meshed(1);
    net.set_open("S2", true).unwrap();
    // Open, it still feeds what it is joined to: check says what tracing says.
    assert_eq!(net.sources_of("C3").unwrap(), ["S1", "S2"]);
    assert!(asks(&net, "several-sources:S1"));
    let q = net.check().into_iter().find(|q| q.id == "several-sources:S1").unwrap();
    assert_eq!(q.elements, ["S1", "S2"]);
}

// A meshed part is fed.

#[test]
fn an_accepted_several_sources_part_counts_as_fed() {
    let mut net = meshed(9);
    let loose = |net: &Network| net.check().into_iter().find(|q| q.id == "loose-end:D:end").unwrap();
    assert_eq!(loose(&net).consumers, 9);
    net.accept("several-sources:S1").unwrap();
    assert_eq!(loose(&net).consumers, 0);
    assert!(!net.feeders()[0].is_complete());

    net.accept("loose-end:D:end").unwrap();
    let feeders = net.feeders();
    assert_eq!(feeders.len(), 1);
    assert_eq!(feeders[0].sources, ["S1", "S2"]);
    assert!(feeders[0].is_complete());

    net.reopen("several-sources:S1");
    net.reopen("loose-end:D:end");
    assert_eq!(loose(&net).consumers, 9);
    assert!(matches!(net.check()[0].kind, QuestionKind::LooseEnd { .. }));
}

#[test]
fn an_accepted_meshed_part_leaves_no_one_in_doubt_on_mixed_feeders() {
    let mut net = meshed(1);
    net.accept("loose-end:D:end").unwrap();
    // C1 and K state feeder A, C2 and the service B: one feeder, two labels.
    let labels = [("C1", "A"), ("K", "A"), ("C2", "B"), ("L1", "B"), ("C3", "B")];
    let mut relabelled = Network::new();
    for e in net.elements() {
        let mut e = e.clone();
        if let Some((_, l)) = labels.iter().find(|(id, _)| *id == e.id) {
            e = e.with_feeder(*l);
        }
        relabelled.add(e).unwrap();
    }
    relabelled.set_reach(Reach::new());
    relabelled.accept("loose-end:D:end").unwrap();
    let mixed =
        |net: &Network| net.check().into_iter().find(|q| q.kind != QuestionKind::SeveralSources).unwrap();
    assert!(matches!(mixed(&relabelled).kind, QuestionKind::MixedFeeders { .. }));
    assert!(mixed(&relabelled).consumers > 0, "{:?}", mixed(&relabelled));
    relabelled.accept("several-sources:S1").unwrap();
    assert_eq!(mixed(&relabelled).consumers, 0, "an accepted mesh is fed: no one in doubt");
    relabelled.reopen("several-sources:S1");
    assert!(mixed(&relabelled).consumers > 0);
}

// Who recorded.

#[test]
fn a_link_says_who_recorded_it_and_the_later_link_wins() {
    let (mut net, _) = street(false);
    net.link_by("C9", "K2", "export").unwrap();
    net.link_by("K2", "C9", "answer:ana").unwrap();
    assert!(
        net.neighbours("C9").unwrap().contains(&("K2", &Basis::Recorded { by: Some("answer:ana".into()) }))
    );
    net.link_by("C2", "H9x", "x").unwrap_err();

    net.link_by("C9", "H1", "answer:ana").unwrap();
    net.separate("C9", "H1").unwrap();
    net.link("C9", "H1").unwrap();
    assert!(net.neighbours("C9").unwrap().contains(&("H1", &Basis::Recorded { by: None })));
}

#[cfg(feature = "serde")]
#[test]
fn who_recorded_survives_json() {
    let (mut net, _) = street(false);
    net.link_by("C9", "K2", "answer:ana").unwrap();
    for link in net.connections() {
        let json = serde_json::to_string(&link).unwrap();
        assert_eq!(serde_json::from_str::<utilnet::Connection>(&json).unwrap(), link, "{json}");
    }
    let json = serde_json::to_string(&net.connections().into_iter().find(|l| l.b == "K2").unwrap()).unwrap();
    assert!(json.contains(r#""by":"answer:ana""#), "{json}");
}

fn candidates(count: usize, reverse: bool) -> Network {
    let mut net = Network::new();
    net.add(Element::line("L:1", "line", vec![c(0., 0.), c(10., 0.)])).unwrap();
    for i in 0..count {
        let k = if reverse { count - 1 - i } else { i };
        net.add(Element::point(format!("K{k}"), Role::Consumer, "x", c(11., 0.))).unwrap();
    }
    net.set_reach(Reach::new().object("x", 2.));
    net
}

#[test]
fn bounded_evidence_survives_review() {
    use utilnet::{Ambiguity, Language, LineEnd, Near};
    let mut n = candidates(9, false);
    let id = "several-candidates:L:1:end";
    let get = |net: &Network| net.check().into_iter().find(|q| q.id == id).unwrap();
    let q = get(&n);
    assert_eq!(q, get(&candidates(9, true)));
    assert_eq!(q.key(), "several-candidates");
    assert_eq!(q.end(), Some(LineEnd::End));
    assert!(!q.impact_complete());
    let QuestionKind::SeveralCandidates { reason, total, candidates: hits, .. } = &q.kind else { panic!() };
    assert_eq!((*reason, *total, hits.len()), (Ambiguity::MultipleTargets, 9, 8));
    for (i, hit) in hits.iter().enumerate() {
        assert_eq!(hit.id, format!("K{i}"));
        assert_eq!((hit.near, hit.metres), (Near::Point, 1.));
    }
    assert!(q.message(Language::German).contains("8 von 9"));
    assert!(q.to_string().contains("8 of 9"));
    assert!(n.connections().is_empty());
    n.accept(id).unwrap();
    assert!(!asks(&n, id));
    assert!(n.reopen(id));
    assert_eq!(q, get(&n));
    let changed = get(&candidates(8, false));
    assert!(changed.impact_complete());
    assert_ne!(q.kind, changed.kind);
}

#[test]
fn candidate_classes_and_crowded_site() {
    use utilnet::{Ambiguity, Near};
    let mut n = Network::new();
    n.add(Element::line("L", "line", vec![c(0., 0.), c(10., 0.)])).unwrap();
    let mut many = n.clone();
    for i in 0..9 {
        n.add(Element::point(format!("P{i}"), Role::Device, "p", c(10. + i as f64 * 0.01, 0.))).unwrap();
        many.add(Element::line(format!("Z{i}"), "line", vec![c(10., 0.), c(20., i as f64)])).unwrap();
    }
    n.set_reach(Reach::new().sites(0.02));
    let mut lines = Network::new();
    lines.add(Element::line("L", "line", vec![c(0., 0.), c(10., 0.)])).unwrap();
    for x in [9., 11.] {
        lines.add(Element::line(x.to_string(), "t", vec![c(x, -5.), c(x, 5.)])).unwrap();
    }
    lines.set_reach(Reach::new().lines(1.));
    for (net, why, near, count) in [
        (n, Ambiguity::CrowdedSite, Near::Point, 1),
        (many, Ambiguity::TooManyEnds, Near::LineEnd, 9),
        (lines, Ambiguity::MultipleTargets, Near::Line, 2),
    ] {
        let q = net.check().into_iter().find(|q| q.id == "several-candidates:L:end").unwrap();
        assert_eq!(q.impact_complete(), count == 2);
        let QuestionKind::SeveralCandidates { reason, total, candidates, .. } = q.kind else { panic!() };
        assert_eq!((reason, total), (why, count));
        assert!(candidates.iter().all(|hit| hit.near == near));
    }
}

#[cfg(feature = "serde")]
#[test]
fn typed_questions_escape_text_without_changing_ids() {
    use utilnet::{Language, Question};
    let mut n = Network::new();
    for id in ["a", "b"] {
        n.add(Element::point(id, Role::Source, "s", c(0., 0.))).unwrap();
        let k = format!("{id}\n");
        n.add(Element::point(&k, Role::Device, "j", c(1., 0.)).with_feeder(id)).unwrap();
        n.link(id, &k).unwrap();
    }
    n.link("a\n", "b\n").unwrap();
    let mut other = candidates(9, false);
    other.add(Element::line("short\n", "c", vec![c(100., 0.), c(110., 0.)]).with_length(2.)).unwrap();
    let mut keys = std::collections::BTreeSet::new();
    for q in n.check().into_iter().chain(other.check()) {
        let value = serde_json::to_value(&q).unwrap();
        assert_eq!(value["kind"]["key"], q.key());
        assert_eq!(value.get("at").is_some(), q.at.is_some());
        keys.insert(q.key());
        assert_eq!(serde_json::from_value::<Question>(value).unwrap(), q);
        assert_ne!(q.to_string(), q.message(Language::German));
        for msg in [q.to_string(), q.message(Language::German)] {
            assert!(!msg.chars().any(char::is_control));
        }
    }
    assert_eq!(keys.len(), 6);
}

#[test]
fn review_saved_evidence() {
    use utilnet::Review::*;
    let get = |n: &Network| n.check().into_iter().find(|q| q.key() == "several-candidates").unwrap();
    let mut n = candidates(9, false);
    let partial = get(&n);
    n.accept(&partial.id).unwrap();
    assert_eq!(n.review(&partial), Incomplete);
    n.separate("L:1", "K8").unwrap();
    assert_eq!(n.review(&partial), Changed);
    let complete = get(&candidates(8, true));
    assert_eq!(n.review(&complete), Unchanged);
    assert_eq!(n.accepted(), [partial.id.as_str()]);
    assert!(!asks(&n, &partial.id));
    let mut moved = complete.clone();
    if let QuestionKind::SeveralCandidates { candidates, .. } = &mut moved.kind {
        candidates[7].metres += 0.0001;
    }
    assert_eq!(moved.to_string(), complete.to_string());
    assert_eq!(n.review(&moved), Changed);
    let mut weight = complete.clone();
    weight.consumers += 1;
    assert_eq!(n.review(&weight), Changed);
    n.set_reach(Reach::new());
    assert_eq!(n.review(&complete), Absent);
    assert!(n.reopen(&complete.id));
}

#[test]
fn review_mesh_ignores_only_its_own_acceptance() {
    use utilnet::Review::*;
    let mut n = Network::new();
    for id in ["A", "B"] {
        n.add(Element::point(id, Role::Source, "s", c(0., 0.))).unwrap();
    }
    n.add(Element::point("H", Role::Consumer, "h", c(2., 0.)).with_weight(7)).unwrap();
    n.add(Element::line("L", "line", vec![c(2., 0.), c(8., 0.)])).unwrap();
    for id in ["A", "B"] {
        n.link(id, "H").unwrap();
    }
    let questions = n.check();
    let mesh = questions.iter().find(|q| q.key() == "several-sources").unwrap();
    let end = questions.iter().find(|q| q.key() == "loose-end").unwrap();
    assert_eq!(end.consumers, 7);
    n.accept(&mesh.id).unwrap();
    assert_eq!(n.review(mesh), Unchanged);
    assert_eq!(n.review(end), Changed);
    assert_eq!(n.check()[0].consumers, 0);
    assert_eq!(n.accepted(), [mesh.id.as_str()]);
}

#[test]
fn limited_review_tracks_visibility_and_mesh_priority() {
    fn verify(net: &Network) {
        let all = net.check();
        for limit in [0, 1, 2, all.len(), usize::MAX] {
            assert_eq!(net.check_limit(limit), all[..all.len().min(limit)]);
            for offset in [0, 1, 2, all.len(), usize::MAX] {
                assert_eq!(
                    net.check_window(offset, limit),
                    all[offset.min(all.len())..offset.saturating_add(limit).min(all.len())]
                );
            }
        }
    }
    let mut net = meshed(4);
    net.add(Element::point("extra", Role::Consumer, "h", c(700., 0.)).with_weight(2)).unwrap();
    verify(&net);
    assert_eq!(net.check_limit(1)[0].consumers, 4);
    net.accept("several-sources:S1").unwrap();
    verify(&net);
    assert_eq!(net.check_limit(1)[0].id, "no-source:extra");
    net.accept("no-source:extra").unwrap();
    verify(&net);
    assert!(net.reopen("several-sources:S1"));
    verify(&net);
    net.set_open("SW", true).unwrap();
    verify(&net);
    assert!(net.reopen("no-source:extra"));
    verify(&net);
}
