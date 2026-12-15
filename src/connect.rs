//! Finding connections from named references and the drawing.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::check::{Question, QuestionKind};
use crate::geom::{Grid, along_segment, to_line, to_segment};
use crate::index::{NONE, find};
use crate::{Ambiguity, Coord, Error, LineEnd, Link, Near, Nearest, Network, Role, Shape};

/// How close two ends must be to touch: one millimetre, the precision of a drawing.
pub const TOUCH: f64 = 0.001;

/// The most candidates a question lists, nearest first. A line end touching more than this many other line ends is a
/// question too, and so is a site of more points: no joint is built with ten cables meeting and no device drawn.
pub const CANDIDATES: usize = 8;

/// No reach is longer than the coordinate range's diagonal; larger values are taken as this.
const MAX_REACH: f64 = 3e8;

/// How a connection is known.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
#[cfg_attr(feature = "serde", serde(tag = "basis", rename_all = "kebab-case", deny_unknown_fields))]
pub enum Basis {
    /// The source data or an answer state it, set with [`link`](Network::link) or [`link_by`](Network::link_by).
    Recorded {
        /// Who or what recorded it, as the caller named it in [`link_by`](Network::link_by): `export`,
        /// `answer:ana`. Serialized only when present.
        #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
        by: Option<String>,
    },
    /// Inferred from a reference or the drawing.
    Inferred(Evidence),
}

impl Basis {
    /// Recorded, named, then geometry. Within one geometric kind prefer the shorter distance.
    fn rank(&self) -> (u8, f64) {
        match self {
            Basis::Recorded { .. } => (0, 0.0),
            Basis::Inferred(Evidence::Named { .. }) => (1, 0.0),
            Basis::Inferred(Evidence::Touch) => (2, 0.0),
            Basis::Inferred(Evidence::OnLine) => (3, 0.0),
            Basis::Inferred(Evidence::NearObject { metres }) => (4, *metres),
            Basis::Inferred(Evidence::NearLine { metres }) => (5, *metres),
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
#[cfg_attr(feature = "serde", serde(tag = "evidence", rename_all = "kebab-case", deny_unknown_fields))]
pub enum Evidence {
    /// A unique target identified by [`Network::name_end`], independent of drawing distance.
    Named {
        /// The nonblank source field used to resolve the target.
        #[cfg_attr(feature = "serde", serde(with = "name_field"))]
        field: String,
    },
    /// The end of a line lies within [`TOUCH`] of exactly one point, of a point of a [site](Reach::sites), or of
    /// other lines' ends.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "no_evidence_fields"))]
    Touch,
    /// A point of a kind lines [pass through](Reach::through) lies within [`TOUCH`] of the line, away from its ends.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "no_evidence_fields"))]
    OnLine,
    /// The end of a line stops within reach of exactly one object, or of a [site](Reach::sites): then each of its
    /// points beyond [`TOUCH`] carries its own distance.
    NearObject {
        /// How far away, in metres.
        #[cfg_attr(feature = "serde", serde(with = "distance"))]
        metres: f64,
    },
    /// The end of a line stops within reach of exactly one other line.
    NearLine {
        /// How far away, in metres.
        #[cfg_attr(feature = "serde", serde(with = "distance"))]
        metres: f64,
    },
}

#[cfg(feature = "serde")]
mod name_field {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    fn checked(field: &str) -> Result<(), &'static str> {
        if field.trim().is_empty() { Err("name field must not be blank") } else { Ok(()) }
    }

    pub(super) fn serialize<S: Serializer>(field: &str, s: S) -> Result<S::Ok, S::Error> {
        checked(field).map_err(serde::ser::Error::custom)?;
        s.serialize_str(field)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
        let field = String::deserialize(d)?;
        checked(&field).map_err(D::Error::custom)?;
        Ok(field)
    }
}

#[cfg(feature = "serde")]
mod distance {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use std::collections::BTreeMap;

    fn checked(m: f64) -> Result<f64, &'static str> {
        (0.0..=super::MAX_REACH)
            .contains(&m)
            .then_some(m)
            .ok_or("distance must be finite and between 0 and 300000000 metres")
    }

    pub(super) fn serialize<S: Serializer>(m: &f64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(checked(*m).map_err(serde::ser::Error::custom)?)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        checked(f64::deserialize(d)?).map_err(D::Error::custom)
    }

    pub(super) fn optional<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        Option::<f64>::deserialize(d)?.map(checked).transpose().map_err(D::Error::custom)
    }

