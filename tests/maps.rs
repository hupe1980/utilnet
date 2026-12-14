//! Explaining traces and drawing the result.
use utilnet::{Basis, Coord, Element, Evidence, Network, Reach, Role};

fn street(reverse: bool) -> Network {
    let at = |x| Coord::new(x, 0.);
    let mut points = vec![at(1.), at(40.)];
    if reverse {
        points.reverse();
    }
    let mut elements = vec![
        Element::point("s", Role::Source, "plant", at(0.)),
        Element::point("j", Role::Device, "joint", at(20.)),
        Element::point("h", Role::Consumer, "house", at(40.)),
        Element::line("l", "line", points),
    ];
    if reverse {
        elements.reverse();
    }
    let mut net = Network::new();
    for e in elements {
        net.add(e).unwrap();
    }
    net.set_reach(Reach::new().object("plant", 2.).through("joint"));
    net
}

#[test]
fn partial_cut_and_evidence() {
    for reverse in [true, false] {
        let mut net = street(reverse);
        assert_eq!(net.elements_behind("j").unwrap(), ["h", "j"]);
        assert_eq!(net.elements_behind("l").unwrap(), ["h", "j", "l"]);
        assert_eq!(net.elements_behind("s").unwrap(), ["h", "j", "l", "s"]);
        let hops = net.path_to_source_with_basis("h").unwrap().unwrap();
        assert_eq!(hops.len(), 4);
        for (h, e) in hops.iter().zip([
            Evidence::Touch,
            Evidence::OnLine,
            Evidence::OnLine,
            Evidence::NearObject { metres: 1. },
        ]) {
            assert_eq!(h.basis, &Basis::Inferred(e));
            assert_eq!(net.basis(h.to, h.from).unwrap(), Some(h.basis));
        }
        assert!(net.path_to_source_with_basis("s").unwrap().unwrap().is_empty());
        net.link_by("h", "s", "export").unwrap();
        assert_eq!(
            net.path_to_source_with_basis("h").unwrap().unwrap()[0].basis,
            &Basis::Recorded { by: Some("export".into()) }
        );
        assert!(net.basis("missing", "s").is_err());
    }
}

#[test]
fn anchored_and_unanchored() {
    let n = street(false);
    let before = n.connections();
    let map = n.schematic(&["l", "j"]).unwrap();
    assert_eq!(map, street(true).schematic(&["j", "l"]).unwrap());
    assert_eq!(map["s"], Coord::new(0., 0.));
    assert_eq!(map["h"], Coord::new(40., 0.));
    assert_ne!(map["j"], map["l"]);
    assert_eq!(before, n.connections());
    assert!(n.schematic(&["absent"]).is_err());
    let all = ["s", "j", "l", "h"];
    assert_eq!(n.schematic(&all).unwrap(), street(true).schematic(&all).unwrap());
}

#[test]
fn coincident() {
    let mut n = Network::new();
    for i in 0..1000 {
        n.add(Element::point(i.to_string(), Role::Device, "x", Coord::new(0., 0.))).unwrap();
    }
    let ids: Vec<_> = n.elements().map(|e| e.id.as_str()).collect();
    let map = n.schematic(&ids).unwrap();
    assert_eq!(map.len(), ids.len());
    assert!(map.values().all(|p| p.x.is_finite() && p.y.is_finite()));
    assert_ne!(map["0"], map["1"]);
}

#[test]
fn only_the_far_piece_of_an_open_line_is_fed() {
    let mut n = street(true);
    n.set_open("l", true).unwrap();
    assert_eq!(n.elements_behind("s").unwrap(), ["l", "s"]);
    assert_eq!(n.path_to_source_with_basis("h").unwrap(), None);
    assert!(n.elements_behind("j").unwrap().is_empty());
}
