//! Distances and a grid for positions near each other.

use std::collections::HashMap;

use crate::Coord;

/// The distance from a point to a segment.
pub(crate) fn to_segment(p: Coord, a: Coord, b: Coord) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    p.distance(Coord::new(a.x + t * dx, a.y + t * dy))
}

/// How far along a segment, from `a`, the point of it nearest to `p` lies.
pub(crate) fn along_segment(p: Coord, a: Coord, b: Coord) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return 0.0;
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    t * len2.sqrt()
}

/// How far along a line, from its start, the point of it nearest to `p` lies; the first nearest segment wins.
pub(crate) fn along(p: Coord, line: &[Coord]) -> f64 {
    let (mut best, mut at, mut walked) = (f64::INFINITY, 0.0, 0.0);
    for w in line.windows(2) {
        let d = to_segment(p, w[0], w[1]);
        if d < best {
            best = d;
            at = walked + along_segment(p, w[0], w[1]);
        }
        walked += w[0].distance(w[1]);
    }
    at
}

/// The distance from a point to a line of several segments.
pub(crate) fn to_line(p: Coord, line: &[Coord]) -> f64 {
    match line {
        [only] => p.distance(*only),
        _ => line.windows(2).map(|w| to_segment(p, w[0], w[1])).fold(f64::INFINITY, f64::min),
    }
}

/// Values filed by the cells their positions or boxes touch.
pub(crate) struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Grid {
    pub(crate) fn new(cell: f64) -> Grid {
        Grid { cell, cells: HashMap::new() }
    }

    fn key(&self, c: Coord) -> (i64, i64) {
        ((c.x / self.cell).floor() as i64, (c.y / self.cell).floor() as i64)
    }

    pub(crate) fn insert_point(&mut self, c: Coord, value: usize) {
        self.cells.entry(self.key(c)).or_default().push(value);
    }

    /// Keep the smallest tie breaker in each group. Only valid when an entire group
    /// occupies one cell and all its members give the same distance for every query.
    pub(crate) fn retain_representatives<K: Ord, T: Ord>(&mut self, key: impl Fn(usize) -> (K, T)) {
        for cell in self.cells.values_mut().filter(|v| v.len() > 1) {
            cell.sort_unstable_by_key(|&i| key(i));
            cell.dedup_by_key(|i| key(*i).0);
        }
    }

    /// Files a segment in every cell it passes, piece by piece, so that a long diagonal stays cheap.
    pub(crate) fn insert_segment(&mut self, a: Coord, b: Coord, value: usize) {
        let pieces = (a.distance(b) / self.cell).ceil().max(1.0) as usize;
        let at = |t: f64| Coord::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        for n in 0..pieces {
            let (ka, kb) =
                (self.key(at(n as f64 / pieces as f64)), self.key(at((n + 1) as f64 / pieces as f64)));
            for x in ka.0.min(kb.0)..=ka.0.max(kb.0) {
                for y in ka.1.min(kb.1)..=ka.1.max(kb.1) {
                    let cell = self.cells.entry((x, y)).or_default();
                    if cell.last() != Some(&value) {
                        cell.push(value);
                    }
                }
            }
        }
    }

    /// The values filed within `radius` of `c`, each once and sorted, as candidates to measure.
    pub(crate) fn candidates(&self, c: Coord, radius: f64) -> Vec<usize> {
        let (cx, cy) = self.key(c);
        let rings = (radius / self.cell).ceil() as i64;
        let mut out = Vec::new();
        for x in cx - rings..=cx + rings {
            for y in cy - rings..=cy + rings {
                if let Some(values) = self.cells.get(&(x, y)) {
                    out.extend_from_slice(values);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distance() {
        let (a, b) = (Coord::new(0.0, 0.0), Coord::new(10.0, 0.0));
        assert_eq!(to_segment(Coord::new(5.0, 3.0), a, b), 3.0);
        assert_eq!(to_segment(Coord::new(13.0, 4.0), a, b), 5.0);
        assert_eq!(to_segment(Coord::new(1.0, 1.0), a, a), 2f64.sqrt());
        assert_eq!(along_segment(Coord::new(4.0, 3.0), a, b), 4.0);
        let bent = [a, b, Coord::new(10.0, 10.0)];
        assert_eq!(along(Coord::new(11.0, 6.0), &bent), 16.0);
        assert_eq!(along(Coord::new(-5.0, 0.0), &bent), 0.0);
    }

    #[test]
    fn long_segments_are_found_in_the_middle() {
        let mut grid = Grid::new(25.0);
        grid.insert_segment(Coord::new(0.0, 0.0), Coord::new(1000.0, 0.0), 7);
        assert_eq!(grid.candidates(Coord::new(500.0, 1.0), 2.0), [7]);
        assert!(grid.candidates(Coord::new(500.0, 100.0), 2.0).is_empty());
    }
}
