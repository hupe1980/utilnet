```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(1.2, 0.0), Coord::new(80.0, 0.0)]))?;
    net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)).with_weight(6))?;
    net.set_reach(Reach::new().object("station", 2.0));

    assert_eq!(net.sources_of("H1")?, ["S1"]);
    assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
    assert_eq!(net.consumers_behind("C1")?, ["H1"]);
    assert_eq!(net.count_behind("C1")?, 6); // six flats

    let feeder = &net.feeders()[0];
    assert_eq!(feeder.sources, ["S1"]);
    assert_eq!(feeder.elements, ["C1", "H1"]);
    assert!(feeder.is_complete());
    Ok(())
}
```
