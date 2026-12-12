//! Inference follows the state: every change shows in the next answer, as if the network had been built afresh.

use utilnet::{Basis, Coord, Element, Network, Reach, Role};

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

fn ids(net: &Network) -> Vec<String> {
    net.check().into_iter().map(|q| q.id).collect()
}

/// The same data and answers, built afresh in reverse order.
fn fresh(net: &Network) -> Network {
    let mut again = Network::new();
    let mut elements: Vec<Element> = net.elements().cloned().collect();
    elements.reverse();
    for e in elements {
        again.add(e).unwrap();
    }
    again.set_reach(net.reach().clone());
    for link in net.connections() {
        if let Basis::Recorded { by } = link.basis {
            match by {
                Some(by) => again.link_by(&link.b, &link.a, by).unwrap(),
                None => again.link(&link.b, &link.a).unwrap(),
            }
        }
    }
    for (a, b) in net.separations() {
        again.separate(a, b).unwrap();
    }
    again
}

fn same_as_fresh(net: &Network) {
    let again = fresh(net);
    assert_eq!(again.connections(), net.connections());
    assert_eq!(again.check(), net.check());
    assert_eq!(again.feeders(), net.feeders());
}

/// A station, cable V-2 to a cabinet, and a cable whose end stops 1 m before a terminal.
fn street() -> Network {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", c(0.0, 0.0))).unwrap();
    net.add(Element::line("V-1", "cable", vec![c(0.0, 0.0), c(50.0, 0.0)])).unwrap();
    net.add(Element::point("K1", Role::Device, "cabinet", c(50.0, 0.0))).unwrap();
    net.add(Element::line("V-2", "cable", vec![c(50.0, 0.0), c(50.0, 30.0)])).unwrap();
    net.add(Element::point("NT-40", Role::Consumer, "terminal", c(50.0, 31.0))).unwrap();
    net.set_reach(Reach::new());
    net
}

#[test]
fn a_link_settles_its_question_at_once() {
    let mut net = street();
    assert!(ids(&net).contains(&"loose-end:V-2:end".to_string()));
    net.link("V-2", "NT-40").unwrap();
    assert!(!ids(&net).contains(&"loose-end:V-2:end".to_string()), "{:?}", ids(&net));
    assert_eq!(net.sources_of("NT-40").unwrap(), ["S1"]);
    same_as_fresh(&net);
}

#[test]
fn a_separation_takes_effect_at_once() {
    let mut net = street();
    // With the cabinet ruled out, the next evidence decides: V-2 starts on V-1's end.
    net.separate("V-2", "K1").unwrap();
    assert_eq!(net.neighbours("V-2").unwrap(), [("V-1", &Basis::Inferred(utilnet::Evidence::Touch))]);
    net.separate("V-2", "V-1").unwrap();
    assert!(ids(&net).contains(&"loose-end:V-2:start".to_string()), "{:?}", ids(&net));
    assert!(net.sources_of("V-2").unwrap().is_empty());
    same_as_fresh(&net);
}

#[test]
fn an_added_element_is_joined_at_once() {
    let mut net = street();
    net.add(Element::point("NT-41", Role::Consumer, "terminal", c(50.0, 30.0))).unwrap();
    assert!(!ids(&net).contains(&"loose-end:V-2:end".to_string()));
    assert_eq!(net.path_to_source("NT-41").unwrap(), Some(vec!["NT-41", "V-2", "K1", "V-1", "S1"]));
    same_as_fresh(&net);
}

#[test]
fn a_new_reach_replaces_every_inference_and_keeps_records() {
    let mut net = street();
    net.link_by("V-2", "K1", "export").unwrap();
    net.set_reach(Reach::new().object("terminal", 2.0));
    assert_eq!(net.sources_of("NT-40").unwrap(), ["S1"]);
    net.set_reach(Reach::new());
    assert!(net.sources_of("NT-40").unwrap().is_empty());
    assert!(net.connections().iter().any(|l| l.basis == Basis::Recorded { by: Some("export".into()) }));
    same_as_fresh(&net);
}

#[test]
fn a_recorded_pair_is_listed_once_and_recorded() {
    let mut net = street();
    net.link("K1", "V-1").unwrap();
    let pairs: Vec<_> = net.connections().into_iter().filter(|l| l.a == "K1" && l.b == "V-1").collect();
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].basis, Basis::Recorded { by: None });

    // Two line ends touching, and the pair linked too.
    let mut net = Network::new();
    net.add(Element::line("A", "cable", vec![c(0.0, 0.0), c(10.0, 0.0)])).unwrap();
    net.add(Element::line("B", "cable", vec![c(10.0, 0.0), c(20.0, 0.0)])).unwrap();
    assert_eq!(net.connections()[0].basis, Basis::Inferred(utilnet::Evidence::Touch));
    net.link("B", "A").unwrap();
    let connections = net.connections();
    assert_eq!(connections.len(), 1);
    assert_eq!(connections[0].basis, Basis::Recorded { by: None });
}

#[test]
fn every_kind_of_change_in_sequence_matches_a_fresh_build() {
    let mut net = street();
    let steps: [fn(&mut Network); 5] = [
        |n| n.link("V-2", "NT-40").unwrap(),
        |n| n.separate("V-1", "S1").unwrap(),
        |n| n.add(Element::point("S2", Role::Source, "station", c(0.0, 0.0))).unwrap(),
        |n| n.set_reach(Reach::new().sites(0.01)),
        |n| n.link_by("S1", "V-1", "answer:ana").unwrap(),
    ];
    for step in steps {
        step(&mut net);
        same_as_fresh(&net);
    }
}