    pub(super) fn sites<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        Ok(optional(d)?.map(|m| m.max(super::TOUCH)))
    }

    pub(super) fn objects<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, f64>, D::Error> {
        let objects = BTreeMap::deserialize(d)?;
        for &m in objects.values() {
            checked(m).map_err(D::Error::custom)?;
        }
        Ok(objects)
    }
}

// Internally tagged unit variants otherwise discard extra fields, even with
// deny_unknown_fields. In particular, inferred evidence must never accept `by`.
#[cfg(feature = "serde")]
fn no_evidence_fields<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(d).map(|_| ())
}

/// How the network infers connections from the drawing: set it with [`Network::set_reach`].
///
/// There is no default distance and no single tolerance: a cable stops at the wall of a station, not at its point,
/// and the distance differs by kind and by source. A kind without a reach is joined by touch only. Everything beyond
/// touch is off until set.
///
/// With `serde`, an empty object means touch only. Settings omit inactive rules.
/// Decoding rejects unknown keys and distances outside 0 to 300,000,000 metres.
///
/// Larger distances can increase the number of candidates at each line end.
///
/// ```
/// use utilnet::Reach;
///
/// let reach = Reach::new()
///     .object("station", 2.0) // a cable stops at the station's wall
///     .through("joint")       // cables are drawn through joints
///     .sites(0.01);           // PoP and OLT drawn within a centimetre
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(default, deny_unknown_fields))]
pub struct Reach {
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "distance::objects")
    )]
    objects: BTreeMap<String, f64>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", deserialize_with = "distance::optional")
    )]
    lines: Option<f64>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", deserialize_with = "distance::sites")
    )]
    sites: Option<f64>,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "BTreeSet::is_empty"))]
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

    /// Points within `metres` of each other, one after another, are one site: a line end that reaches one of them,
    /// by touch or within reach, joins each, up to [`CANDIDATES`]. At least [`TOUCH`].
    ///
    /// For exports that draw each piece of equipment at a site as its own point (PoP and OLT, transformer and
    /// switchgear); a centimetre is typical. Which of them the cable enters stays open; tracing says what holds for
    /// all of them. The sources of one site are one feed: they raise no several-sources question, and what hangs on
    /// the site hangs on each of them. A line end reaching two sites, or a site and another object, is a question,
    /// and so is a site of more than [`CANDIDATES`] points. [`Network::sites`] lists the sites. Off unless set, so
    /// that points stacked by mistake stay a question.
    pub fn sites(mut self, metres: f64) -> Reach {
        self.sites = Some(self::metres(metres).max(TOUCH));
        self
    }

    /// Lines are drawn through points of this kind instead of ending there: such a point lying on a line, away from
    /// its ends, joins the line ([`Evidence::OnLine`]).
    ///
    /// For joints and cabinets a cable passes. The line stays one element with its id; tracing reads it as its pieces
    /// between the closed points on it, so a path names the joints it passes and a joint carries what lies behind
    /// it. An open point on a line does not cut it: draw such lines ending at the switch.
    pub fn through(mut self, kind: impl Into<String>) -> Reach {
        self.through.insert(kind.into());
        self
    }

    /// Whether lines pass through no kind.
    pub(crate) fn through_nothing(&self) -> bool {
        self.through.is_empty()
    }

    /// Whether lines pass through points of this kind.
    pub(crate) fn passes(&self, kind: &str) -> bool {
        self.through.contains(kind)
    }

    fn of(&self, kind: &str) -> Option<f64> {
        self.objects.get(kind).copied()
    }
}

