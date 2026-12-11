//! Finding the connections that only the drawing shows.

use std::cmp::Ordering;
use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::check::{Question, QuestionKind};
use crate::geom::{Grid, to_line, to_segment};
use crate::{Coord, Network, Role, Shape};

/// How close two ends must be to touch: one millimetre, the precision of a drawing.
pub const TOUCH: f64 = 0.001;

/// The most candidates a question lists, nearest first. A line end touching more than this many other line ends is a
/// question too: no joint is built with ten cables meeting and no device drawn.
pub const CANDIDATES: usize = 8;

/// No reach is longer than the coordinate range's diagonal; larger values are taken as this.
const MAX_REACH: f64 = 3e8;

/// How a connection is known.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Basis {
    /// The source data state it.
    Recorded,
    /// Inferred from the drawing.
    Inferred(Evidence),
}

impl Basis {
    /// Recorded, then touch, near an object, near a line; within one kind the shorter distance.
    fn rank(&self) -> (u8, f64) {
        match self {
            Basis::Recorded => (0, 0.0),
            Basis::Inferred(Evidence::Touch) => (1, 0.0),
            Basis::Inferred(Evidence::NearObject { metres }) => (2, *metres),
            Basis::Inferred(Evidence::NearLine { metres }) => (3, *metres),
        }
    }

    pub(crate) fn stronger_than(&self, other: &Basis) -> bool {
        let (a, b) = (self.rank(), other.rank());
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)) == Ordering::Less
    }
}

/// The evidence for an inferred connection, strongest first.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Evidence {
    /// The end of a line lies within [`TOUCH`] of exactly one point, or of other lines' ends.
    Touch,
    /// The end of a line stops within reach of exactly one object.
    NearObject {
        /// How far away, in metres.
        metres: f64,
    },
    /// The end of a line stops within reach of exactly one other line.
    NearLine {
        /// How far away, in metres.
        metres: f64,
    },
}

/// How far the end of a line may stop from what it joins, per kind of object.
///
/// There is no default and no single tolerance: a cable stops at the wall of a station, not at its point, and the
/// distance differs by kind and by source. A kind without a reach is joined by touch only.
///
/// The larger the reach, the more candidates each line end has to measure: a reach of metres is what drawings need.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Reach {
    objects: HashMap<String, f64>,
    lines: Option<f64>,
}

fn metres(m: f64) -> f64 {
    if m.is_nan() { 0.0 } else { m.clamp(0.0, MAX_REACH) }
}

impl Reach {
    /// Touch only.
    pub fn new() -> Reach {
        Reach::default()
    }

    /// Objects of this kind are reached within `metres` of their point.
    pub fn object(mut self, kind: impl Into<String>, metres: f64) -> Reach {
        self.objects.insert(kind.into(), self::metres(metres));
        self
    }

    /// A line end that stops within `metres` of exactly one other line, and of no object, joins that line.
    ///
    /// Off unless set: ends that stop beside another line belong to a different cable more often than not.
    pub fn lines(mut self, metres: f64) -> Reach {
        self.lines = Some(self::metres(metres));
        self
    }

    fn of(&self, kind: &str) -> Option<f64> {
        self.objects.get(kind).copied()
    }

    fn max(&self) -> f64 {
        self.objects.values().copied().chain(self.lines).fold(TOUCH, f64::max)
    }
}

