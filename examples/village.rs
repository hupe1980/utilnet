//! A two-sided pipe and independent fibres sharing a closure.
use utilnet::{Coord, Element, Isolation, Network, Role};
pub(crate) fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    let point = |id: &str, role| Element::point(id, role, "terminal", Coord::new(0., 0.)).recorded_only();
    let line = |id: &str, kind: &str| {
        Element::line(id, kind, vec![Coord::new(0., 0.), Coord::new(10., 0.)]).recorded_only()
    };
    net.add(line("P", "pipe"))?;
    net.add(point("H", Role::Consumer).with_weight(6))?;
    net.link("H", "P")?;
    for (source, valve) in [("S1", "A"), ("S2", "B")] {
        net.add(point(source, Role::Source))?;
        net.add(point(valve, Role::Device))?;
        net.link(source, valve)?;
        net.link(valve, "P")?;
    }
    let preview = net.isolation("P", &["A", "B"])?;
    assert_eq!(preview, Isolation::Isolated { boundary: vec!["A", "B"], consumers: vec!["H"], weight: 6 });
    println!("Model preview {preview:?}");
    net.link_by("S1", "P", "bypass")?;
    let bypass = net.isolation("P", &["A", "B"])?;
    assert!(matches!(bypass, Isolation::Unblocked { .. }));
    println!("Surviving supply {bypass:?}");
    net.add(point("closure", Role::Container))?;
    for (port, fibre, splice, out, home) in [("P1", "F1", "X1", "G1", "H1"), ("P2", "F2", "X2", "G2", "H2")] {
        net.add(point(port, Role::Source))?;
        net.add(line(fibre, "strand"))?;
        net.add(point(splice, Role::Device))?;
        net.add(line(out, "strand"))?;
        net.add(point(home, Role::Consumer))?;
        net.place(splice, "closure")?;
        for (a, b) in [(port, fibre), (fibre, splice), (splice, out), (out, home)] {
            net.link_by(a, b, "plan")?;
        }
    }
    assert_eq!(net.path("H1", "P1")?.unwrap(), ["H1", "G1", "X1", "F1", "P1"]);
    assert!(net.path("H1", "P2")?.is_none());
    for hop in net.path_with_basis("H1", "P1")?.unwrap() {
        println!("{} → {}  {:?}", hop.from, hop.to, hop.basis);
    }
    Ok(())
}
