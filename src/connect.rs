//! Finding the connections that only the drawing shows.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::check::{Question, QuestionKind};
use crate::geom::{Grid, to_line, to_segment};
use crate::{Coord, Link, Network, Role, Shape};

/// How close two ends must be to touch: one millimetre, the precision of a drawing.
pub const TOUCH: f64 = 0.001;

/// The most candidates a question lists, nearest first. A line end touching more than this many other line ends, or
/// points at a site, is a question too: no joint is built with ten cables meeting and no device drawn.
pub const CANDIDATES: usize = 8;

/// No reach is longer than the coordinate range's diagonal; larger values are taken as this.
const MAX_REACH: f64 = 3e8;

/// How a connection is known.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Basis {
    /// The source data or an answer state it, set with [`link`](Network::link) or [`link_by`](Network::link_by).
    Recorded {
        /// Who or what recorded it, as the caller named it in [`link_by`](Network::link_by): `export`,
        /// `answer:ana`.
        by: Option<String>,
    },
    /// Inferred from the drawing.
    Inferred(Evidence),
}

impl Basis {
    /// Recorded, then touch, on the line, near an object, near a line; within one kind the shorter distance.
    fn rank(&self) -> (u8, f64) {
        match self {
            Basis::Recorded { .. } => (0, 0.0),
            Basis::Inferred(Evidence::Touch) => (1, 0.0),
            Basis::Inferred(Evidence::OnLine) => (2, 0.0),
            Basis::Inferred(Evidence::NearObject { metres }) => (3, *metres),
            Basis::Inferred(Evidence::NearLine { metres }) => (4, *metres),
        }
    }

    fn stronger_than(&self, other: &Basis) -> bool {
        let (a, b) = (self.rank(), other.rank());
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)) == Ordering::Less
    }
}

/// The evidence for an inferred connection, strongest first.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Evidence {
    /// The end of a line lies within [`TOUCH`] of exactly one point, of every point at a [site](Reach::sites), or of
    /// other lines' ends.
    Touch,
    /// A point of a kind lines [pass through](Reach::through) lies within [`TOUCH`] of the line, away from its ends.
    OnLine,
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

/// How the network infers connections from the drawing: set it with [`Network::set_reach`].
///
/// There is no default distance and no single tolerance: a cable stops at the wall of a station, not at its point,
/// and the distance differs by kind and by source. A kind without a reach is joined by touch only. Everything beyond
/// touch is off until set.
///
/// The larger the reach, the more candidates each line end has to measure: a reach of metres is what drawings need.
///
/// ```
/// use utilnet::Reach;
///
/// let reach = Reach::new()
///     .object("station", 2.0) // a cable stops at the station's wall
///     .through("joint")       // cables are drawn through joints
///     .sites();               // PoP and OLT drawn at one place
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(default))]
pub struct Reach {
    objects: BTreeMap<String, f64>,
    lines: Option<f64>,
    sites: bool,
    through: BTreeSet<String>,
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

    /// Several points drawn at one place are one site: a line end touching them joins each, up to [`CANDIDATES`].
    ///
    /// For exports that draw each piece of equipment at a site as its own point (PoP and OLT, transformer and
    /// switchgear). Which of them the cable enters stays open; tracing says what holds for all of them. Off unless
    /// set, so that points stacked by mistake stay a question.
    pub fn sites(mut self) -> Reach {
        self.sites = true;
        self
    }

    /// Lines are drawn through points of this kind instead of ending there: such a point lying on a line, away from
    /// its ends, joins the line ([`Evidence::OnLine`]).
    ///
    /// For joints and cabinets a cable passes. The line stays one element; a line drawn through an open switch is
    /// therefore not cut by it, so draw such lines ending at the switch.
    pub fn through(mut self, kind: impl Into<String>) -> Reach {
        self.through.insert(kind.into());
        self
    }

    fn of(&self, kind: &str) -> Option<f64> {
        self.objects.get(kind).copied()
    }

    fn max(&self) -> f64 {
        self.objects.values().copied().chain(self.lines).fold(TOUCH, f64::max)
    }
}

