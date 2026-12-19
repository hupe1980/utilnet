//! Conservative isolation on supplied, unfed and bypassed lines.
use utilnet::{Coord, Element, Error, Isolation, Network, Reach, Role};

#[path = "../examples/village.rs"]
mod village;

#[test]
fn village_pipe_and_fibre() -> Result<(), Error> {
    village::main()
}

fn point(id: &str, role: Role) -> Element {
    Element::point(id, role, "terminal", Coord::new(0., 0.)).recorded_only()
}
fn pipe() -> Element {
    Element::line("P", "pipe", vec![Coord::new(0., 0.), Coord::new(10., 0.)]).recorded_only()
}

#[test]
fn two_sides_and_bypass() -> Result<(), Error> {
    let mut n = Network::new();
    n.add(pipe())?;
    for id in ["A", "B", "C", "D"] {
        n.add(point(id, Role::Device))?;
    }
    for id in ["S", "T"] {
        n.add(point(id, Role::Source))?;
    }
    n.add(point("H", Role::Consumer).with_weight(7))?;
    assert_eq!(n.isolation("P", &[])?, Isolation::AlreadyUnfed);
    for (a, b) in [("S", "C"), ("C", "A"), ("A", "P"), ("P", "D"), ("P", "B"), ("B", "T"), ("H", "P")] {
        n.link(a, b)?;
    }
    n.set_open("S", true)?;
    let controls = ["D", "C", "A", "B", "A"];
    let before = n.record_edits();
    assert_eq!(
        n.isolation("P", &controls)?,
        Isolation::Isolated { boundary: vec!["A", "B", "D"], consumers: vec!["H"], weight: 7 }
    );
    assert_eq!(n.record_edits(), before);
    n.link_by("S", "P", "survey")?;
    let Isolation::Unblocked { path } = n.isolation("P", &controls)? else { panic!() };
    assert_eq!((path[0].from, path[0].to, path[0].basis), ("P", "S", n.basis("P", "S")?.unwrap()));
    assert_eq!(n.isolation("P", &["missing", "H"]), Err(Error::InvalidControl("H".into())));
    assert_eq!(n.isolation("S", &[]), Err(Error::InvalidTarget("S".into())));
    n.set_open("B", true)?;
    assert_eq!(n.isolation("P", &controls), Err(Error::InvalidControl("B".into())));
    Ok(())
}

#[test]
fn continuous_tap_cannot_cut_a_line() -> Result<(), Error> {
    let mut n = Network::new();
    n.add(Element::line("P", "pipe", vec![Coord::new(0., 0.), Coord::new(10., 0.)]))?;
    for (id, x) in [("A", 0.), ("X", 5.), ("B", 10.)] {
        n.add(Element::point(id, Role::Device, "tap", Coord::new(x, 0.)))?;
    }
    n.set_reach(Reach::new().through("tap"));
    n.add(point("S", Role::Source))?;
    n.link("B", "S")?;
    assert_eq!(n.isolation("P", &["X"]), Err(Error::InvalidControl("X".into())));
    assert!(matches!(n.isolation("P", &["A"])?, Isolation::Unblocked { .. }));
    assert_eq!(
        n.isolation("P", &["A", "B"])?,
        Isolation::Isolated { boundary: vec!["A", "B"], consumers: vec![], weight: 0 }
    );
    n.set_open("X", true)?;
    assert!(matches!(n.isolation("P", &["A"])?, Isolation::Unblocked { .. }));
    Ok(())
}

#[test]
fn deep_boundary() -> Result<(), Error> {
    let mut n = Network::new();
    n.add(pipe())?;
    let mut prior = "P".to_owned();
    for i in 0..20000 {
        let id = i.to_string();
        n.add(point(&id, Role::Device))?;
        n.link(&prior, &id)?;
        prior = id;
    }
    n.add(point("S", Role::Source))?;
    n.link(&prior, "S")?;
    assert!(matches!(n.isolation("P", &[&prior])?, Isolation::Isolated { .. }));
    Ok(())
}

#[test]
fn joint_loss_matches_plain_searches() -> Result<(), Error> {
    // Exhaust every edge subset, then repeat with reversed construction.
    let ids = ["P", "A", "B", "C", "H", "S", "T"];
    let edges = [(0, 1), (0, 2), (0, 3), (0, 4), (1, 5), (2, 6), (3, 5), (3, 1), (3, 4), (4, 6)];
    for mask in 0..1024 {
        let links: Vec<_> =
            edges.iter().enumerate().filter_map(|(i, &e)| (mask & (1 << i) != 0).then_some(e)).collect();
        let flood = |start: usize, stop: &[usize]| {
            let mut seen = [false; 7];
            let mut todo = vec![start];
            while let Some(i) = todo.pop() {
                if seen[i] {
                    continue;
                }
                seen[i] = true;
                if stop.contains(&i) {
                    continue;
                }
                for &(a, b) in &links {
                    if a == i {
                        todo.push(b)
                    } else if b == i {
                        todo.push(a)
                    }
                }
            }
            seen
        };
        let fed = |i, stop: &[usize]| {
            let seen = flood(i, stop);
            seen[5] || seen[6]
        };
        let reached = flood(0, &[1, 2, 5, 6]);
        let cut: Vec<_> = [1, 2].into_iter().filter(|&i| reached[i]).collect();
        let mut witness = None;
        for reverse in [false, true] {
            let mut n = Network::new();
            for j in 0..7 {
                let i = if reverse { 6 - j } else { j };
                n.add(match i {
                    0 => pipe(),
                    4 => point(ids[i], Role::Consumer).with_weight(5),
                    5 | 6 => point(ids[i], Role::Source),
                    _ => point(ids[i], Role::Device),
                })?;
            }
            for &(a, b) in &links {
                n.link(ids[a], ids[b])?;
            }
            let result = n.isolation("P", &["B", "A"])?;
            if let Some(expected) = &witness {
                assert_eq!(expected, &format!("{result:?}"))
            } else {
                witness = Some(format!("{result:?}"))
            }
            match result {
                Isolation::AlreadyUnfed => assert!(!fed(0, &[])),
                Isolation::Unblocked { path } => {
                    assert!(fed(0, &cut));
                    assert_eq!(path[0].from, "P");
                    assert!(matches!(path.last().unwrap().to, "S" | "T"));
                    assert!(path.iter().all(|h| h.to != "A"
                        && h.to != "B"
                        && n.basis(h.from, h.to).unwrap() == Some(h.basis)));
                }
                Isolation::Isolated { boundary, consumers, weight } => {
                    assert!(fed(0, &[]) && !fed(0, &cut));
                    assert_eq!(boundary, cut.iter().map(|&i| ids[i]).collect::<Vec<_>>());
                    let lost = fed(4, &[]) && !fed(4, &cut);
                    assert_eq!(consumers, if lost { vec!["H"] } else { vec![] });
                    assert_eq!(weight, if lost { 5 } else { 0 });
                }
            }
            for &i in &cut {
                n.set_open(ids[i], true)?;
            }
            assert_eq!(n.sources_of("P")?.is_empty(), !fed(0, &cut));
            assert_eq!(n.sources_of("H")?.is_empty(), !fed(4, &cut));
            assert_eq!(n.isolation("P", &[])?.eq(&Isolation::AlreadyUnfed), !fed(0, &cut));
        }
    }
    Ok(())
}