impl Network {
    /// Infers the connections at the ends of lines from the drawing.
    ///
    /// Each end of each line is joined by the strongest evidence, in this order:
    ///
    /// 1. **Recorded:** a connection from [`link`](Network::link) at this end; the end is left alone.
    /// 2. **Touch:** exactly one point within [`TOUCH`]; if there is none, every end of another line within it (up to
    ///    [`CANDIDATES`]).
    /// 3. **Near an object:** exactly one object of a kind with a [`Reach`] within that reach.
    /// 4. **Near another line:** exactly one other line within [`Reach::lines`], if set.
    /// 5. Otherwise a question: several candidates, or none. Read them with [`check`](Network::check).
    ///
    /// Pairs answered as not joined with [`separate`](Network::separate) are no candidates at any step.
    ///
    /// A line that merely crosses another is not joined to it. Earlier inferred connections are replaced; recorded
    /// ones stay. The result does not depend on the order in which elements were added, and the work grows with the
    /// number of elements, not with the length of the lines.
    pub fn connect(&mut self, reach: &Reach) {
        self.changed();
        self.links.retain(|l| l.basis == Basis::Recorded);
        self.pairs = self.links.iter().enumerate().map(|(k, l)| ((l.a.min(l.b), l.a.max(l.b)), k)).collect();
        let mut recorded_partners: Vec<Vec<usize>> = vec![Vec::new(); self.elements.len()];
        for l in &self.links {
            recorded_partners[l.a].push(l.b);
            recorded_partners[l.b].push(l.a);
        }
        let rank = self.ranks();

        // Cells grow with the total length of the lines, so that filing them stays within a constant times the
        // number of points, ends and segments, however long one of them is.
        let (mut count, mut length) = (0usize, 0.0f64);
        for e in &self.elements {
            match (&e.shape, e.role) {
                (Shape::Point(_), _) => count += 1,
                (Shape::Line(line), Role::Line) => {
                    count += 2 + line.len() - 1;
                    length += line.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
                }
                _ => {}
            }
        }
        let cell = (reach.max() * 2.0).max(25.0).max(length / (4.0 * count.max(1) as f64));
        let mut points = Grid::new(cell);
        let mut ends = Grid::new(cell);
        let mut segments = Grid::new(cell);
        for (i, e) in self.elements.iter().enumerate() {
            match (&e.shape, e.role) {
                (Shape::Point(c), _) => points.insert_point(*c, i),
                (Shape::Line(line), Role::Line) => {
                    ends.insert_point(line[0], i);
                    ends.insert_point(line[line.len() - 1], i);
                    for w in line.windows(2) {
                        segments.insert_segment(w[0], w[1], i);
                    }
                }
                _ => {}
            }
        }

        let by_distance = |v: &mut Vec<(usize, f64)>| {
            v.sort_by(|a, b| a.1.total_cmp(&b.1).then(rank[a.0].cmp(&rank[b.0])));
        };
        // A pair answered as not joined is no candidate: the remaining evidence decides.
        let apart = |i: usize, j: usize| self.apart.contains(&(i.min(j), i.max(j)));
        let mut found: Vec<(usize, usize, Evidence)> = Vec::new();
        let mut questions = Vec::new();
        for (i, e) in self.elements.iter().enumerate() {
            let Some([start, end]) = e.ends().filter(|_| e.role == Role::Line) else { continue };
            let recorded = self.recorded_ends(i, &recorded_partners[i]);
            for (which, at, covered) in [("start", start, recorded[0]), ("end", end, recorded[1])] {
                if covered {
                    continue;
                }
                // An end on a point joins that point only, so that two cables at an open switch stay apart.
                let mut touching: Vec<(usize, f64)> = points
                    .candidates(at, TOUCH)
                    .into_iter()
                    .filter(|&j| !apart(i, j))
                    .map(|j| (j, self.point(j).distance(at)))
                    .filter(|&(_, d)| d <= TOUCH)
                    .collect();
                by_distance(&mut touching);
                match touching.len() {
                    0 => {}
                    1 => {
                        found.push((i, touching[0].0, Evidence::Touch));
                        continue;
                    }
                    _ => {
                        questions.push(self.question(i, which, at, &touching));
                        continue;
                    }
                }
                let mut touching: Vec<(usize, f64)> = ends
                    .candidates(at, TOUCH)
                    .into_iter()
                    .filter(|&j| j != i && !apart(i, j))
                    .filter_map(|j| {
                        let [s, t] = self.elements[j].ends()?;
                        let d = s.distance(at).min(t.distance(at));
                        (d <= TOUCH).then_some((j, d))
                    })
                    .collect();
                if touching.len() > CANDIDATES {
                    by_distance(&mut touching);
                    questions.push(self.question(i, which, at, &touching));
                    continue;
                }
                if !touching.is_empty() {
                    found.extend(touching.into_iter().map(|(j, _)| (i, j, Evidence::Touch)));
                    continue;
                }
                let mut near: Vec<(usize, f64)> = points
                    .candidates(at, reach.max())
                    .into_iter()
                    .filter(|&j| !apart(i, j))
                    .filter_map(|j| {
                        let r = reach.of(&self.elements[j].kind)?;
                        let d = self.point(j).distance(at);
                        (d <= r).then_some((j, d))
                    })
                    .collect();
                match near.len() {
                    0 => {}
                    1 => {
                        found.push((i, near[0].0, Evidence::NearObject { metres: near[0].1 }));
                        continue;
                    }
                    _ => {
                        by_distance(&mut near);
                        questions.push(self.question(i, which, at, &near));
                        continue;
                    }
                }
                if let Some(r) = reach.lines {
                    let mut near: Vec<(usize, f64)> = segments
                        .candidates(at, r)
                        .into_iter()
                        .filter(|&j| j != i && !apart(i, j))
                        .filter_map(|j| {
                            let Shape::Line(line) = &self.elements[j].shape else { return None };
                            let d = to_line(at, line);
                            (d <= r).then_some((j, d))
                        })
                        .collect();
                    match near.len() {
                        0 => {}
                        1 => {
                            found.push((i, near[0].0, Evidence::NearLine { metres: near[0].1 }));
                            continue;
                        }
                        _ => {
                            by_distance(&mut near);
                            questions.push(self.question(i, which, at, &near));
                            continue;
                        }
                    }
                }
                questions.push(Question {
                    id: format!("loose-end:{}:{which}", e.id),
                    kind: QuestionKind::LooseEnd,
                    elements: vec![e.id.clone()],
                    at: Some(at),
                    consumers: 0,
                });
            }
        }

        for (a, b, evidence) in found {
            self.join(a, b, Basis::Inferred(evidence));
        }
        self.questions = questions;
    }

