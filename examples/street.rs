//! An invented street per 100 m: a cable along it, a cabinet at each end, a house connection every 10 m.
//!
//! `cargo run --release --example street -- 20000` builds 20,000 streets (about 400,000 elements), connects and checks
//! them, and prints the time each step takes.

use std::time::Instant;

use utilnet::{Coord, Element, Network, Reach, Role};

fn main() -> Result<(), utilnet::Error> {
    let streets: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1000);
    let start = Instant::now();
    let mut net = Network::new();
    net.add(Element::point("S", Role::Source, "station", Coord::new(-1.0, 0.0)))?;
    for s in 0..streets {
        let y = s as f64 * 50.0;
        let (x0, x1) = (0.0, 100.0);
        net.add(Element::point(format!("K{s}a"), Role::Device, "cabinet", Coord::new(x0, y)))?;
        net.add(Element::point(format!("K{s}b"), Role::Device, "cabinet", Coord::new(x1, y)))?;
        net.add(Element::line(
            format!("C{s}"),
            "NAYY 4x150",
            vec![Coord::new(x0 + 0.5, y), Coord::new(x1 - 0.5, y)],
        ))?;
        for h in 1..10 {
            let x = h as f64 * 10.0;
            net.add(Element::point(format!("H{s}.{h}"), Role::Consumer, "house", Coord::new(x, y + 15.0)))?;
            net.add(Element::line(
                format!("C{s}.{h}"),
                "NAYY 4x35",
                vec![Coord::new(x, y + 0.2), Coord::new(x, y + 15.0)],
            ))?;
        }
        // The streets hang on one another along the cabinets, as a feeder would.
        if s > 0 {
            net.add(Element::line(
                format!("V{s}"),
                "NAYY 4x150",
                vec![Coord::new(x0, y - 50.0), Coord::new(x0, y)],
            ))?;
        }
    }
    net.add(Element::line("V0", "NAYY 4x150", vec![Coord::new(-1.0, 0.0), Coord::new(0.0, 0.0)]))?;
    let built = start.elapsed();

    let start = Instant::now();
    let questions = net.connect(&Reach::new().object("cabinet", 1.0).lines(0.5));
    let connected = start.elapsed();

    let start = Instant::now();
    let check = net.check();
    let checked = start.elapsed();

    let start = Instant::now();
    let behind = net.consumers_behind("C0")?.len();
    let traced = start.elapsed();

    println!("{} elements, {} connections", net.elements().count(), net.connections().count());
    println!("built in {built:?}, connected in {connected:?} ({} questions)", questions.len());
    println!(
        "checked in {checked:?} ({} questions), traced in {traced:?} ({behind} houses behind C0)",
        check.len()
    );
    for q in questions.iter().take(3) {
        println!("{q}");
    }
    Ok(())
}