/// What inference found for one state of the network: worked out on first use, dropped by every change that can
/// alter it.
#[derive(Clone, Debug)]
pub(crate) struct Inference {
    /// Each element's position when sorted by id.
    pub(crate) rank: Vec<u32>,
    /// Inferred connections; never a recorded pair.
    pub(crate) links: Vec<Link>,
    /// The line ends that could not be settled.
    pub(crate) questions: Vec<Question>,
}

/// Each element's position when sorted by id.
fn ranks(net: &Network) -> Vec<u32> {
    let mut order: Vec<usize> = (0..net.elements.len()).collect();
    order.sort_unstable_by(|&a, &b| net.elements[a].id.cmp(&net.elements[b].id));
    let mut rank = vec![0u32; order.len()];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r as u32;
    }
    rank
}

/// The connections at the ends of lines and at points lines pass through, from the drawing.
///
/// Each end of each line is joined by the strongest evidence, in this order:
///
/// 1. Recorded: a recorded partner at this end; the end is left alone.
/// 2. Touch: exactly one point within [`TOUCH`] (every one at a site, up to [`CANDIDATES`]); if there is none, every
///    end of another line within it (up to [`CANDIDATES`]).
/// 3. Near an object: exactly one object of a kind with a reach within that reach.
/// 4. Near another line: exactly one other line within `Reach::lines`, if set.
/// 5. Otherwise a question: several candidates, or none.
///
/// Then every point of a kind lines pass through joins each line it lies on. Separated and recorded pairs are no
/// candidates. The work grows with the points, segments and cells, not with the length of one line.
pub(crate) fn infer(net: &Network) -> Inference {
    let reach = &net.reach;
    let rank = ranks(net);
    let mut recorded_partners: Vec<Vec<usize>> = vec![Vec::new(); net.elements.len()];
    for l in &net.links {
        recorded_partners[l.a].push(l.b);
        recorded_partners[l.b].push(l.a);
    }

    // Cells grow with the total length of the lines, so that filing them stays within a constant times the number of
    // points, ends and segments, however long one of them is.
    let (mut count, mut length) = (0usize, 0.0f64);
    for e in &net.elements {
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
    // Segments are filed by number; `segment[k]` is the line and the position of its first point.
    let mut segments = Grid::new(cell);
    let mut segment: Vec<(usize, usize)> = Vec::new();
    for (i, e) in net.elements.iter().enumerate() {
        match (&e.shape, e.role) {
            (Shape::Point(c), _) => points.insert_point(*c, i),
            (Shape::Line(line), Role::Line) => {
                ends.insert_point(line[0], i);
                ends.insert_point(line[line.len() - 1], i);
                for (k, w) in line.windows(2).enumerate() {
                    segments.insert_segment(w[0], w[1], segment.len());
                    segment.push((i, k));
                }
            }
            _ => {}
        }
    }
    let point = |i: usize| match &net.elements[i].shape {
        Shape::Point(c) => *c,
        Shape::Line(line) => line[0],
    };
    // The lines within `r` of `at`, each with the distance to its nearest segment, measured only where filed.
    let lines_near = |at: Coord, r: f64| -> Vec<(usize, f64)> {
        let mut out: Vec<(usize, f64)> = Vec::new();
        // Segment numbers come sorted, and a line's segments are numbered one after another.
        for s in segments.candidates(at, r) {
            let (j, k) = segment[s];
            let Shape::Line(line) = &net.elements[j].shape else { continue };
            let d = to_segment(at, line[k], line[k + 1]);
            match out.last_mut() {
                Some(last) if last.0 == j => last.1 = last.1.min(d),
                _ => out.push((j, d)),
            }
        }
        out.retain(|&(_, d)| d <= r);
        out
    };

    let by_distance = |v: &mut Vec<(usize, f64)>| {
        v.sort_by(|a, b| a.1.total_cmp(&b.1).then(rank[a.0].cmp(&rank[b.0])));
    };
    let key = |i: usize, j: usize| (i.min(j), i.max(j));
    let mut found: Vec<(usize, usize, Evidence)> = Vec::new();
    let mut questions = Vec::new();
    for (i, e) in net.elements.iter().enumerate() {
        let Some([start, end]) = e.ends().filter(|_| e.role == Role::Line) else { continue };
        let recorded = net.recorded_ends(i, &recorded_partners[i]);
        for (which, at, covered) in [("start", start, recorded[0]), ("end", end, recorded[1])] {
            if covered {
                continue;
            }
            // An end on a point joins that point only, so that two cables at an open switch stay apart.
            let mut touching: Vec<(usize, f64)> = points
                .candidates(at, TOUCH)
                .into_iter()
                .filter(|&j| !net.apart.contains(&key(i, j)))
                .map(|j| (j, point(j).distance(at)))
                .filter(|&(_, d)| d <= TOUCH)
                .collect();
            by_distance(&mut touching);
            match touching.len() {
                0 => {}
                1 => {
                    found.push((i, touching[0].0, Evidence::Touch));
                    continue;
                }
                n if reach.sites && n <= CANDIDATES => {
                    found.extend(touching.into_iter().map(|(j, _)| (i, j, Evidence::Touch)));
                    continue;
                }
                _ => {
                    questions.push(question(net, i, which, at, &touching));
                    continue;
                }
            }
            let mut touching: Vec<(usize, f64)> = ends
                .candidates(at, TOUCH)
                .into_iter()
                .filter(|&j| j != i && !net.apart.contains(&key(i, j)))
                .filter_map(|j| {
                    let [s, t] = net.elements[j].ends()?;
                    let d = s.distance(at).min(t.distance(at));
                    (d <= TOUCH).then_some((j, d))
                })
                .collect();
            if touching.len() > CANDIDATES {
                by_distance(&mut touching);
                questions.push(question(net, i, which, at, &touching));
                continue;
            }
            if !touching.is_empty() {
                found.extend(touching.into_iter().map(|(j, _)| (i, j, Evidence::Touch)));
                continue;
            }
            let mut near: Vec<(usize, f64)> = points
                .candidates(at, reach.max())
                .into_iter()
                .filter(|&j| !net.apart.contains(&key(i, j)))
                .filter_map(|j| {
                    let r = reach.of(&net.elements[j].kind)?;
                    let d = point(j).distance(at);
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
                    questions.push(question(net, i, which, at, &near));
                    continue;
                }
            }
            if let Some(r) = reach.lines {
                let mut near = lines_near(at, r);
                near.retain(|&(j, _)| j != i && !net.apart.contains(&key(i, j)));
                match near.len() {
                    0 => {}
                    1 => {
                        found.push((i, near[0].0, Evidence::NearLine { metres: near[0].1 }));
                        continue;
                    }
                    _ => {
                        by_distance(&mut near);
                        questions.push(question(net, i, which, at, &near));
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

    // Points lines pass through, away from the lines' ends (those are settled above).
    if !reach.through.is_empty() {
        for (i, e) in net.elements.iter().enumerate() {
            let Shape::Point(at) = e.shape else { continue };
            if !reach.through.contains(&e.kind) {
                continue;
            }
            for (j, _) in lines_near(at, TOUCH) {
                let away = net.elements[j]
                    .ends()
                    .is_some_and(|[s, t]| s.distance(at) > TOUCH && t.distance(at) > TOUCH);
                if away && !net.apart.contains(&key(i, j)) {
                    found.push((i, j, Evidence::OnLine));
                }
            }
        }
    }

    // A pair keeps its strongest evidence; a recorded pair is never listed again as inferred.
    let mut links: Vec<Link> = Vec::new();
    let mut at: HashMap<(usize, usize), usize> = HashMap::new();
    for (a, b, evidence) in found {
        if net.pairs.contains_key(&key(a, b)) {
            continue;
        }
        let basis = Basis::Inferred(evidence);
        match at.get(&key(a, b)) {
            Some(&k) => {
                if basis.stronger_than(&links[k].basis) {
                    links[k].basis = basis;
                }
            }
            None => {
                at.insert(key(a, b), links.len());
                links.push(Link { a, b, basis });
            }
        }
    }
    Inference { rank, links, questions }
}

/// A question about a line end with several candidates, already sorted nearest first.
fn question(net: &Network, i: usize, which: &str, at: Coord, sorted: &[(usize, f64)]) -> Question {
    let id = &net.elements[i].id;
    let mut elements = vec![id.clone()];
    elements.extend(sorted.iter().take(CANDIDATES).map(|(j, _)| net.elements[*j].id.clone()));
    Question {
        id: format!("several-candidates:{id}:{which}"),
        kind: QuestionKind::SeveralCandidates,
        elements,
        at: Some(at),
        consumers: 0,
    }
}

impl Network {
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
}
