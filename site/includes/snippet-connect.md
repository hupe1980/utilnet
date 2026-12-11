```rust
use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let mut net = Network::new();
    net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    net.add(Element::line("C1", "cable", vec![Coord::new(1.5, 0.0), Coord::new(60.0, 0.0)]))?;
    net.add(Element::point("K1", Role::Device, "cabinet", Coord::new(60.0, 0.4)))?;
    net.add(Element::point("K2", Role::Device, "cabinet", Coord::new(60.0, -0.6)))?;

    // A cable stops at a station's wall, and a metre from a cabinet.
    net.set_reach(Reach::new().object("station", 2.0).object("cabinet", 1.0));

    for question in net.check() {
        println!("{question}");
    }
    // no-source:K1: no source feeds 1 element(s), among them K1
    // no-source:K2: no source feeds 1 element(s), among them K2
    // several-candidates:C1:end: C1 could join K1 or K2
    Ok(())
}
```
