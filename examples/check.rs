//! A small invented street: infer its connections, list the questions in order, answer them, hand the complete
//! feeders on.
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

    // Houses on short service cables; H3 is a block of six flats. One service is stated on the wrong feeder; one
    // ends in the open.
    for (i, x, y, label, flats) in
        [(1, 100.0, 10.0, "W", 1), (2, 300.0, 20.0, "W", 1), (3, 300.0, -20.0, "E", 6)]
    {
        net.add(Element::line(format!("L{i}"), "service", vec![at(x, 0.0), at(x, y)]).with_feeder(label))?;
        net.add(Element::point(format!("H{i}"), Role::Consumer, "house", at(x, y)).with_weight(flats))?;
    }
    net.add(Element::line("L4", "service", vec![at(150.0, 0.0), at(150.0, 15.0)]))?;
    net.add(Element::point("H4", Role::Consumer, "house", at(150.0, 15.0)))?;

    // A cable stops within 2 m of a station; everything else joins by touch.
    net.set_reach(Reach::new().object("station", 2.0));

    println!("Questions, the most end users in doubt first:");
    for question in net.check() {
        println!("  {:>2} end user(s)  {question}", question.consumers);
    }

    // A reviewer answers: L4 tees into C2, which the drawing shows but the data do not state, and L2's feeder
    // label is a wrong record, to be fixed at the source. Every answer shows at once. Saved, they are replayed
    // after the next import.
    net.link_by("L4", "C2", "answer:ana")?;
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
    println!("Without K2, {} end user(s) lose supply.", net.count_behind("K2")?);
    Ok(())
}
