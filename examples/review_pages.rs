//! Measure a cold review and a warm deep page on invented, two-candidate ends.
use std::{hint::black_box, time::Instant};
use utilnet::{Coord, Element, Network, Role};
fn main() -> Result<(), utilnet::Error> {
    let n = std::env::args().nth(1).map(|s| s.parse::<usize>().unwrap()).unwrap_or(150000);
    let mut net = Network::new();
    // Each line touches one source at its start and two candidates at its far end.
    let mut order: Vec<_> = (0..n).collect();
    let mut seed = 42u64;
    for k in (1..n).rev() {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        order.swap(k, (seed >> 32) as usize % (k + 1));
    }
    for i in order {
        let x = (i % 1000) as f64 * 80.;
        let y = (i / 1000) as f64 * 80.;
        let ends = [Coord::new(x, y), Coord::new(x + 30., y)];
        for (j, p) in ends.iter().enumerate() {
            for k in 0..=j {
                net.add(Element::point(format!("K{i}.{j}.{k}"), Role::Source, "cabinet", *p))?;
            }
        }
        net.add(Element::line(format!("L{i}"), "cable", ends.to_vec()))?;
    }
    let start = Instant::now();
    let first = net.check_limit(20);
    println!("first {} rows {:?}", first.len(), start.elapsed());
    let offset = 100000.min(n.saturating_sub(20));
    let mut samples = Vec::new();
    for _ in 0..101 {
        let start = Instant::now();
        let rows = black_box(net.check_window(offset, 20));
        samples.push(start.elapsed());
        assert_eq!(rows.len(), 20.min(n - offset));
    }
    samples.sort_unstable();
    println!("offset {offset}, median {:?}, range {:?} to {:?}", samples[50], samples[0], samples[100]);
    Ok(())
}
