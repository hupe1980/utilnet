//! References from names, including conflicts on misleading drawings.

use utilnet::{
    Ambiguity, Basis, Coord, Element, Error, Evidence, LineEnd, Network, QuestionKind, Reach, Role,
};

fn line(id: &str) -> Element {
    Element::line(id, "line", vec![Coord::new(0., 0.), Coord::new(10., 0.)])
}

fn point(id: &str, x: f64) -> Element {
    Element::point(id, Role::Device, "cabinet", Coord::new(x, 0.))
}

#[test]
fn recorded_then_named_then_position() -> Result<(), Error> {
    let mut net = Network::new();
    net.add(line("L"))?;
    net.add(point("A", 10.))?;
    net.add(point("B", 12.))?;
    net.add(point("C", 12.))?;
    net.set_reach(Reach::new().sites(0.1));
    assert_eq!(net.basis("L", "A")?, Some(&Basis::Inferred(Evidence::Touch)));
    net.name_end("L", LineEnd::End, "B", "to")?;
    let named = Basis::Inferred(Evidence::Named { field: "to".into() });
    assert_eq!(net.neighbours("L")?, [("B", &named)]);
    net.link("L", "A")?;
    assert_eq!(net.neighbours("L")?, [("A", &Basis::Recorded { by: None })]);
    net.separate("L", "A")?;
    assert_eq!(net.neighbours("L")?, [("B", &named)]);
    net.separate("B", "L")?;
    assert!(net.neighbours("L")?.is_empty());
    assert!(net.check().iter().any(|q| q.id == "loose-end:L:end"));
    Ok(())
}

#[test]
fn conflicting_names_never_guess() -> Result<(), Error> {
    let build = |reverse: bool| -> Result<Network, Error> {
        let mut net = Network::new();
        net.add(line("L"))?;
        let mut ids = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
        if reverse {
            ids.reverse();
        }
        for id in ids {
            net.add(point(id, 10.))?;
            net.name_end("L", LineEnd::End, id, "end_name")?;
            net.name_end("L", LineEnd::End, id, "another_name")?;
        }
        net.set_reach(Reach::new().sites(0.1));
        Ok(net)
    };
    let mut net = build(false)?;
    assert_eq!(net.check(), build(true)?.check());
    assert!(net.neighbours("L")?.is_empty());
    let q = net.check().into_iter().find(|q| q.id == "several-candidates:L:end").unwrap();
    assert!(matches!(
        q.kind,
        QuestionKind::SeveralCandidates { reason: Ambiguity::ConflictingNames, total: 9, .. }
    ));
    assert_eq!(q.elements, ["L", "A", "B", "C", "D", "E", "F", "G", "H"]);
    assert!(!q.impact_complete());
    for id in &q.elements[1..] {
        net.separate("L", id)?;
    }
    let named = Basis::Inferred(Evidence::Named { field: "another_name".into() });
    assert_eq!(net.neighbours("L")?, [("I", &named)]);
    Ok(())
}

#[test]
fn named_end_beats_a_misplaced_midspan_point() -> Result<(), Error> {
    let mut net = Network::new();
    net.add(line("L"))?;
    net.add(Element::point("S", Role::Source, "station", Coord::new(0., 0.)))?;
    net.add(point("joint", 5.))?;
    net.add(point("target", 2.))?;
    net.set_reach(Reach::new().through("cabinet"));
    net.name_end("L", LineEnd::End, "target", "destination")?;
    for _ in 0..2 {
        assert_eq!(net.path_to_source("target")?.unwrap(), ["target", "L", "joint", "L", "S"]);
        assert!(net.check().is_empty());
        net.link("L", "target")?;
    }
    Ok(())
}

#[test]
fn explicit_elements_are_neither_inference_targets_nor_origins() -> Result<(), Error> {
    let mut net = Network::new();
    net.add(line("L"))?;
    net.add(point("A", 10.))?;
    net.add(point("B", 5.))?;
    for element in [line("strand"), point("terminal", 10.), point("splice", 5.)] {
        net.add(element.recorded_only())?;
    }
    net.set_reach(Reach::new().sites(0.1).through("cabinet").lines(1.).object("cabinet", 1.));
    assert!(net.sites().is_empty());
    assert_eq!(net.connection_count(), 2);
    assert_eq!(net.basis("L", "A")?, Some(&Basis::Inferred(Evidence::Touch)));
    assert_eq!(net.basis("L", "B")?, Some(&Basis::Inferred(Evidence::OnLine)));
    assert!(!net.check().iter().any(|q| q.end().is_some() && q.elements[0] == "strand"));
    for (a, b, field) in [
        ("L", "terminal", "to"),
        ("strand", "A", "to"),
        ("L", "A", " \t"),
        ("A", "B", "name"),
        ("L", "strand", "name"),
    ] {
        assert!(matches!(net.name_end(a, LineEnd::End, b, field), Err(Error::InvalidReference(_))));
    }
    assert_eq!(net.connection_count(), 2);
    net.link("strand", "terminal")?;
    assert_eq!(net.connection_count(), 3);
    Ok(())
}

#[cfg(feature = "serde")]
#[test]
fn named_evidence_identifies_the_field() {
    let basis = Basis::Inferred(Evidence::Named { field: "cabinet".into() });
    let wire = serde_json::json!({"basis":"inferred","evidence":"named","field":"cabinet"});
    assert_eq!(serde_json::to_value(&basis).unwrap(), wire);
    assert_eq!(serde_json::from_value::<Basis>(wire).unwrap(), basis);
    for invalid in [
        serde_json::json!({"evidence":"named","field":" "}),
        serde_json::json!({"evidence":"named","by":"user","field":"A"}),
        serde_json::json!({"evidence":"named"}),
    ] {
        assert!(serde_json::from_value::<Evidence>(invalid).is_err());
    }
    assert!(serde_json::to_value(Evidence::Named { field: String::new() }).is_err());
}
