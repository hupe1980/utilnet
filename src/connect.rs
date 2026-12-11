//! Finding the connections that only the drawing shows.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::check::{Question, QuestionKind};
use crate::geom::{Grid, to_line};
use crate::{Coord, Network, Role, Shape};

/// How close two ends must be to touch: one millimetre, the precision of a drawing.
pub const TOUCH: f64 = 0.001;

/// How a connection is known.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Basis {
    /// The source data state it.
    Recorded,
    /// Inferred from the drawing.
    Inferred(Evidence),
}

/// The evidence for an inferred connection, strongest first.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Evidence {
    /// The end of a line lies within [`TOUCH`] of a point or of another line's end.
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
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Reach {
    objects: HashMap<String, f64>,
    lines: Option<f64>,
}

impl Reach {
    /// Touch only.
    pub fn new() -> Reach {
        Reach::default()
    }

    /// Objects of this kind are reached within `metres` of their point.
    pub fn object(mut self, kind: impl Into<String>, metres: f64) -> Reach {
        self.objects.insert(kind.into(), metres.max(0.0));
        self
    }

    /// A line end that stops within `metres` of exactly one other line, and of no object, joins that line.
    ///
    /// Off unless set: ends that stop beside another line belong to a different cable more often than not.
    pub fn lines(mut self, metres: f64) -> Reach {
        self.lines = Some(metres.max(0.0));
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
    /// Infers the connections at the ends of lines from the drawing, and returns what it could not settle.
    ///
    /// Each end of each line is joined by the strongest evidence, in this order:
    ///
    /// 1. **Recorded:** a connection from [`link`](Network::link) at this end; the end is left alone.
    /// 2. **Touch:** every point within [`TOUCH`]; if there is none, every end of another line within it.
    /// 3. **Near an object:** exactly one object of a kind with a [`Reach`] within that reach.
    /// 4. **Near another line:** exactly one other line within [`Reach::lines`], if set.
    /// 5. Otherwise a question: several candidates, or none.
    ///
    /// A line that merely crosses another is not joined to it. Earlier inferred connections are replaced; recorded
    /// ones stay. The questions are kept for [`check`](Network::check) as well.
    pub fn connect(&mut self, reach: &Reach) -> Vec<Question> {
        self.links.retain(|l| l.basis == Basis::Recorded);
        self.pairs = self.links.iter().enumerate().map(|(k, l)| ((l.a.min(l.b), l.a.max(l.b)), k)).collect();
        let mut recorded_partners: Vec<Vec<usize>> = vec![Vec::new(); self.elements.len()];
        for l in &self.links {
            recorded_partners[l.a].push(l.b);
            recorded_partners[l.b].push(l.a);
        }
        let cell = (reach.max() * 2.0).max(25.0);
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

        let mut found: Vec<(usize, usize, Evidence)> = Vec::new();
        let mut questions = Vec::new();
        for (i, e) in self.elements.iter().enumerate() {
            let Some([start, end]) = e.ends().filter(|_| e.role == Role::Line) else { continue };
            let recorded = self.recorded_ends(&recorded_partners[i], start, end);
            for (which, at, covered) in [("start", start, recorded[0]), ("end", end, recorded[1])] {
                if covered {
                    continue;
                }
                // An end on a point joins the point only, so that two cables at an open switch stay apart.
                let mut touching: Vec<usize> = points
                    .candidates(at, TOUCH)
                    .into_iter()
                    .filter(|&j| self.point(j).distance(at) <= TOUCH)
                    .collect();
                if touching.is_empty() {
                    touching = ends
                        .candidates(at, TOUCH)
                        .into_iter()
                        .filter(|&j| {
                            j != i
                                && self.elements[j]
                                    .ends()
                                    .is_some_and(|[s, t]| s.distance(at) <= TOUCH || t.distance(at) <= TOUCH)
                        })
                        .collect();
                }
                if !touching.is_empty() {
                    found.extend(touching.into_iter().map(|j| (i, j, Evidence::Touch)));
                    continue;
                }
                let near: Vec<(usize, f64)> = points
                    .candidates(at, reach.max())
                    .into_iter()
                    .filter_map(|j| {
                        let r = reach.of(&self.elements[j].kind)?;
                        let d = self.point(j).distance(at);
                        (d <= r).then_some((j, d))
                    })
                    .collect();
                match near.as_slice() {
                    [(j, d)] => {
                        found.push((i, *j, Evidence::NearObject { metres: *d }));
                        continue;
                    }
                    [] => {}
                    several => {
                        questions.push(self.question(QuestionKind::SeveralCandidates, i, which, at, several));
                        continue;
                    }
                }
                if let Some(r) = reach.lines {
                    let near: Vec<(usize, f64)> = segments
                        .candidates(at, r)
                        .into_iter()
                        .filter(|&j| j != i)
                        .filter_map(|j| {
                            let Shape::Line(line) = &self.elements[j].shape else { return None };
                            let d = to_line(at, line);
                            (d <= r).then_some((j, d))
                        })
                        .collect();
                    match near.as_slice() {
                        [(j, d)] => {
                            found.push((i, *j, Evidence::NearLine { metres: *d }));
                            continue;
                        }
                        [] => {}
                        several => {
                            questions.push(self.question(
                                QuestionKind::SeveralCandidates,
                                i,
                                which,
                                at,
                                several,
                            ));
                            continue;
                        }
                    }
                }
                questions.push(self.question(QuestionKind::LooseEnd, i, which, at, &[]));
            }
        }

        for (a, b, evidence) in found {
            self.join(a, b, Basis::Inferred(evidence));
        }
        self.questions = questions.clone();
        questions
    }

    fn point(&self, i: usize) -> Coord {
        match &self.elements[i].shape {
            Shape::Point(c) => *c,
            Shape::Line(line) => line[0],
        }
    }

    /// Which ends of a line its recorded partners already cover: a partner covers the end it is nearer to.
    fn recorded_ends(&self, partners: &[usize], start: Coord, end: Coord) -> [bool; 2] {
        let mut covered = [false; 2];
        for &j in partners {
            let distance = |at: Coord| match &self.elements[j].shape {
                Shape::Point(c) => c.distance(at),
                Shape::Line(line) => to_line(at, line),
            };
            let (ds, de) = (distance(start), distance(end));
            covered[0] |= ds <= de;
            covered[1] |= de <= ds;
        }
        covered
    }

    fn question(
        &self,
        kind: QuestionKind,
        i: usize,
        which: &str,
        at: Coord,
        candidates: &[(usize, f64)],
    ) -> Question {
        let id = &self.elements[i].id;
        let mut elements = vec![id.clone()];
        let mut sorted = candidates.to_vec();
        sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
        elements.extend(sorted.iter().map(|(j, _)| self.elements[*j].id.clone()));
        let prefix = match kind {
            QuestionKind::LooseEnd => "loose-end",
            _ => "several-candidates",
        };
        Question { id: format!("{prefix}:{id}:{which}"), kind, elements, at: Some(at) }
    }
}
