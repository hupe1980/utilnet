//! A survey of line ends: how far the drawing's lines stop from what lies around them, to set reach from evidence.

use std::cmp::Ordering;
use std::collections::BTreeMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::geom::{Grid, to_segment};
use crate::{Coord, Network, Role, Shape, TOUCH};

/// The farthest a [survey](Network::survey) looks from a line end, in metres.
pub const SURVEY_MAX: f64 = 100.0;

/// One end of a line: its first or its last point, as question ids spell them (`:start`, `:end`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
pub enum LineEnd {
    /// The line's first point.
    Start,
    /// The line's last point.
    End,
}

/// What a [`Nearest`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
pub enum Near {
    /// A point: a station, cabinet, joint, house.
    Point,
    /// An end of another line.
    LineEnd,
    /// Another line, anywhere along it, its ends included.
    Line,
}

/// An element near a line end, and how far.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Nearest {
    /// The element's id.
    pub id: String,
    /// The element's kind.
    pub kind: String,
    /// A point, another line's end, or another line.
    pub near: Near,
    /// The distance from the line end, in metres.
    pub metres: f64,
}

/// One end of one line and what lies nearest to it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct EndSurvey {
    /// The line's id.
    pub line: String,
    /// Which end.
    pub end: LineEnd,
    /// Where it is.
    pub at: Coord,
    /// The nearest point of each kind, the nearest end of another line and the nearest other line, each within the
    /// distance surveyed; nearest first, then by kind, then by id. Empty when nothing is near.
    pub nearest: Vec<Nearest>,
}

/// The nearer of two (distance, id) pairs; ties by id.
fn nearer(a: (f64, &str), b: (f64, &str)) -> bool {
    a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)) == Ordering::Less
}

