//! Geographic anchors with a bounded spring layout for missing positions.
use crate::{Coord, Error, Network, Shape};
use std::collections::{BTreeMap, HashMap, VecDeque};

const SPACING: f64 = 10.;

impl Network {
    /// One display position per element, sorted by id. Pass ids whose drawing positions
    /// should be ignored. Other points and the midpoints between line ends stay fixed.
    /// The drawing and connection evidence are never changed. For a purely schematic
    /// view pass all ids. Positions are illustrative, unsuitable for distance measurements.
    pub fn schematic(&self, movable: &[&str]) -> Result<BTreeMap<&str, Coord>, Error> {
        let mut free = vec![false; self.elements.len()];
        for &id in movable {
            free[self.index_of(id)?] = true;
        }
        let mut pos: Vec<_> = self
            .elements
            .iter()
            .map(|e| match &e.shape {
                Shape::Point(c) => *c,
                Shape::Line(p) => {
                    let (a, b) = (p[0], p[p.len() - 1]);
                    Coord::new((a.x + b.x) / 2., (a.y + b.y) / 2.)
                }
            })
            .collect();
        if !movable.is_empty() {
            let ix = self.inference();
            let mut order = vec![0; pos.len()];
            for (i, &r) in ix.rank.iter().enumerate() {
                order[r as usize] = i;
            }
            settle(&order, self.adjacency(), &free, &mut pos);
        }
        Ok(self.elements.iter().zip(pos).map(|(e, c)| (e.id.as_str(), c)).collect())
    }
}

fn settle(order: &[usize], adj: &[Vec<usize>], free: &[bool], pos: &mut [Coord]) {
    // Seed outward from every anchor. Unanchored components start on a regular grid.
    let mut seen: Vec<_> = free.iter().map(|f| !*f).collect();
    let mut queue: VecDeque<_> = order.iter().copied().filter(|&i| seen[i]).collect();
    let mut angle: f64 = 0.;
    let mut component = 0;
    let width = (pos.len() as f64).sqrt().ceil() as usize;
    for root in std::iter::once(None).chain(order.iter().copied().map(Some)) {
        if let Some(root) = root {
            if seen[root] {
                continue;
            }
            pos[root] = Coord::new(
                (component % width) as f64 * 4. * SPACING,
                (component / width) as f64 * 4. * SPACING,
            );
            component += 1;
            seen[root] = true;
            queue.push_back(root);
        }
        while let Some(i) = queue.pop_front() {
            for &j in &adj[i] {
                if !seen[j] {
                    seen[j] = true;
                    angle += 2.399963229728653; // golden angle separates siblings
                    pos[j] = Coord::new(pos[i].x + angle.cos() * SPACING, pos[i].y + angle.sin() * SPACING);
                    queue.push_back(j);
                }
            }
        }
    }
    let moving: Vec<_> = order.iter().copied().filter(|&i| free[i]).collect();
    let cell = |p: Coord| ((p.x / SPACING).floor() as i64, (p.y / SPACING).floor() as i64);
    let mut next = pos.to_vec();
    for _ in 0..40 {
        // Cap samples even when every anchor has identical coordinates.
        let mut grid: HashMap<_, Vec<usize>> = HashMap::new();
        for &i in order {
            let bucket = grid.entry(cell(pos[i])).or_default();
            if bucket.len() < 16 {
                bucket.push(i);
            }
        }
        let mut settled = true;
        for &i in &moving {
            let p = pos[i];
            let mut delta = Coord::new(0., 0.);
            let mut force = |j: usize, spring: bool| {
                let q = pos[j];
                let d = p.distance(q);
                if d == 0. || (!spring && d >= SPACING) {
                    return;
                }
                let scale = if spring { 0.35 / adj[i].len() as f64 } else { 0.12 };
                let f = scale * (d - SPACING);
                delta.x += ((q.x - p.x) / d) * f;
                delta.y += ((q.y - p.y) / d) * f;
            };
            for &j in &adj[i] {
                force(j, true);
            }
            let (x, y) = cell(p);
            for u in x - 1..=x + 1 {
                for v in y - 1..=y + 1 {
                    if let Some(bucket) = grid.get(&(u, v)) {
                        for &j in bucket {
                            force(j, false);
                        }
                    }
                }
            }
            settled &= delta.x.abs().max(delta.y.abs()) < 0.001;
            next[i] = Coord::new(p.x + delta.x, p.y + delta.y);
        }
        for &i in &moving {
            pos[i] = next[i];
        }
        if settled {
            break;
        }
    }
}