/// What inference found for one state of the network: worked out on first use, dropped by every change that can
/// alter it.
#[derive(Clone, Debug)]
pub(crate) struct Inference {
    /// Offsets into recorded followed by inferred links, ordered by endpoint ids.
    pub(crate) connection_order: std::sync::OnceLock<Vec<usize>>,
    pub(crate) adjacency: std::sync::OnceLock<Vec<Vec<usize>>>,
    /// Each element's position when sorted by id.
    pub(crate) rank: Vec<u32>,
    /// Inferred connections; never a recorded pair.
    pub(crate) links: Vec<Link>,
    pub(crate) pairs: HashMap<(usize, usize), usize>,
    /// Inferred line-to-line contacts, in element rank order. Opposite observations
    /// of the same joint coalesce before projecting to one public pair.
    contacts: HashMap<(usize, usize), u8>,
    /// The line ends that could not be settled.
    pub(crate) questions: Vec<Question>,
    /// The sites: two to `CANDIDATES` points each, by id, ordered by their first member.
    pub(crate) sites: Vec<Vec<usize>>,
    /// The site of each element, its position in `sites`; `NONE` at no site.
    pub(crate) site: Vec<usize>,
    /// Where an inferred partner meets a line, in metres from the line's start, keyed (line, partner); only when
    /// kinds are passed through.
    pub(crate) along: HashMap<(usize, usize), f64>,
}

/// At most two independent contacts between the ends of two lines.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Contacts {
    pub(crate) first: (bool, bool),
    pub(crate) both: bool,
}

impl Contacts {
    pub(crate) fn ends(self) -> Vec<(LineEnd, LineEnd)> {
        let end = |last| if last { LineEnd::End } else { LineEnd::Start };
        let mut result: Vec<_> = self.sides().map(|(x, y)| (end(x), end(y))).collect();
        result.sort_unstable();
        result
    }

    pub(crate) fn sides(self) -> impl Iterator<Item = (bool, bool)> {
        let (a, b) = self.first;
        std::iter::once((a, b)).chain(self.both.then_some((!a, !b)))
    }
}

pub(crate) fn valid_ends(ends: &[(LineEnd, LineEnd)]) -> bool {
    match ends {
        [_] => true,
        [(x, y), (u, v)] => x != u && y != v,
        _ => false,
    }
}

fn contact_bit(left: bool, right: bool) -> u8 {
    1 << (2 * u8::from(left) + u8::from(right))
}

