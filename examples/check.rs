//! A small invented street: connect it, list the questions in order, answer them, hand the complete feeders on.
//!
//! ```sh
//! cargo run --example check
//! ```

use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let at = Coord::new;
    let mut net = Network::new();

    // Two stations at either end of a street, an open switch in the middle.
    net.add(Element::point("S-WEST", Role::Source, "station", at(0.0, 0.0)).with_feeder("W"))?;
    net.add(Element::point("S-EAST", Role::Source, "station", at(400.0, 0.0)).with_feeder("E"))?;
    net.add(Element::point("SW1", Role::Device, "switch", at(200.0, 0.0)).with_open(true))?;

    // The cables stop a metre short of the stations, as drawings often do.
    net.add(Element::line("C1", "cable", vec![at(1.0, 0.0), at(100.0, 0.0)]).with_feeder("W"))?;
    net.add(Element::point("K1", Role::Device, "cabinet", at(100.0, 0.0)).with_feeder("W"))?;
    net.add(Element::line("C2", "cable", vec![at(100.0, 0.0), at(200.0, 0.0)]).with_feeder("W"))?;
    net.add(Element::line("C3", "cable", vec![at(200.0, 0.0), at(300.0, 0.0)]).with_feeder("E"))?;
    net.add(Element::point("K2", Role::Device, "cabinet", at(300.0, 0.0)).with_feeder("E"))?;
    net.add(Element::line("C4", "cable", vec![at(300.0, 0.0), at(399.0, 0.0)]).with_feeder("E"))?;

    // Houses on short service cables. One is stated on the wrong feeder; one service ends in the open.
    for (i, x, y, label) in [(1, 100.0, 10.0, "W"), (2, 300.0, 20.0, "W"), (3, 300.0, -20.0, "E")] {
        net.add(Element::line(format!("L{i}"), "service", vec![at(x, 0.0), at(x, y)]).with_feeder(label))?;
        net.add(Element::point(format!("H{i}"), Role::Consumer, "house", at(x, y)))?;
    }
    net.add(Element::line("L4", "service", vec![at(150.0, 0.0), at(150.0, 15.0)]))?;
    net.add(Element::point("H4", Role::Consumer, "house", at(150.0, 15.0)))?;

    let reach = Reach::new().object("station", 2.0);
    net.connect(&reach);

    println!("Questions, the most consumers in doubt first:");
    for question in net.check() {
        println!("  {:>2} consumer(s)  {question}", question.consumers);
    }

    // A reviewer answers: L4 tees into C2, which the drawing shows but the data do not state, and L2's feeder
    // label is a wrong record, to be fixed at the source. Connect again after linking, so that the line ends are
    // decided anew. Saved, these answers are replayed after the next import in the same order.
    net.link("L4", "C2")?;
    net.connect(&reach);
    net.accept("mixed-feeders:C3")?;
    println!(
        "\nAnswered: linked L4 to C2, accepted {:?}; {} question(s) left.",
        net.accepted(),
        net.check().len()
    );

    println!("\nFeeders:");
    for feeder in net.feeders() {
        let state = if feeder.is_complete() { "complete" } else { "open questions" };
        println!(
            "  {} from {:?}: {} elements, bounded by {:?}, {state} {:?}",
            feeder.id,
            feeder.sources,
            feeder.elements.len(),
            feeder.open_points,
            feeder.questions,
        );
    }

    println!("\nH3 hangs on {:?} by {:?}", net.sources_of("H3")?, net.path_to_source("H3")?);
    println!("Without K2, {} consumer(s) lose supply.", net.count_behind("K2")?);
    Ok(())
}
