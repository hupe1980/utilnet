//! Store contract and JSON wire format.
use utilnet::{MemoryStore, conformance};

#[test]
fn memory_conforms() {
    conformance::run(MemoryStore::new);
}

#[cfg(feature = "serde")]
#[test]
fn roles_are_lowercase() {
    use utilnet::Role::*;
    for role in [Source, Device, Consumer, Line, Container] {
        let old = format!("{role:?}");
        let wire = serde_json::json!(old.to_lowercase());
        assert_eq!(serde_json::to_value(role).unwrap(), wire);
        assert_eq!(serde_json::from_value::<utilnet::Role>(wire).unwrap(), role);
        assert!(serde_json::from_value::<utilnet::Role>(serde_json::json!(old)).is_err());
    }
}

#[cfg(feature = "serde")]
#[test]
fn element_shapes_are_lowercase() {
    use serde_json::{from_value, json, to_value};
    use utilnet::{Coord, Element, Role};

    let a = Coord::new(0., 2.);
    let b = Coord::new(3., 1.);
    for (element, key, old, coordinates) in [
        (Element::point("A", Role::Consumer, "house", a), "point", "Point", json!({"x":0., "y":2.})),
        (
            Element::line("L", "cable", vec![a, b]),
            "line",
            "Line",
            json!([{"x":0., "y":2.}, {"x":3., "y":1.}]),
        ),
    ] {
        let mut wire = to_value(&element).unwrap();
        assert_eq!(wire["shape"], json!({(key): coordinates}));
        assert_eq!(from_value::<Element>(wire.clone()).unwrap(), element);
        wire["shape"] = json!({(old): coordinates});
        assert!(from_value::<Element>(wire).is_err());
    }
}

#[test]
fn removing_a_hub_checks_every_affected_endpoint() {
    use utilnet::{Coord, Edit, Edit::*, Element, Role, Store, StoreError};
    let put = |id: &str| Put(Element::point(id, Role::Device, "j", Coord::new(0., 0.)));
    let mut store = MemoryStore::new();
    let v = store.apply(&[put("a"), put("b"), Edit::link("a", "b")], i32::MIN, 0).unwrap();
    let head = store.apply(&[put("b")], i32::MAX, v).unwrap();
    assert_eq!(store.apply(&[Remove("a".into())], 0, v), Err(StoreError::Conflict(vec!["b".into()])));
    assert_eq!(store.at(i32::MAX, head).unwrap().connections().len(), 1);
}

#[test]
fn invalid_batches_are_atomic() {
    use utilnet::{Coord, Edit, Edit::*, Element, Role, Store};
    let mut store = MemoryStore::new();
    let a = Put(Element::point("a", Role::Source, "s", Coord::new(0., 0.)));
    for bad in [Put(Element::line("bad", "l", vec![])), Edit::link("a", "a"), Unlink("b".into(), "a".into())]
    {
        assert!(store.apply(&[a.clone(), bad], 0, 0).is_err());
        assert_eq!(store.head().unwrap(), 0);
    }
}

#[test]
fn scheduled_correction_keeps_later_change() {
    use utilnet::{Coord, Edit, Element, Role, Store};
    let mut store = MemoryStore::new();
    for (day, kind) in [(10, "old"), (20, "new"), (10, "corrected")] {
        store
            .apply(
                &[Edit::Put(Element::point("A", Role::Device, kind, Coord::new(0., 0.)))],
                day,
                store.head().unwrap(),
            )
            .unwrap();
    }
    for (day, v, kind) in [(19, 2, "old"), (19, 3, "corrected"), (20, 3, "new")] {
        assert_eq!(store.at(day, v).unwrap().element("A").unwrap().kind, kind);
    }
}

