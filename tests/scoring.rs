//! Independently counted held-out fixtures.
#[path = "../examples/scoring/mod.rs"]
mod scoring;
use scoring::*;
use utilnet::{InferenceScore as Counts, LineEnd};

#[test]
fn golden_counts() {
    let mut study = example();
    let result = study.score().unwrap();
    let [touch, reach] = result.total();
    assert_eq!((touch.tp, touch.fp, touch.missed, touch.unknown), (1, 0, 2, 0));
    assert_eq!((reach.tp, reach.fp, reach.missed, reach.unknown), (2, 1, 1, 1));
    assert_eq!(reach.precision(), Some(2. / 3.));
    assert_eq!(reach.recall(), Some(2. / 3.));
    assert_eq!(reach.judged(), Some(0.75));
    assert_eq!((touch.loose, touch.ambiguous, touch.ends), (5, 1, 7));
    assert_eq!((reach.loose, reach.ambiguous, reach.ends), (2, 1, 7));
    assert_eq!(reach.recorded, 1);
    study.groups.reverse();
    for g in &mut study.groups {
        g.elements.reverse();
        g.positive.extend(g.positive.clone().into_iter().map(|(a, b)| (b, a)));
    }
    assert_eq!(study.score().unwrap(), result);
}

#[test]
fn reject_leakage() {
    let mut study = example();
    study.calibration.push(study.groups[0].id.clone());
    assert_eq!(study.score().unwrap_err(), "duplicate or overlapping group");
    let mut study = example();
    study.groups[0].elements[0].feeder = Some("private-label".into());
    assert_eq!(study.score().unwrap_err(), "forbidden feeder label");
    let mut study = example();
    study.groups[0].negative.push(("a".into(), "a-target".into()));
    assert_eq!(study.score().unwrap_err(), "contradictory reference");
    let mut study = example();
    study.crs.clear();
    assert!(study.score().is_err());
}

#[test]
fn only_aggregate_output() {
    let mut study = example();
    study.groups[0].id = "SECRET".into();
    study.groups[0].positive.push(("SECRET".into(), "unknown".into()));
    study.groups[0].ends.insert(("SECRET".into(), LineEnd::End));
    let report = study.score().unwrap();
    assert_eq!(report.total()[0].excluded, 2);
    let output = report.to_string();
    for secret in ["SECRET", "a-target", "123456.75", "private-label", "EPSG"] {
        assert!(!output.contains(secret), "{output}");
    }
    let empty = Counts::default();
    assert_eq!((empty.precision(), empty.recall(), empty.judged()), (None, None, None));
    assert!(output.contains("n/a"));
    assert!(!output.contains("NaN"));
}

#[test]
fn recorded_contradictions_are_rejected() {
    let mut study = example();
    let g = &mut study.groups[0];
    let (a, b) = g.recorded[0].clone();
    g.positive.push((a.clone(), b.clone()));
    g.negative.push((b, a));
    assert_eq!(study.score().unwrap_err(), "contradictory reference");
}

#[test]
fn private_labels_and_review_state() {
    use utilnet::{Coord, Element, Network, ScoreError};
    let mut net = Network::new();
    let pair = [("private", "missing")];
    let error = net.score(&pair, &[("missing", "private")], &[]).unwrap_err();
    assert_eq!(error, ScoreError::Contradiction);
    let mut result = net.score(&pair, &[], &[]).unwrap();
    assert_eq!(result.excluded, 1);
    assert!(!format!("{error} {error:?} {result:?}").contains("private"));
    net.add(Element::line("private", "line", vec![Coord::new(0., 0.), Coord::new(1., 0.)])).unwrap();
    result = net.score(&[("private", "private")], &[], &[("private", LineEnd::Start); 2]).unwrap();
    assert_eq!((result.ends, result.loose, result.excluded), (1, 1, 1));
    net.accept("loose-end:private:start").unwrap();
    assert_eq!(net.score(&[], &[], &[]), Err(ScoreError::Reviewed));
    assert_eq!(net.accepted(), ["loose-end:private:start"]);
}

#[test]
fn recorded_labels_are_audited_apart_from_exclusions() {
    use utilnet::{Coord, Element, Network, Role};
    let mut net = Network::new();
    let route = vec![Coord::new(0., 0.), Coord::new(1., 0.)];
    net.add(Element::line("L", "line", route.clone())).unwrap();
    net.add(Element::container("D", "duct", route)).unwrap();
    net.add(Element::point("J", Role::Device, "joint", Coord::new(1., 0.))).unwrap();
    net.link("J", "L").unwrap();
    let score = net
        .score(
            &[("L", "J"), ("J", "L"), ("D", "J"), ("J", "D")],
            &[("L", "missing")],
            &[("J", LineEnd::Start), ("D", LineEnd::End)],
        )
        .unwrap();
    assert_eq!(score, Counts { recorded: 1, excluded: 4, ..Default::default() });
}