impl Contacts {
    fn decode(mask: u8, flip: bool) -> Self {
        // Bits in start/start, start/end, end/start, end/end order.
        // Overlapping tolerances cannot establish two independent joints.
        let bit = mask.trailing_zeros();
        let (left, right) = (bit >= 2, bit % 2 == 1);
        Self {
            first: if flip { (right, left) } else { (left, right) },
            both: matches!(mask, 0b1001 | 0b0110),
        }
    }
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

/// The connections at the ends of lines and at points lines pass through.
///
/// Each end of each line is joined by the strongest evidence, in this order:
///
/// 1. Recorded: a recorded partner at this end; the end is left alone.
/// 2. Named: a single unseparated target, or a question for conflicting targets.
/// 3. Touch: exactly one point within [`TOUCH`], or points of one site (then every member of it); if there is none,
///    every end of another line within it (up to [`CANDIDATES`]).
/// 4. Near an object: exactly one object of a kind with a reach within that reach, or objects of one site (then every
///    member of it).
/// 5. Near another line: exactly one other line within `Reach::lines`, if set.
/// 6. Otherwise a question: several candidates, or none.
///
/// Then every point of a kind lines pass through joins each line it lies on. Separated and recorded pairs are no
/// candidates. The work grows with the points, segments and cells, not with the length of one line.
///
/// Sites are points within the site distance of each other, one after another, filed on a grid of half that distance
/// so that points sharing a cell are always neighbours. A point whose group already holds more than [`CANDIDATES`]
/// measures nothing more, which keeps stacked points linear; a group of at most [`CANDIDATES`] is exact, because each
/// of its members measured all its neighbours.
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
    // Only kinds present in the drawing can widen the point search.
    let mut object_radius = TOUCH;
    let drawn =
        net.elements.iter().enumerate().filter(|(_, e)| !e.recorded_only && e.role != Role::Container);
    for (_, e) in drawn.clone() {
        match (&e.shape, e.role) {
            (Shape::Point(_), _) => {
                count += 1;
                if let Some(r) = reach.of(&e.kind) {
                    object_radius = object_radius.max(r);
                }
            }
            (Shape::Line(line), Role::Line) => {
                count += 2 + line.len() - 1;
                length += line.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
            }
            _ => {}
        }
    }
    let radius = object_radius.max(reach.lines.unwrap_or(0.0));
    let cell = (radius * 2.0).max(25.0).max(length / (4.0 * count.max(1) as f64));
    let mut points = Grid::new(cell);
    let mut ends = Grid::new(cell);
    // Segments are filed by number; `segment[k]` is the line and the position of its first point.
    let mut segments = Grid::new(cell);
    let mut segment: Vec<(usize, usize)> = Vec::new();
    for (i, e) in drawn.clone() {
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
    // The lines within `r` of `at`, each with the distance to its nearest segment and that segment, measured only
    // where filed.
    let lines_near = |at: Coord, r: f64| -> Vec<(usize, f64, usize)> {
        let mut out: Vec<(usize, f64, usize)> = Vec::new();
        // Segment numbers come sorted, and a line's segments are numbered one after another.
        for s in segments.candidates(at, r) {
            let (j, k) = segment[s];
            let Shape::Line(line) = &net.elements[j].shape else { continue };
            let d = to_segment(at, line[k], line[k + 1]);
            match out.last_mut() {
                Some(last) if last.0 == j => {
                    if d < last.1 {
                        (last.1, last.2) = (d, k);
                    }
                }
                _ => out.push((j, d, k)),
            }
        }
        out.retain(|&(_, d, _)| d <= r);
        out
    };

    // Sites: a site number per point at a site, and which points are in a crowd.
    let n = net.elements.len();
    let (mut site, mut crowd) = (vec![NONE; n], vec![false; n]);
    let mut sites: Vec<Vec<usize>> = Vec::new();
    if let Some(d) = reach.sites {
        let mut grid = Grid::new(d / 2.0);
        let mut points: Vec<usize> = Vec::new();
        for (i, e) in drawn.clone() {
            if let Shape::Point(c) = e.shape {
                grid.insert_point(c, i);
                points.push(i);
            }
        }
        let (mut root, mut size): (Vec<usize>, Vec<usize>) = ((0..n).collect(), vec![1; n]);
        for &i in &points {
            if size[find(&mut root, i)] > CANDIDATES {
                continue;
            }
            let at = point(i);
            for j in grid.candidates(at, d) {
                if j != i && point(j).distance(at) <= d {
                    let (a, b) = (find(&mut root, i), find(&mut root, j));
                    if a != b {
                        root[a.max(b)] = a.min(b);
                        size[a.min(b)] += size[a.max(b)];
                    }
                }
            }
        }
        let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
        for &i in &points {
            let r = find(&mut root, i);
            match size[r] {
                1 => {}
                s if s > CANDIDATES => crowd[i] = true,
                _ => groups.entry(r).or_default().push(i),
            }
        }
        sites = groups.into_values().collect();
        for members in &mut sites {
            members.sort_unstable_by_key(|&m| rank[m]);
        }
        sites.sort_unstable_by_key(|members| rank[members[0]]);
        for (k, members) in sites.iter().enumerate() {
            for &m in members {
                site[m] = k;
            }
        }
    }
    // With sites: the points to join when a line end reaches these, all of one site or one lone point; `None` asks.
    let gather = |hits: &[(usize, f64)]| -> Option<Vec<usize>> {
        let mut one = None;
        for &(j, _) in hits {
            let this = if crowd[j] {
                return None;
            } else if site[j] == NONE {
                (false, j)
            } else {
                (true, site[j])
            };
            if one.is_some_and(|o| o != this) {
                return None;
            }
            one = Some(this);
        }
        match one? {
            (true, k) => Some(sites[k].clone()),
            (false, j) => Some(vec![j]),
        }
    };

    // Where partners meet lines, for tracing through points on lines: metres from each line's start.
    let track = !reach.through.is_empty();
    let walked: Vec<Vec<f64>> = net
        .elements
        .iter()
        .map(|e| match (&e.shape, track && e.role == Role::Line && !e.recorded_only) {
            (Shape::Line(line), true) => std::iter::once(0.0)
                .chain(line.windows(2).scan(0.0, |sum, w| {
                    *sum += w[0].distance(w[1]);
                    Some(*sum)
                }))
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let on_segment = |j: usize, k: usize, at: Coord| match (&net.elements[j].shape, walked[j].get(k)) {
        (Shape::Line(line), Some(&before)) => before + along_segment(at, line[k], line[k + 1]),
        _ => 0.0,
    };
    let at_end = |j: usize, last: bool| if last { walked[j].last().copied().unwrap_or(0.0) } else { 0.0 };
    let mut along: HashMap<(usize, usize), f64> = HashMap::new();
    let mut note = |line: usize, other: usize, metres: f64| {
        if track {
            along.entry((line, other)).and_modify(|m: &mut f64| *m = m.min(metres)).or_insert(metres);
        }
    };

    let by_distance = |v: &mut Vec<(usize, f64)>| {
        v.sort_by(|a, b| a.1.total_cmp(&b.1).then(rank[a.0].cmp(&rank[b.0])));
    };
    let key = |i: usize, j: usize| (i.min(j), i.max(j));
    let mut contacts = HashMap::new();
    let mut found: Vec<(usize, usize, Evidence)> = Vec::new();
    let mut questions = Vec::new();
    for (i, e) in drawn.clone() {
        let Some([start, finish]) = e.ends().filter(|_| e.role == Role::Line) else { continue };
        let recorded = net.recorded_ends(i, &recorded_partners[i]);
        for (end, at, covered) in [(LineEnd::Start, start, recorded[0]), (LineEnd::End, finish, recorded[1])]
        {
            let which = end.as_str();
            let here = at_end(i, end == LineEnd::End);
            let names = net.names.get(&(i, end));
            if covered {
                if let Some(targets) = names.filter(|_| track) {
                    for &j in targets.keys().filter(|&&j| net.pairs.contains_key(&key(i, j))) {
                        note(i, j, here);
                    }
                }
                continue;
            }
            let question = |hits: &[(usize, f64)], near: Near, reason: Ambiguity| {
                let candidates: Vec<_> = hits
                    .iter()
                    .take(CANDIDATES)
                    .map(|&(j, metres)| {
                        let target = &net.elements[j];
                        Nearest { id: target.id.clone(), kind: target.kind.clone(), near, metres }
                    })
                    .collect();
                let elements = std::iter::once(e.id.clone())
                    .chain(candidates.iter().map(|hit| hit.id.clone()))
                    .collect();
                Question {
                    id: format!("several-candidates:{}:{which}", e.id),
                    kind: QuestionKind::SeveralCandidates { end, reason, total: hits.len(), candidates },
                    elements,
                    at: Some(at),
                    consumers: 0,
                }
            };
            if let Some(targets) = names {
                let mut eligible =
                    targets.iter().filter(|&(&j, _)| !net.apart.contains(&key(i, j))).peekable();
                if let Some((&j, field)) = eligible.next() {
                    if eligible.peek().is_some() {
                        let mut hits: Vec<_> = std::iter::once(j)
                            .chain(eligible.map(|(&j, _)| j))
                            .map(|j| (j, point(j).distance(at)))
                            .collect();
                        by_distance(&mut hits);
                        questions.push(question(&hits, Near::Point, Ambiguity::ConflictingNames));
                    } else {
                        note(i, j, here);
                        found.push((i, j, Evidence::Named { field: field.clone() }));
                    }
                    continue;
                }
            }
            let point_question = |hits: &[(usize, f64)]| {
                let reason = if hits.iter().any(|&(j, _)| crowd[j]) {
                    Ambiguity::CrowdedSite
                } else {
                    Ambiguity::MultipleTargets
                };
                question(hits, Near::Point, reason)
            };
            // A named pair belongs to its stated end, even if drawn nearer the other one.
            let other_end = if end == LineEnd::Start { LineEnd::End } else { LineEnd::Start };
            let other_names = net.names.get(&(i, other_end));
            let eligible_point = |&j: &usize| {
                !net.apart.contains(&key(i, j))
                    && !other_names.is_some_and(|targets| targets.contains_key(&j))
            };
            // Every member of a site, each with its own distance.
            let mut join = |found: &mut Vec<(usize, usize, Evidence)>, members: Vec<usize>| {
                for m in members.into_iter().filter(eligible_point) {
                    let d = point(m).distance(at);
                    let evidence =
                        if d <= TOUCH { Evidence::Touch } else { Evidence::NearObject { metres: d } };
                    note(i, m, here);
                    found.push((i, m, evidence));
                }
            };
            // An end on a point joins that point only, so that two cables at an open switch stay apart.
            let point_candidates = points.candidates(at, object_radius);
            let mut touching: Vec<(usize, f64)> = point_candidates
                .iter()
                .copied()
                .filter(eligible_point)
                .map(|j| (j, point(j).distance(at)))
                .filter(|&(_, d)| d <= TOUCH)
                .collect();
            by_distance(&mut touching);
            if !touching.is_empty() {
                match (touching.len(), reach.sites) {
                    (1, None) => join(&mut found, vec![touching[0].0]),
                    (_, None) => questions.push(point_question(&touching)),
                    _ => match gather(&touching) {
                        Some(members) => join(&mut found, members),
                        None => questions.push(point_question(&touching)),
                    },
                }
                continue;
            }
            // An explicit mapping describes the entire pair, including which ends are free.
            let eligible_line = |j| {
                j != i
                    && !net.apart.contains(&key(i, j))
                    && (net.recorded_contacts.is_empty()
                        || !net.recorded_contacts.contains_key(&net.contact_key(i, j)))
            };
            let mut touching: Vec<(usize, f64)> = ends
                .candidates(at, TOUCH)
                .into_iter()
                .filter(|&j| eligible_line(j))
                .filter_map(|j| {
                    let [s, t] = net.elements[j].ends()?;
                    let d = s.distance(at).min(t.distance(at));
                    (d <= TOUCH).then_some((j, d))
                })
                .collect();
            if touching.len() > CANDIDATES {
                by_distance(&mut touching);
                questions.push(question(&touching, Near::LineEnd, Ambiguity::TooManyEnds));
                continue;
            }
            if !touching.is_empty() {
                for (j, _) in touching {
                    let [s, t] = net.elements[j].ends().unwrap_or([at, at]);
                    if !net.pairs.contains_key(&key(i, j)) {
                        // Remember the actual sides before deduplication. Recomputing a
                        // nearest pair later can choose a joint rejected by a point.
                        let a = end == LineEnd::End && start.distance(finish) > TOUCH;
                        let b = t.distance(at) < s.distance(at) && s.distance(t) > TOUCH;
                        let (pair, (left, right)) =
                            if rank[i] < rank[j] { ((i, j), (a, b)) } else { ((j, i), (b, a)) };
                        *contacts.entry(pair).or_insert(0u8) |= contact_bit(left, right);
                    }
                    found.push((i, j, Evidence::Touch));
                }
                continue;
            }
            if object_radius > TOUCH {
                let mut near: Vec<(usize, f64)> = point_candidates
                    .into_iter()
                    .filter(eligible_point)
                    .filter_map(|j| {
                        let r = reach.of(&net.elements[j].kind)?;
                        let d = point(j).distance(at);
                        (d <= r).then_some((j, d))
                    })
                    .collect();
                by_distance(&mut near);
                if !near.is_empty() {
                    match (near.len(), reach.sites) {
                        (1, None) => join(&mut found, vec![near[0].0]),
                        (_, None) => questions.push(point_question(&near)),
                        _ => match gather(&near) {
                            Some(members) => join(&mut found, members),
                            None => questions.push(point_question(&near)),
                        },
                    }
                    continue;
                }
            }
            if let Some(r) = reach.lines {
                let mut near = lines_near(at, r);
                near.retain(|&(j, _, _)| eligible_line(j));
                if let [(j, metres, k)] = near[..] {
                    note(i, j, here);
                    note(j, i, on_segment(j, k, at));
                    found.push((i, j, Evidence::NearLine { metres }));
                    continue;
                }
                if !near.is_empty() {
                    let mut near: Vec<(usize, f64)> = near.into_iter().map(|(j, d, _)| (j, d)).collect();
                    by_distance(&mut near);
                    questions.push(question(&near, Near::Line, Ambiguity::MultipleTargets));
                    continue;
                }
            }
            questions.push(Question {
                id: format!("loose-end:{}:{which}", e.id),
                kind: QuestionKind::LooseEnd { end },
                elements: vec![e.id.clone()],
                at: Some(at),
                consumers: 0,
            });
        }
    }

    // Points lines pass through, away from the lines' ends (those are settled above).
    if !reach.through.is_empty() {
        for (i, e) in drawn {
            let Shape::Point(at) = e.shape else { continue };
            if !reach.through.contains(&e.kind) {
                continue;
            }
            for (j, _, k) in lines_near(at, TOUCH) {
                let away = net.elements[j]
                    .ends()
                    .is_some_and(|[s, t]| s.distance(at) > TOUCH && t.distance(at) > TOUCH);
                if away && !net.apart.contains(&key(i, j)) && !net.names_pair(j, i) {
                    note(j, i, on_segment(j, k, at));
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
    Inference {
        connection_order: Default::default(),
        adjacency: Default::default(),
        rank,
        contacts,
        links,
        pairs: at,
        questions,
        sites,
        site,
        along,
    }
}

impl Network {
    pub(crate) fn contact_key(&self, i: usize, j: usize) -> (usize, usize) {
        if self.elements[i].id < self.elements[j].id { (i, j) } else { (j, i) }
    }

    // Both maps use the same id order. Tracing already has ranks, so skip
    // repeated string comparisons and keep only one copy of the record.
    pub(crate) fn contacts_at(&self, i: usize, j: usize) -> Option<Contacts> {
        let inferred = self.inference();
        let flip = inferred.rank[i] > inferred.rank[j];
        let key = if flip { (j, i) } else { (i, j) };
        let &mask = self.recorded_contacts.get(&key).or_else(|| inferred.contacts.get(&key))?;
        Some(Contacts::decode(mask, flip))
    }

    pub(crate) fn recorded_sides(&self, i: usize, j: usize) -> Option<Contacts> {
        if self.recorded_contacts.is_empty() {
            return None;
        }
        let key = self.contact_key(i, j);
        self.recorded_contacts.get(&key).map(|&mask| Contacts::decode(mask, key.0 != i))
    }

    /// Record the complete set of joints between two lines, even on an offset drawing.
    /// Each tuple names the end on `a` followed by the end on `b`. Supply one or two
    /// matches with no repeated side on either line. A new record replaces the entire pair.
    /// A plain [Self::link] drops this detail. [Self::separate] removes both joints.
    pub fn link_ends(&mut self, a: &str, b: &str, ends: &[(LineEnd, LineEnd)]) -> Result<(), Error> {
        self.record_ends(a, b, ends, None)
    }

    /// Like [Self::link_ends], with one recorder for the pair and its path hops.
    pub fn link_ends_by(
        &mut self,
        a: &str,
        b: &str,
        ends: &[(LineEnd, LineEnd)],
        by: impl Into<String>,
    ) -> Result<(), Error> {
        self.record_ends(a, b, ends, Some(by.into()))
    }

    fn record_ends(
        &mut self,
        a: &str,
        b: &str,
        ends: &[(LineEnd, LineEnd)],
        by: Option<String>,
    ) -> Result<(), Error> {
        let (i, j) = self.pair(a, b)?;
        if !valid_ends(ends) || self.elements[i].role != Role::Line || self.elements[j].role != Role::Line {
            return Err(Error::InvalidContacts(a.to_owned(), b.to_owned()));
        }
        let flip = self.contact_key(i, j).0 != i;
        let mut mask = 0;
        for &(x, y) in ends {
            let (left, right) = if flip { (y, x) } else { (x, y) };
            mask |= contact_bit(left == LineEnd::End, right == LineEnd::End);
        }
        self.record_pair(i, j, by, Some(mask));
        Ok(())
    }

    /// Recorded or inferred line-end matches in caller order, start before end on `a`.
    /// Empty for a plain recorded link or a pair with no known line-end contacts.
    /// Use [Self::basis] for the shared evidence.
    pub fn end_contacts(&self, a: &str, b: &str) -> Result<Vec<(LineEnd, LineEnd)>, Error> {
        let (i, j) = (self.index_of(a)?, self.index_of(b)?);
        let contacts = if self.pairs.contains_key(&(i.min(j), i.max(j))) {
            self.recorded_sides(i, j)
        } else {
            self.contacts_at(i, j)
        };
        Ok(contacts.map(Contacts::ends).unwrap_or_default())
    }

    /// Add one possible target of a line end from a name in a source field.
    ///
    /// Resolve the name outside the network and supply every matching point. One eligible point wins
    /// over geometry without expanding its site. Several ask a [`ConflictingNames`](Ambiguity::ConflictingNames)
    /// question. If all matches are [separated](Network::separate), geometry applies again.
    /// A [recorded link](Network::link) at the end always wins.
    ///
    /// Repeating a target is harmless. If several fields identify it, the first in lexical order
    /// supplies the evidence. Both elements must allow inference and the field must be nonblank.
    ///
    /// ```
    /// use utilnet::{Basis, Coord, Element, Evidence, LineEnd, Network, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::line("L", "cable", vec![Coord::new(0., 0.), Coord::new(5., 0.)]))?;
    /// net.add(Element::point("K", Role::Device, "cabinet", Coord::new(6., 0.)))?;
    /// net.name_end("L", LineEnd::End, "K", "to_cabinet")?;
    /// let evidence = Evidence::Named { field: "to_cabinet".into() };
    /// assert_eq!(net.basis("L", "K")?, Some(&Basis::Inferred(evidence)));
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn name_end(
        &mut self,
        line: &str,
        end: LineEnd,
        target: &str,
        field: impl Into<String>,
    ) -> Result<(), Error> {
        let (i, j) = self.pair(line, target)?;
        let field = field.into();
        if self.elements[i].role != Role::Line || self.elements[i].recorded_only || field.trim().is_empty() {
            return Err(Error::InvalidReference(line.to_owned()));
        }
        if !matches!(self.elements[j].shape, Shape::Point(_)) || self.elements[j].recorded_only {
            return Err(Error::InvalidReference(target.to_owned()));
        }
        let targets = self.names.entry((i, end)).or_default();
        if targets.get(&j).is_none_or(|prior| prior > &field) {
            targets.insert(j, field);
            self.changed();
        }
        Ok(())
    }

    /// All (target id, source field) pairs at one end, in target id order.
    /// Includes candidates hidden by a recorded link, separation or ambiguity.
    pub fn named_targets(&self, line: &str, end: LineEnd) -> Result<Vec<(&str, &str)>, Error> {
        let i = self.index_of(line)?;
        if self.elements[i].role != Role::Line {
            return Err(Error::InvalidReference(line.to_owned()));
        }
        let Some(names) = self.names.get(&(i, end)) else { return Ok(Vec::new()) };
        let mut pairs: Vec<_> =
            names.iter().map(|(&j, field)| (self.elements[j].id.as_str(), field.as_str())).collect();
        pairs.sort_unstable();
        Ok(pairs)
    }

    /// Withdraw every named candidate at this end and return the number of distinct targets removed.
    /// Recorded links and separations remain in effect. Supply replacements with [Self::name_end].
    pub fn clear_names(&mut self, line: &str, end: LineEnd) -> Result<usize, Error> {
        let i = self.index_of(line)?;
        if self.elements[i].role != Role::Line || self.elements[i].recorded_only {
            return Err(Error::InvalidReference(line.to_owned()));
        }
        let Some(old) = self.names.remove(&(i, end)) else { return Ok(0) };
        self.changed();
        Ok(old.len())
    }

    pub(crate) fn names_pair(&self, line: usize, target: usize) -> bool {
        !self.names.is_empty()
            && [LineEnd::Start, LineEnd::End]
                .into_iter()
                .any(|end| self.names.get(&(line, end)).is_some_and(|targets| targets.contains_key(&target)))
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
            if let Some(contacts) = self.recorded_sides(i, j) {
                for (last, _) in contacts.sides() {
                    covered[usize::from(last)] = true;
                }
                continue;
            }
            // Confirming a named match settles its stated end even on an offset drawing.
            if self.names_pair(i, j) {
                for (k, end) in [LineEnd::Start, LineEnd::End].into_iter().enumerate() {
                    covered[k] |= self.names.get(&(i, end)).is_some_and(|targets| targets.contains_key(&j));
                }
                continue;
            }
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