impl Network {
    /// Every end of every line with what lies nearest to it within `metres`: the nearest point of each kind, the
    /// nearest end of another line and the nearest other line, with distances. By line id, start before end.
    ///
    /// The survey describes the drawing, to set [reach](crate::Reach) from: how far cables stop from stations,
    /// cabinets and houses, per kind, and how many meet another cable. It joins nothing and changes nothing;
    /// separations, recorded links, sites and open states do not change it. Containers are neither surveyed nor
    /// listed. `metres` is taken as at least 1 mm and at most [`SURVEY_MAX`].
    ///
    /// ```
    /// use utilnet::{Coord, Element, Near, Network, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::point("S", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    /// net.add(Element::line("C", "cable", vec![Coord::new(1.5, 0.0), Coord::new(80.0, 0.0)]))?;
    ///
    /// let survey = net.survey(5.0);
    /// let start = &survey[0];
    /// assert_eq!(start.nearest[0].id, "S");
    /// assert_eq!(start.nearest[0].near, Near::Point);
    /// assert_eq!(start.nearest[0].metres, 1.5);
    /// assert!(survey[1].nearest.is_empty(), "nothing within 5 m of the far end");
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn survey(&self, metres: f64) -> Vec<EndSurvey> {
        let r = if metres.is_nan() { TOUCH } else { metres.clamp(TOUCH, SURVEY_MAX) };
        let e = &self.elements;
        let line = |i: usize| match (&e[i].shape, e[i].role) {
            (Shape::Line(line), Role::Line) if !e[i].recorded_only => Some(line.as_slice()),
            _ => None,
        };

        // Cells as inference sizes them: a long line stays as cheap as a short one.
        let (mut count, mut length) = (0usize, 0.0f64);
        for el in e {
            if el.recorded_only {
                continue;
            }
            match (&el.shape, el.role) {
                (Shape::Line(l), Role::Line) => {
                    count += l.len() + 1;
                    length += l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
                }
                (Shape::Point(_), _) => count += 1,
                _ => {}
            }
        }
        let cell = (r * 2.0).max(25.0).max(length / (4.0 * count.max(1) as f64));
        let (mut points, mut ends, mut segments) = (Grid::new(cell), Grid::new(cell), Grid::new(cell));
        let mut segment: Vec<(usize, usize)> = Vec::new();
        for (i, el) in e.iter().enumerate() {
            if el.recorded_only {
                continue;
            }
            match (&el.shape, el.role) {
                (Shape::Point(c), role) if role != Role::Container => points.insert_point(*c, i),
                (Shape::Line(l), Role::Line) => {
                    ends.insert_point(l[0], i);
                    ends.insert_point(l[l.len() - 1], i);
                    for (k, w) in l.windows(2).enumerate() {
                        segments.insert_segment(w[0], w[1], segment.len());
                        segment.push((i, k));
                    }
                }
                _ => {}
            }
        }

        // A survey returns one nearest point per kind. Coincident points always tie.
        // This is local to the survey grid. Inference still sees every stacked point.
        let bits = |x: f64| if x == 0. { 0 } else { x.to_bits() };
        points.retain_representatives(|i| {
            let Shape::Point(c) = e[i].shape else { unreachable!("point grid") };
            ((bits(c.x), bits(c.y), &e[i].kind), &e[i].id)
        });

        let mut lines: Vec<usize> = (0..e.len()).filter(|&i| line(i).is_some()).collect();
        lines.sort_unstable_by(|&a, &b| e[a].id.cmp(&e[b].id));
        let mut out = Vec::with_capacity(lines.len() * 2);
        for i in lines {
            let own = line(i).unwrap_or_default();
            for (end, at) in [(LineEnd::Start, own[0]), (LineEnd::End, own[own.len() - 1])] {
                // The nearest point per kind.
                let mut by_kind: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
                for j in points.candidates(at, r) {
                    let Shape::Point(c) = e[j].shape else { continue };
                    let d = at.distance(c);
                    if d > r {
                        continue;
                    }
                    let best = by_kind.entry(e[j].kind.as_str()).or_insert((d, j));
                    if nearer((d, &e[j].id), (best.0, &e[best.1].id)) {
                        *best = (d, j);
                    }
                }
                let mut nearest: Vec<Nearest> = by_kind
                    .into_values()
                    .map(|(d, j)| Nearest {
                        id: e[j].id.clone(),
                        kind: e[j].kind.clone(),
                        near: Near::Point,
                        metres: d,
                    })
                    .collect();

                // The nearest end of another line, and the nearest other line.
                let mut best_end: Option<(f64, usize)> = None;
                for j in ends.candidates(at, r) {
                    let Some(l) = line(j).filter(|_| j != i) else { continue };
                    let d = at.distance(l[0]).min(at.distance(l[l.len() - 1]));
                    if d <= r && best_end.is_none_or(|(bd, bj)| nearer((d, &e[j].id), (bd, &e[bj].id))) {
                        best_end = Some((d, j));
                    }
                }
                let mut best_line: Option<(f64, usize)> = None;
                for s in segments.candidates(at, r) {
                    let (j, k) = segment[s];
                    let Some(l) = line(j).filter(|_| j != i) else { continue };
                    let d = to_segment(at, l[k], l[k + 1]);
                    if d <= r && best_line.is_none_or(|(bd, bj)| nearer((d, &e[j].id), (bd, &e[bj].id))) {
                        best_line = Some((d, j));
                    }
                }
                for (near, best) in [(Near::LineEnd, best_end), (Near::Line, best_line)] {
                    if let Some((d, j)) = best {
                        nearest.push(Nearest {
                            id: e[j].id.clone(),
                            kind: e[j].kind.clone(),
                            near,
                            metres: d,
                        });
                    }
                }
                nearest.sort_by(|a, b| {
                    a.metres
                        .total_cmp(&b.metres)
                        .then_with(|| a.kind.cmp(&b.kind))
                        .then_with(|| a.id.cmp(&b.id))
                        .then_with(|| a.near.cmp(&b.near))
                });
                out.push(EndSurvey { line: e[i].id.clone(), end, at, nearest });
            }
        }
        out
    }
}

impl LineEnd {
    /// Stable spelling used in question ids and on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
        }
    }
}
