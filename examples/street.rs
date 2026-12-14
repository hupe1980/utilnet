//! An invented street per 100 m: a cable along it, a cabinet at each end, a house connection every 10 m. In every
//! other street the last house is drawn half a metre beyond its service cable, as exports do.
//!
//! `cargo run --release --example street -- 22000` builds 22,000 streets (484,001 elements), surveys their line ends, infers their connections
//! and checks them, accepts every question as a reviewer replaying saved answers would, splits them into feeders, asks
//! for the houses behind every element, and prints the time each step takes.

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
            let off = if h == 9 && s % 2 == 1 { 0.5 } else { 0.0 };
            net.add(Element::point(
                format!("H{s}.{h}"),
                Role::Consumer,
                "house",
                Coord::new(x, y + 15.0 + off),
            ))?;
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

    // Before setting reach: how far do line ends stop from cabinets? The survey measures, the caller decides.
    let start = Instant::now();
    let survey = net.survey(5.0);
    let near_cabinet = survey.iter().filter(|s| s.nearest.iter().any(|n| n.kind == "cabinet")).count();
    let surveyed = start.elapsed();

    let start = Instant::now();
    // Inference runs on the first read after a change.
    net.set_reach(Reach::new().object("cabinet", 1.0).lines(0.5));
    let connections = net.connection_count();
    let connected = start.elapsed();

    let start = Instant::now();
    let rows = net.iter_connections().len();
    let ordered = start.elapsed();
    assert_eq!(rows, connections);
    let start = Instant::now();
    let page_size = std::hint::black_box(net.connection_window(rows / 2, 20).collect::<Vec<_>>()).len();
    let paged = start.elapsed();
    assert_eq!(page_size, (rows - rows / 2).min(20));

    let start = Instant::now();
    let questions = net.check();
    let checked = start.elapsed();

    // Saved answers, replayed: one call per question, then the check is empty.
    let saved: Vec<String> = questions.iter().map(|q| q.id.clone()).collect();
    let start = Instant::now();
    for id in &saved {
        net.accept(id)?;
    }
    let open = net.check().len();
    let answered = start.elapsed();

    let start = Instant::now();
    let feeders = net.feeders();
    let split = start.elapsed();

    // How many houses hang on each element: the colour of a map. Every answer reads one index.
    let start = Instant::now();
    let ids: Vec<String> = net.elements().map(|e| e.id.clone()).collect();
    let mut behind = 0;
    for id in &ids {
        behind += net.count_behind(id)?;
    }
    let traced = start.elapsed();

    println!("{} elements, {connections} connections", net.elements().count());
    println!("ordered in {ordered:?}, borrowed {} middle rows in {paged:?}", page_size);
    println!(
        "built in {built:?}, connected in {connected:?}, checked in {checked:?} ({} questions)",
        questions.len()
    );
    println!(
        "{} line ends surveyed within 5 m in {surveyed:?} ({near_cabinet} near a cabinet)",
        survey.len()
    );
    println!("{} answers replayed and checked again in {answered:?} ({open} questions left)", saved.len());
    println!("{} feeders in {split:?}", feeders.len());
    println!("consumers behind every element counted in {traced:?} ({behind} in all)");
    let start = Instant::now();
    let listed = net.consumers_behind("C0")?.len();
    println!("listed the {listed} houses behind the first street's cable in {:?}", start.elapsed());
    for q in questions.iter().take(3) {
        println!("{q}");
    }
    assert_eq!(open, 0);
    Ok(())
}