// A second driver can await each operation at the request boundary. Use non-contiguous
// revision numbers to check that the cases remember actual returned versions.
fn drive(name: &str, mutant: &str) -> Result<(), String> {
    use utilnet::{
        Store, StoreError,
        conformance::{Reply, Request, cases},
    };
    let mut case = cases().into_iter().find(|c| c.name() == name).unwrap();
    let mut book = MemoryStore::new();
    let mut partial = false;
    while let Some(request) = case.request() {
        let future = book.head().unwrap() * 7 + 1;
        let result = match request {
            Request::Head => book.head().map(|v| Reply::Version(v * 7)),
            Request::Apply(_, _, base) if base % 7 != 0 => {
                assert_eq!(base, future);
                Err(if mutant == "future-write" {
                    StoreError::Empty
                } else {
                    StoreError::UnknownVersion(base / 7 + 1)
                })
            }
            Request::At(_, known) if known % 7 != 0 => {
                assert_eq!(known, future);
                Err(if mutant == "future-read" {
                    StoreError::Backend("private".into())
                } else {
                    StoreError::UnknownVersion(known / 7 + 1)
                })
            }
            Request::Apply(batch, day, base) => {
                let r = book.apply(batch, day, base / 7);
                if mutant == "ignore" && matches!(r, Err(StoreError::Conflict(_))) {
                    Ok(Reply::Version(book.head().unwrap() * 7 + 7))
                } else {
                    partial |= mutant == "partial" && batch.len() == 2 && r.is_err();
                    r.map(|v| Reply::Version(v * 7))
                }
            }
            Request::At(day, known) => {
                let day = if mutant == "gap" && day == 6 && known == 35 { 5 } else { day };
                let day = if mutant == "erase" && day == 20 && known == 21 { 19 } else { day };
                book.at(day, known / 7).map(|mut n| {
                    if mutant == "masked" && known == 21 {
                        n.clear_names("L", utilnet::LineEnd::End).unwrap();
                    }
                    if name == "link-details" && day == 10 {
                        match mutant {
                            "ends" => n.link_by("A", "B", "survey").unwrap(),
                            "by" => n.link_by("A", "B", "private").unwrap(),
                            "flag" => {
                                let mut changed = utilnet::Network::new();
                                for mut e in n.elements().cloned() {
                                    e.recorded_only = false;
                                    changed.add(e).unwrap();
                                }
                                n = changed;
                            }
                            _ => (),
                        }
                    }
                    if name == "link-life" && day == 6 && known == 14 {
                        assert_eq!(n.path_to_source("B").unwrap(), Some(vec!["B", "A"]));
                        assert_eq!(n.basis("B", "A").unwrap(), Some(&utilnet::Basis::Recorded { by: None }));
                        assert_eq!(n.elements_behind("A").unwrap(), ["A", "B"]);
                        assert_eq!(n.count_behind("A").unwrap(), 3);
                    }
                    if (mutant == "body" || partial) && n.element("A").is_some() {
                        n.set_open("A", true).unwrap();
                    }
                    if mutant == "accepted" && !n.check().is_empty() {
                        n.accept(&n.check()[0].id).unwrap();
                    }
                    if mutant == "apart" && n.element("B").is_some() && n.connections().is_empty() {
                        n.separate("A", "B").unwrap();
                    }
                    if mutant == "resurrect" && day == 10 {
                        n.link("A", "B").unwrap();
                    }
                    if mutant == "key" && n.connections().len() == 2 {
                        n.separate("a", "b|c").unwrap();
                        n.link("a", "c").unwrap();
                    }
                    Reply::Snapshot(Box::new(n))
                })
            }
        };
        case.check(result).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[test]
fn portable_cases_reject_mutants() {
    for c in conformance::cases() {
        drive(c.name(), "").unwrap();
    }
    for (name, defect, field) in [
        ("named-ends", "masked", "named targets"),
        ("link-details", "by", "basis"),
        ("link-details", "ends", "end contacts"),
        ("link-details", "flag", "recorded_only"),
        ("scheduled", "body", "open"),
        ("scheduled", "accepted", "acceptance"),
        ("stale", "apart", "separation"),
        ("gap", "gap", "element count"),
        ("scheduled", "erase", "kind"),
        ("key", "key", "pair"),
        ("stale", "ignore", "Conflict"),
        ("rejection", "partial", "open"),
        ("rejection", "future-read", "UnknownVersion"),
        ("rejection", "future-write", "UnknownVersion"),
        ("link-ended-by-later-removal", "resurrect", "pair"),
    ] {
        let error = drive(name, defect).unwrap_err();
        assert!(!error.contains("private"));
        assert!(error.starts_with(&format!("{name} step ")) && error.contains(field), "{error}");
    }
}

// A two-terminal oracle. Replay successful edits from scratch, with one bit for the
// edge and no indexes, validation journal, cached projections or production traces.
#[test]
fn mixed_timelines() {
    use Edit::*;
    use utilnet::{Basis, Coord, Edit, Element, Error, Role, Store, StoreError};
    type Row = (i32, Vec<Edit>);
    fn replay(log: &[Row]) -> Result<([Option<&Element>; 2], bool), StoreError> {
        let mut rows: Vec<_> = log.iter().collect();
        rows.sort_by_key(|r| r.0);
        let mut points = [None, None];
        let mut joined = false;
        for (_, edits) in rows {
            for op in edits {
                match op {
                    Put(e) => points[usize::from(e.id == "B")] = Some(e),
                    Remove(id) => {
                        points[usize::from(id == "B")] = None;
                        joined = false;
                    }
                    Link(..) => {
                        for i in 0..2 {
                            if points[i].is_none() {
                                return Err(Error::UnknownId(["A", "B"][i].into()).into());
                            }
                        }
                        joined = true;
                    }
                    Unlink(..) => joined = false,
                    Name { .. } | ClearNames { .. } => unreachable!(),
                }
            }
        }
        Ok((points, joined))
    }
    let link = || Edit::link("A", "B");
    let unlink = || Unlink("A".into(), "B".into());
    let remove = || Remove("A".into());
    let a = |kind: &str| Put(Element::point("A", Role::Source, kind, Coord::new(0., 0.)));
    let b =
        |weight| Put(Element::point("B", Role::Consumer, "house", Coord::new(10., 0.)).with_weight(weight));
    for seed in 0..if cfg!(debug_assertions) { 20 } else { 1000 } {
        let mut s = MemoryStore::new();
        let mut log = Vec::<Row>::new();
        let mut rand = seed as u32 + 1;
        for step in 0..14 {
            rand = rand.wrapping_mul(1664525).wrapping_add(1013904223);
            let d = (rand >> 16) as i32 % 3;
            let name = rand.to_string();
            let v = log.len() as u64;
            let (day, batch, base, refusal) = match step {
                0 => (0, vec![a("source"), b(3)], v, None),
                1 => (2, vec![link()], v, None),
                2 => (1, vec![remove()], v, Some(StoreError::Invalid(Error::UnknownId("A".into())))),
                3 => (2, vec![b(4)], v, None),
                4 => (2, vec![remove()], v - 1, Some(StoreError::Conflict(vec!["B".into()]))),
                5 => (
                    2,
                    vec![remove(), a("again"), link(), unlink(), remove(), remove()],
                    v,
                    Some(StoreError::Invalid(Error::UnknownId("A".into()))),
                ),
                6 => (2, vec![unlink()], v, None),
                _ => {
                    let prefix: Vec<_> = log.iter().filter(|r| r.0 <= d).cloned().collect();
                    let (_, joined) = replay(&prefix).unwrap();
                    let ops = match rand % 5 {
                        0 => vec![a(&name)],
                        1 => vec![b(rand % 11 + 1)],
                        2 => vec![remove(), a(&name)],
                        3 => vec![remove(), a(&name), link()],
                        _ if joined => vec![unlink()],
                        _ => vec![link()],
                    };
                    (d, ops, v, None)
                }
            };
            let result = s.apply(&batch, day, base);
            if let Some(err) = refusal {
                if step == 2 {
                    let mut attempted = log.clone();
                    attempted.push((day, batch));
                    assert_eq!(replay(&attempted).unwrap_err(), err);
                }
                assert_eq!(result, Err(err));
            } else {
                assert_eq!(result, Ok(v + 1), "seed {seed} step {step}");
                log.push((day, batch));
            }
            assert_eq!(s.head().unwrap(), log.len() as u64);
            for known in 0..=log.len() {
                for day in -1..=2 {
                    let rows: Vec<_> = log[..known].iter().filter(|r| r.0 <= day).cloned().collect();
                    let ([source, consumer], joined) = replay(&rows).unwrap();
                    let n = s.at(day, known as u64).unwrap();
                    assert_eq!(n.element("A"), source);
                    assert_eq!(n.element("B"), consumer);
                    assert_eq!(n.connections().len(), usize::from(joined));
                    if let Some(e) = consumer {
                        assert_eq!(n.path_to_source("B").unwrap(), joined.then_some(vec!["B", "A"]));
                        if joined {
                            assert_eq!(n.basis("B", "A").unwrap(), Some(&Basis::Recorded { by: None }));
                            assert_eq!(n.elements_behind("A").unwrap(), ["A", "B"]);
                            assert_eq!(n.count_behind("A").unwrap(), u64::from(e.weight));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn diagnostics_are_safe_and_retryable() {
    use conformance::{Reply, Request};
    use utilnet::{Error, StoreError};
    let mut case = conformance::cases().remove(0);
    for err in [
        StoreError::Conflict(vec!["private\nvalue".into()]),
        StoreError::Invalid(Error::UnknownId("private".into())),
        StoreError::Backend("private".into()),
        StoreError::DuplicateLink("private".into(), "B".into()),
    ] {
        let failure = case.check(Err(err)).unwrap_err();
        assert_eq!((failure.case, failure.step, failure.operation), ("scheduled", 1, "head"));
        assert!(!format!("{failure} {failure:?}").contains("private"));
        assert!(matches!(case.request(), Some(Request::Head)));
    }
    case.check(Ok(Reply::Version(0))).unwrap();
    assert!(matches!(case.request(), Some(Request::Apply(..))));
}

#[test]
fn all_failures_are_reported() {
    use utilnet::{Coord, Edit, Element, Role, Store};
    let mut calls = 0;
    let failures = conformance::verify(|| {
        calls += 1;
        let mut store = MemoryStore::new();
        if calls == 1 || calls == 3 {
            store
                .apply(&[Edit::Put(Element::point("other", Role::Device, "p", Coord::new(0., 0.)))], 0, 0)
                .unwrap();
        }
        store
    })
    .unwrap_err();
    assert_eq!(calls, conformance::cases().len());
    assert_eq!(failures.iter().map(|f| f.case).collect::<Vec<_>>(), ["scheduled", "key"]);
}

#[cfg(feature = "serde")]
#[test]
fn flat_connection_evidence() {
    use serde_json::{from_value, json, to_value};
    use utilnet::{Basis, Connection, ConnectionRef, Evidence::*, Hop};
    for (basis, wire) in [
        (Basis::Recorded { by: None }, json!({"basis":"recorded"})),
        (Basis::Recorded { by: Some(String::new()) }, json!({"basis":"recorded","by":""})),
        (Basis::Recorded { by: Some("survey".into()) }, json!({"basis":"recorded","by":"survey"})),
        (Basis::Inferred(Touch), json!({"basis":"inferred","evidence":"touch"})),
        (Basis::Inferred(OnLine), json!({"basis":"inferred","evidence":"on-line"})),
        (
            Basis::Inferred(NearObject { metres: 1.5 }),
            json!({"basis":"inferred","evidence":"near-object","metres":1.5}),
        ),
        (
            Basis::Inferred(NearLine { metres: 2.0 }),
            json!({"basis":"inferred","evidence":"near-line","metres":2.0}),
        ),
    ] {
        assert_eq!(to_value(&basis).unwrap(), wire);
        assert_eq!(from_value::<Basis>(wire.clone()).unwrap(), basis);
        if let Basis::Inferred(e) = &basis {
            let mut evidence = wire.clone();
            evidence.as_object_mut().unwrap().remove("basis");
            assert_eq!(to_value(e).unwrap(), evidence);
            assert_eq!(&from_value::<utilnet::Evidence>(evidence).unwrap(), e);
        }
        let mut hop = wire.clone();
        hop["from"] = json!("B");
        hop["to"] = json!("A");
        assert_eq!(to_value(Hop { from: "B", to: "A", basis: &basis }).unwrap(), hop);
        let c = Connection { a: "A".into(), b: "B".into(), basis };
        let mut pair = wire;
        pair["a"] = json!("A");
        pair["b"] = json!("B");
        let view = ConnectionRef { a: &c.a, b: &c.b, basis: &c.basis };
        assert_eq!(to_value(view).unwrap(), pair);
        assert_eq!(to_value(&c).unwrap(), pair);
        assert_eq!(from_value::<Connection>(pair).unwrap(), c);
    }
}

#[cfg(feature = "serde")]
#[test]
fn replacing_a_link_clears_attribution() {
    use serde_json::{from_value, json, to_value};
    use utilnet::{Basis, Coord, Element, Network, Role};
    let mut net = Network::new();
    for (id, role) in [("A", Role::Source), ("B", Role::Consumer)] {
        net.add(Element::point(id, role, "point", Coord::new(0., 0.))).unwrap();
    }
    let trace = |n: &Network| to_value(n.path_to_source_with_basis("B").unwrap().unwrap()).unwrap();
    net.link_by("A", "B", "survey").unwrap();
    assert_eq!(trace(&net), json!([{"from":"B","to":"A","basis":"recorded","by":"survey"}]));
    net.link("B", "A").unwrap();
    assert_eq!(trace(&net), json!([{"from":"B","to":"A","basis":"recorded"}]));
    let anonymous = from_value::<Basis>(json!({"basis":"recorded","by":null})).unwrap();
    assert_eq!(to_value(anonymous).unwrap(), json!({"basis":"recorded"}));
}

#[cfg(feature = "serde")]
#[test]
fn reject_conflicting_provenance() {
    use serde_json::json;
    for mut bad in [
        json!({"Recorded":{"by":null}}),
        json!({"Inferred":{"NearObject":{"metres":1.5}}}),
        json!({"basis":"recorded","evidence":"touch"}),
        json!({"basis":"inferred","evidence":"near-line"}),
        json!({"basis":"inferred","evidence":"unknown"}),
        json!({"basis":"inferred","evidence":"touch","by":"survey"}),
        json!({"basis":"inferred","evidence":"on-line","metres":2}),
    ] {
        assert!(serde_json::from_value::<utilnet::Basis>(bad.clone()).is_err(), "{bad}");
        bad["a"] = json!("A");
        bad["b"] = json!("B");
        assert!(serde_json::from_value::<utilnet::Connection>(bad.clone()).is_err(), "{bad}");
    }
}

#[cfg(feature = "serde")]
#[test]
fn proximity_distance_bounds() {
    use serde_json::{from_value, json, to_value};
    use utilnet::{Basis, Evidence};
    for metres in [-1., f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 300_000_001.] {
        for evidence in [Evidence::NearLine { metres }, Evidence::NearObject { metres }] {
            assert!(to_value(Basis::Inferred(evidence)).is_err());
        }
        for kind in ["near-line", "near-object"] {
            assert!(
                from_value::<Basis>(json!({"basis":"inferred","evidence":kind,"metres":metres})).is_err()
            );
        }
    }
    for metres in [0., 300_000_000.] {
        let wire = json!({"evidence":"near-line","metres":metres});
        assert_eq!(to_value(from_value::<Evidence>(wire.clone()).unwrap()).unwrap(), wire);
    }
}

mod details {
    use utilnet::{
        Basis, Coord, Edit, Element, Error,
        LineEnd::{End, Start},
        MemoryStore, Role, Store, StoreError,
    };

    fn line(id: &str, y: f64) -> Edit {
        Edit::Put(Element::line(id, "strand", vec![Coord::new(0., y), Coord::new(5., y)]).recorded_only())
    }
    fn book() -> MemoryStore {
        let mut book = MemoryStore::new();
        book.apply(&[line("A", 0.), line("B", 10.)], 0, 0).unwrap();
        book
    }
    fn joint() -> Edit {
        Edit::link_ends_by("B", "A", [(Start, End), (End, Start)], "survey")
    }
    fn change() -> Edit {
        Edit::Put(Element::point("A", Role::Device, "point", Coord::new(0., 0.)))
    }

    #[test]
    fn restored_pair_forgets_details() {
        let mut s = book();
        s.apply(&[joint()], 1, 1).unwrap();
        assert_eq!(
            s.apply(&[Edit::Remove("B".into())], 2, 1),
            Err(StoreError::Conflict(vec!["A".into(), "B".into()]))
        );
        s.apply(&[Edit::Remove("A".into()), line("A", 0.), Edit::link("A", "B")], 2, 2).unwrap();
        let old = s.at(2, 2).unwrap();
        assert_eq!(old.loops().len(), 1);
        assert_eq!(old.end_contacts("A", "B").unwrap(), [(Start, End), (End, Start)]);
        assert_eq!(
            old.path_with_basis("A", "B").unwrap().unwrap()[0].basis,
            &Basis::Recorded { by: Some("survey".into()) }
        );
        let current = s.at(2, 3).unwrap();
        assert!(current.loops().is_empty());
        assert!(current.end_contacts("A", "B").unwrap().is_empty());
        assert_eq!(current.basis("B", "A").unwrap(), Some(&Basis::Recorded { by: None }));
    }

    #[test]
    fn scheduled_contacts_reject_backdated_role_change() {
        let mut s = book();
        s.apply(&[joint()], 10, 1).unwrap();
        assert_eq!(
            s.apply(&[change()], 5, 2),
            Err(StoreError::Invalid(Error::InvalidContacts("B".into(), "A".into())))
        );
        assert_eq!(s.head(), Ok(2));
        s.apply(&[Edit::link("A", "B")], 5, 2).unwrap();
        assert!(s.at(9, 3).unwrap().loops().is_empty());
        assert_eq!(s.at(10, 3).unwrap().loops().len(), 1);
        for drop in [Edit::Remove("A".into()), Edit::Unlink("A".into(), "B".into())] {
            assert!(s.apply(&[drop, Edit::Remove("absent".into())], 11, 3).is_err());
            assert_eq!(
                s.apply(&[change()], 11, 3),
                Err(StoreError::Invalid(Error::InvalidContacts("A".into(), "B".into())))
            );
        }
        let mut s = book();
        s.apply(&[Edit::link_by("A", "B", "")], 10, 1).unwrap();
        s.apply(&[joint()], 5, 2).unwrap();
        assert_eq!(s.at(9, 3).unwrap().loops().len(), 1);
        s.apply(&[change()], 11, 3).unwrap();
        assert_eq!(
            s.at(11, 4).unwrap().basis("A", "B").unwrap(),
            Some(&Basis::Recorded { by: Some(String::new()) })
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn link_wire() {
        use serde_json::{from_value, json, to_value};
        let edit = Edit::link_ends_by("B", "A", [(Start, End)], "survey");
        let value = json!({"link":{"a":"B","b":"A","by":"survey","ends":[["start","end"]]}});
        assert_eq!(to_value(&edit).unwrap(), value);
        assert_eq!(from_value::<Edit>(value).unwrap(), edit);
        assert_eq!(to_value(Edit::link("A", "B")).unwrap(), json!({"link":{"a":"A","b":"B"}}));
        for ends in [json!([]), json!([["start", "end"], ["start", "start"]])] {
            assert!(from_value::<Edit>(json!({"link":{"a":"B","b":"A","ends":ends}})).is_err());
        }
        assert!(from_value::<Edit>(json!({"link":{"a":"A","b":"B","end":[]}})).is_err());
    }
    #[cfg(feature = "serde")]
    #[test]
    fn oversized_history_ends() {
        let msg = serde_json::from_str::<Edit>(
            r#"{"link":{"a":"a","b":"b","ends":[["start","end"],["end","start"],["end","end"],INVALID"#,
        )
        .unwrap_err();
        assert!(msg.to_string().contains("invalid length 3"), "{msg}");
    }
}

mod names {
    use utilnet::{
        Coord, Edit, Element, Error,
        LineEnd::{End, Start},
        MemoryStore, Role, Store, StoreError,
    };

    fn line(id: &str) -> Element {
        Element::line(id, "line", vec![Coord::new(0., 0.), Coord::new(10., 0.)])
    }
    fn point(id: &str) -> Element {
        Element::point(id, Role::Device, "point", Coord::new(15., 0.))
    }
    fn book() -> MemoryStore {
        let mut s = MemoryStore::new();
        s.apply(&[Edit::Put(line("L")), Edit::Put(point("B")), Edit::Put(point("A"))], 0, 0).unwrap();
        s
    }

    #[test]
    fn recreation_and_end_scoped_withdrawal() {
        let mut s = book();
        let name = |p| Edit::name_end("L", End, p, "to");
        s.apply(&[name("B"), name("A"), Edit::name_end("L", Start, "A", "from")], 1, 1).unwrap();
        s.apply(&[Edit::clear_names("L", End), name("B")], 2, 2).unwrap();
        let net = s.at(2, 3).unwrap();
        assert_eq!(net.named_targets("L", Start).unwrap(), [("A", "from")]);
        assert_eq!(net.named_targets("L", End).unwrap(), [("B", "to")]);
        s.apply(&[Edit::Remove("B".into()), Edit::Put(point("B"))], 3, 3).unwrap();
        assert!(s.at(3, 4).unwrap().named_targets("L", End).unwrap().is_empty());
        s.apply(&[Edit::Remove("L".into()), Edit::Put(line("L")), name("A")], 4, 4).unwrap();
        let restored = s.at(4, 5).unwrap();
        assert!(restored.named_targets("L", Start).unwrap().is_empty());
        assert_eq!(restored.named_targets("L", End).unwrap(), [("A", "to")]);
        assert_eq!(s.at(4, 2).unwrap().named_targets("L", End).unwrap(), [("A", "to"), ("B", "to")]);
    }

    #[test]
    fn scheduled_name_and_failed_batches_are_atomic() {
        let mut s = book();
        let name = || Edit::name_end("L", End, "A", "to");
        s.apply(&[name()], 10, 1).unwrap();
        let invalid = Edit::Put(point("A").recorded_only());
        let err = Err(StoreError::Invalid(Error::InvalidReference("A".into())));
        assert_eq!(s.apply(std::slice::from_ref(&invalid), 5, 2), err);
        for edit in [
            Edit::clear_names("L", End),
            Edit::Remove("L".into()),
            Edit::Remove("A".into()),
            name(),
            Edit::name_end("L", End, "B", "to"),
        ] {
            assert!(s.apply(&[edit, Edit::Remove("missing".into())], 10, 2).is_err());
            assert_eq!(s.apply(std::slice::from_ref(&invalid), 10, 2), err);
            assert!(s.apply(&[Edit::Put(point("L"))], 10, 2).is_err());
            assert_eq!(s.head().unwrap(), 2);
        }
        s.apply(&[Edit::Put(line("B")), Edit::clear_names("L", End), invalid], 10, 2).unwrap();
        assert!(s.at(10, 3).unwrap().named_targets("L", End).unwrap().is_empty());
    }

    // A forward fold over every visible prefix, independent of the store's reverse replay.
    #[test]
    fn backdated_names_match_forward_replay() {
        let mut s = book();
        let add = |end, target, field| Edit::name_end("L", end, target, field);
        let rows = [
            (3, vec![add(End, "A", "z"), add(Start, "B", "from")]),
            (9, vec![Edit::clear_names("L", End), add(End, "B", "to")]),
            (6, vec![add(End, "B", "also"), add(End, "A", "a")]),
            (5, vec![Edit::Remove("B".into()), Edit::Put(point("B"))]),
            (6, vec![Edit::clear_names("L", Start), add(Start, "A", "origin")]),
            (8, vec![Edit::Remove("L".into()), Edit::Put(line("L")), add(Start, "B", "new")]),
            (1, vec![add(End, "A", "early")]),
        ];
        for (day, batch) in &rows {
            s.apply(batch, *day, s.head().unwrap()).unwrap();
        }
        for prefix in 0..=rows.len() {
            let mut ordered: Vec<_> = rows[..prefix].iter().collect();
            ordered.sort_by_key(|row| row.0);
            for day in 0..=10 {
                for end in [Start, End] {
                    let mut pairs = Vec::new();
                    for (_, batch) in ordered.iter().filter(|row| row.0 <= day) {
                        for edit in batch {
                            match edit {
                                Edit::Name { end: e, target, field, .. } if *e == end => {
                                    pairs.push((target.as_str(), field.as_str()));
                                }
                                Edit::ClearNames { end: e, .. } if *e == end => pairs.clear(),
                                Edit::Remove(id) if id == "L" => pairs.clear(),
                                Edit::Remove(id) => pairs.retain(|(t, _)| t != id),
                                _ => {}
                            }
                        }
                    }
                    pairs.sort_unstable();
                    pairs.dedup_by_key(|p| p.0);
                    let net = s.at(day, prefix as u64 + 1).unwrap();
                    assert_eq!(net.named_targets("L", end).unwrap(), pairs, "{prefix} {day} {end:?}");
                }
            }
        }
    }

    #[test]
    fn eligibility_matches_direct_network() {
        let mut s = book();
        s.apply(
            &[
                Edit::Put(Element::container("C", "duct", vec![Coord::new(0., 0.), Coord::new(5., 0.)])),
                Edit::Put(line("M")),
            ],
            0,
            1,
        )
        .unwrap();
        let mut n = s.at(0, 2).unwrap();
        for (l, t, f) in [
            ("L", "C", "to"),
            ("L", "L", "to"),
            ("L", "M", "to"),
            ("A", "B", "to"),
            ("L", "B", " \t"),
            ("?", "B", "to"),
            ("L", "?", "to"),
        ] {
            let err = n.name_end(l, End, t, f).unwrap_err();
            assert_eq!(s.apply(&[Edit::name_end(l, End, t, f)], 0, 2), Err(StoreError::Invalid(err)));
        }
        for id in ["A", "C", "?"] {
            let err = n.clear_names(id, End).unwrap_err();
            assert_eq!(s.apply(&[Edit::clear_names(id, End)], 0, 2), Err(StoreError::Invalid(err)));
        }
        assert_eq!(s.head().unwrap(), 2);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn name_wire() {
        use serde_json::{from_value, json, to_value};
        for (edit, wire) in [
            (
                Edit::name_end("L", End, "A", "to"),
                json!({"name":{"line":"L","end":"end","target":"A","field":"to"}}),
            ),
            (Edit::clear_names("L", Start), json!({"clear_names":{"line":"L","end":"start"}})),
        ] {
            assert_eq!(to_value(&edit).unwrap(), wire);
            assert_eq!(from_value::<Edit>(wire).unwrap(), edit);
        }
        for bad in [
            json!({"clear_names":{"line":"L","end":"end","target":"A"}}),
            json!({"name":{"line":"L","end":"end","target":"A"}}),
            json!({"name":{"line":"L","end":"end","target":"A","field":"to","by":"x"}}),
        ] {
            assert!(from_value::<Edit>(bad).is_err());
        }
    }
}

mod export {
    use utilnet::{
        Basis, Coord, Edit, Element, Evidence,
        LineEnd::{End, Start},
        MemoryStore, Network, Role, Store,
    };

    fn fixture(reverse: bool) -> Network {
        let mut net = Network::new();
        let line = |id, y| Element::line(id, "line", vec![Coord::new(0., y), Coord::new(10., y)]);
        let mut elements = [
            line("L", 0.),
            line("X", 20.).recorded_only(),
            line("Z", 30.).recorded_only(),
            Element::point("A", Role::Device, "joint", Coord::new(0., 0.)),
            Element::point("B", Role::Source, "station", Coord::new(15., 0.)),
            Element::point("C", Role::Device, "joint", Coord::new(10., 0.)),
        ];
        if reverse {
            elements.reverse();
        }
        for element in elements {
            net.add(element).unwrap();
        }
        net.name_end("L", End, "B", "to").unwrap();
        net.name_end("L", End, "B", "z").unwrap();
        if reverse {
            net.link_by("L", "C", "").unwrap();
            net.link_ends_by("Z", "X", &[(End, Start)], "survey").unwrap();
        } else {
            net.link_ends_by("X", "Z", &[(Start, End)], "survey").unwrap();
            net.link_by("C", "L", "").unwrap();
        }
        net
    }

    #[test]
    fn canonical_baseline_preserves_inputs_only() {
        assert!(Network::new().record_edits().is_empty());
        let net = fixture(false);
        let batch = net.record_edits();
        assert_eq!(batch, fixture(true).record_edits());
        assert_eq!(batch[..6].iter().flat_map(Edit::ids).collect::<Vec<_>>(), ["A", "B", "C", "L", "X", "Z"]);
        assert_eq!(
            batch[6..],
            [
                Edit::name_end("L", End, "B", "to"),
                Edit::link_by("C", "L", ""),
                Edit::link_ends_by("X", "Z", [(Start, End)], "survey"),
            ]
        );
        #[cfg(feature = "serde")]
        let batch: Vec<Edit> = serde_json::from_slice(&serde_json::to_vec(&batch).unwrap()).unwrap();
        let mut store = MemoryStore::new();
        let first = store.apply(&batch, 0, 0).unwrap();
        let restored = store.at(0, first).unwrap();
        assert_eq!(restored.record_edits(), batch);
        assert_eq!(restored.basis("L", "A").unwrap(), Some(&Basis::Inferred(Evidence::Touch)));
        assert_eq!(restored.named_targets("L", End).unwrap(), [("B", "to")]);
        let next = store.apply(&[Edit::Unlink("L".into(), "C".into())], 1, first).unwrap();
        assert_eq!(
            store.at(1, next).unwrap().basis("L", "B").unwrap(),
            Some(&Basis::Inferred(Evidence::Named { field: "to".into() }))
        );
    }

    #[test]
    fn withdrawn_values_stay_out_of_export() {
        let mut net = fixture(true);
        net.link("X", "Z").unwrap();
        net.clear_names("L", End).unwrap();
        net.name_end("L", Start, "B", "from").unwrap();
        net.name_end("L", Start, "A", "from").unwrap();
        net.separate("L", "A").unwrap();
        net.place("L", "B").unwrap();
        let batch = net.record_edits();
        assert_eq!(
            batch[6..],
            [
                Edit::name_end("L", Start, "A", "from"),
                Edit::name_end("L", Start, "B", "from"),
                Edit::link_by("C", "L", ""),
                Edit::link("X", "Z"),
            ]
        );
    }
}