    /// Each element's position when sorted by id.
    pub(crate) fn ranks(&self) -> Vec<u32> {
        let mut order: Vec<usize> = (0..self.elements.len()).collect();
        order.sort_unstable_by(|&a, &b| self.elements[a].id.cmp(&self.elements[b].id));
        let mut rank = vec![0u32; order.len()];
        for (r, &i) in order.iter().enumerate() {
            rank[i] = r as u32;
        }
        rank
    }

    fn point(&self, i: usize) -> Coord {
        match &self.elements[i].shape {
            Shape::Point(c) => *c,
            Shape::Line(line) => line[0],
        }
    }

    /// Which ends of a line its recorded partners already cover. A partner covers the end it is nearer to, if it lies
    /// at that end rather than beside the line: a cabinet the cable stops short of covers that end, a service cable
    /// recorded as a tee in the middle covers neither.
    fn recorded_ends(&self, i: usize, partners: &[usize]) -> [bool; 2] {
        let mut covered = [false; 2];
        let Shape::Line(line) = &self.elements[i].shape else { return covered };
        let n = line.len();
        let ends = [(line[0], line[1]), (line[n - 1], line[n - 2])];
        for &j in partners {
            // How far each end is from the partner, and the partner's point nearest to it.
            let [s, e] = ends.map(|(at, _)| match &self.elements[j].shape {
                Shape::Point(c) => (c.distance(at), *c),
                Shape::Line(other) => {
                    let (a, b) = (other[0], other[other.len() - 1]);
                    (to_line(at, other), if a.distance(at) <= b.distance(at) { a } else { b })
                }
            });
            let at_end =
                |(d, near): (f64, Coord), (at, next): (Coord, Coord)| d <= to_segment(near, at, next) + TOUCH;
            covered[0] |= s.0 <= e.0 && at_end(s, ends[0]);
            covered[1] |= e.0 <= s.0 && at_end(e, ends[1]);
        }
        covered
    }

    /// A question about a line end with several candidates, already sorted nearest first.
    fn question(&self, i: usize, which: &str, at: Coord, sorted: &[(usize, f64)]) -> Question {
        let id = &self.elements[i].id;
        let mut elements = vec![id.clone()];
        elements.extend(sorted.iter().take(CANDIDATES).map(|(j, _)| self.elements[*j].id.clone()));
        Question {
            id: format!("several-candidates:{id}:{which}"),
            kind: QuestionKind::SeveralCandidates,
            elements,
            at: Some(at),
            consumers: 0,
        }
    }
}
