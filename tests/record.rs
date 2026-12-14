//! Store contract and role wire format.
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

#[test]
fn removing_a_hub_checks_every_affected_endpoint() {
    use utilnet::{Coord, Edit::*, Element, Role, Store, StoreError};
    let put = |id: &str| Put(Element::point(id, Role::Device, "j", Coord::new(0., 0.)));
    let mut store = MemoryStore::new();
    let v = store.apply(&[put("a"), put("b"), Link("a".into(), "b".into())], i32::MIN, 0).unwrap();
    let head = store.apply(&[put("b")], i32::MAX, v).unwrap();
    assert_eq!(store.apply(&[Remove("a".into())], 0, v), Err(StoreError::Conflict(vec!["b".into()])));
    assert_eq!(store.at(i32::MAX, head).unwrap().connections().len(), 1);
}

#[test]
fn invalid_batches_are_atomic() {
    use utilnet::{Coord, Edit::*, Element, Role, Store};
    let mut store = MemoryStore::new();
    let a = Put(Element::point("a", Role::Source, "s", Coord::new(0., 0.)));
    for bad in
        [Put(Element::line("bad", "l", vec![])), Link("a".into(), "a".into()), Unlink("b".into(), "a".into())]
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
    let decode = |v| if v == u64::MAX { v } else { v / 7 };
    while let Some(request) = case.request() {
        let result = match request {
            Request::Head => book.head().map(|v| Reply::Version(v * 7)),
            Request::Apply(batch, day, base) => {
                let r = book.apply(batch, day, decode(base));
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
                book.at(day, decode(known)).map(|mut n| {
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
        ("scheduled", "body", "open"),
        ("scheduled", "accepted", "acceptance"),
        ("stale", "apart", "separation"),
        ("gap", "gap", "element count"),
        ("scheduled", "erase", "kind"),
        ("key", "key", "pair"),
        ("stale", "ignore", "Conflict"),
        ("rejection", "partial", "open"),
    ] {
        let error = drive(name, defect).unwrap_err();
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
                }
            }
        }
        Ok((points, joined))
    }
    let link = || Link("A".into(), "B".into());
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
