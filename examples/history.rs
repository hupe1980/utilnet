//! Repeated record operations on invented networks. Run with cargo run --release --example history.
use std::{hint::black_box, time::Instant};
use utilnet::{Coord, Edit, Element, LineEnd, MemoryStore, Role, Store};

fn put(i: usize, kind: &str) -> Edit {
    Edit::Put(Element::point(i.to_string(), Role::Device, kind, Coord::new(i as f64, 0.)))
}
fn measure(name: &str, mut work: impl FnMut()) {
    let mut times = [0; 5];
    for t in &mut times {
        let start = Instant::now();
        work();
        *t = start.elapsed().as_micros();
    }
    times.sort_unstable();
    println!("{name}: {} us [{}..{}]", times[2], times[0], times[4]);
}
fn main() {
    let n = std::env::args().nth(1).map(|s| s.parse::<usize>().unwrap()).unwrap_or(1000);
    assert!((2..=100_000).contains(&n));
    let edits: Vec<_> = (0..n).map(|i| put(i, "joint")).collect();
    let mut s = MemoryStore::new();
    let initial = s.apply(&edits, 0, 0).unwrap();
    let hub: Vec<_> = (1..n).map(|i| Edit::link("0", i.to_string())).collect();
    let linked = s.apply(&hub, 1, initial).unwrap();
    if std::env::args().nth(2).as_deref() == Some("memory") {
        black_box(s.at(1, linked).unwrap());
        return;
    }
    measure("batch", || {
        black_box(MemoryStore::new().apply(&edits, 0, 0).unwrap());
    });
    measure("singleton inserts", || {
        let mut book = MemoryStore::new();
        for e in &edits {
            book.apply(std::slice::from_ref(e), 0, book.head().unwrap()).unwrap();
        }
    });
    let changes = [put(0, "x"), put(0, "y")];
    for correction in [false, true] {
        measure(if correction { "overwrite with 1% corrections" } else { "overwrite" }, || {
            let mut book = MemoryStore::new();
            for i in 0..n {
                let day = if correction && i % 100 == 99 { i - 50 } else { i };
                book.apply(&changes[i % 2..=i % 2], day as i32, book.head().unwrap()).unwrap();
            }
        });
    }
    for (name, version) in [("latest read", linked), ("old read", initial)] {
        measure(name, || {
            black_box(s.at(1, version).unwrap());
        });
    }
    let mut plans = edits.clone();
    plans.push(Edit::Put(Element::line("L", "line", vec![Coord::new(0., 0.), Coord::new(1., 0.)])));
    plans.extend((0..n).map(|i| Edit::name_end("L", LineEnd::End, i.to_string(), "to")));
    let mut named = MemoryStore::new();
    let version = named.apply(&plans, 0, 0).unwrap();
    measure("named snapshot", || {
        black_box(named.at(0, version).unwrap());
    });
    let snapshot = named.at(0, version).unwrap();
    measure("record export", || {
        black_box(snapshot.record_edits());
    });
    let rejected = [put(0, "change"), Edit::Remove("missing".into())];
    measure("reject last", || {
        assert!(s.apply(&rejected, 2, linked).is_err());
    });
    measure("remove and re-add hub", || {
        let v = s.apply(&[Edit::Remove("0".into()), put(0, "joint")], 2, s.head().unwrap()).unwrap();
        s.apply(&hub, 2, v).unwrap();
    });
}
