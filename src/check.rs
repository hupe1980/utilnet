//! Questions: what the data leave open.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Coord, LineEnd, Nearest, Network, Role, Shape, Shown};

/// A recorded length may be this much shorter than the distance between the ends before it is a question: one metre
/// for rounding.
pub(crate) const LENGTH_SLACK: f64 = 1.0;

use crate::index::{NONE, members};

/// Why a line end requires review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "kebab-case"))]
pub enum Ambiguity {
    /// More than one eligible target.
    MultipleTargets,
    /// Several named targets for the same end.
    ConflictingNames,
    /// Even one direct hit may belong to a site too large to join safely.
    CrowdedSite,
    /// More line ends coincide than a drawing can safely establish as one joint.
    TooManyEnds,
}

impl Ambiguity {
    /// Stable machine key for clients.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConflictingNames => "conflicting-names",
            Self::MultipleTargets => "multiple-targets",
            Self::CrowdedSite => "crowded-site",
            Self::TooManyEnds => "too-many-ends",
        }
    }
}

/// Language for the human explanation of a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// Default language of Display.
    English,
    /// German.
    German,
}

/// What a question is about.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
#[cfg_attr(feature = "serde", serde(tag = "key", rename_all = "kebab-case"))]
pub enum QuestionKind {
    /// A line end that joins nothing. Many are plain ends of a cable; the question is whether something belongs there.
    LooseEnd {
        /// The unconnected end.
        end: LineEnd,
    },
    /// A line end within reach of several objects or lines, or touching several points: which one does it join?
    SeveralCandidates {
        /// The unresolved end.
        end: LineEnd,
        /// Why no choice was made.
        reason: Ambiguity,
        /// Distinct direct hits at the deciding stage, before truncation and site expansion.
        total: usize,
        /// Up to [crate::CANDIDATES] direct hits, by distance then id.
        candidates: Vec<Nearest>,
    },
    /// A connected part that no source feeds.
    NoSource,
    /// A connected part fed from several places with no open point between them: sources at different
    /// [sites](crate::Reach::sites), or at none. The sources of one site are one feed; an open source feeds the parts
    /// it is joined to. Named by the smallest closed source in the part, or by its smallest element when only open
    /// sources beside it feed it.
    SeveralSources,
    /// A closed ring through sources from distinct sites, listed in traversal order.
    SourceLoop,
    /// A recorded length shorter than the straight distance between the line's ends.
    ShorterThanEnds {
        /// The recorded length in metres.
        recorded: f64,
        /// The distance between the ends in metres.
        ends: f64,
    },
    /// A feeder whose elements state different feeders: a wrong connection, or a wrong record.
    MixedFeeders {
        /// Every stated label in the feeder with how many elements state it, most first.
        labels: Vec<(String, usize)>,
    },
}

/// Something the data leave open, with a stable id so that an answer can refer to it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Question {
    /// Stable across runs on the same data, whatever their order, such as `loose-end:C17:start` or `no-source:H4`.
    pub id: String,
    /// What it is about.
    pub kind: QuestionKind,
    /// The elements concerned: the line first, then up to [`CANDIDATES`](crate::CANDIDATES) candidates nearest first;
    /// the elements of a part by id; the sources by id; or the elements that disagree with their feeder, by id.
    pub elements: Vec<String>,
    /// Location for a question about one place. Omitted from JSON when absent.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub at: Option<Coord>,
    /// How many consumers it leaves in doubt, each counted by its [weight](crate::Element::weight): those in parts that
    /// no source feeds or several feed, or those behind the elements that state another feeder. Answer the questions
    /// with the most first.
    pub consumers: u64,
}

impl Question {
    /// Stable machine key, independent of language and element ids.
    pub fn key(&self) -> &'static str {
        match self.kind {
            QuestionKind::LooseEnd { .. } => "loose-end",
            QuestionKind::SeveralCandidates { .. } => "several-candidates",
            QuestionKind::NoSource => "no-source",
            QuestionKind::SeveralSources => "several-sources",
            QuestionKind::SourceLoop => "source-loop",
            QuestionKind::ShorterThanEnds { .. } => "shorter-than-ends",
            QuestionKind::MixedFeeders { .. } => "mixed-feeders",
        }
    }

    /// The line end, when the question concerns one.
    pub fn end(&self) -> Option<LineEnd> {
        match self.kind {
            QuestionKind::LooseEnd { end } | QuestionKind::SeveralCandidates { end, .. } => Some(end),
            _ => None,
        }
    }

    /// False when some direct hits or members of a crowded site may be missing from
    /// the consumer calculation. The weight always describes doubt, never guaranteed gain.
    pub fn impact_complete(&self) -> bool {
        match &self.kind {
            QuestionKind::SeveralCandidates { reason, total, candidates, .. } => {
                *reason != Ambiguity::CrowdedSite && candidates.len() == *total
            }
            _ => true,
        }
    }

    /// Render on demand without changing any machine-readable fields.
    pub fn message(&self, language: Language) -> String {
        Explanation(self, language).to_string()
    }
}
struct Explanation<'a>(&'a Question, Language);

impl fmt::Display for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Explanation(self, Language::English).fmt(f)
    }
}
impl fmt::Display for Explanation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let q = self.0;
        let de = self.1 == Language::German;
        let first = Shown(q.elements.first().map_or("", String::as_str));
        let list = |items: &[String], sep: &str| {
            items.iter().map(|s| Shown(s).to_string()).collect::<Vec<_>>().join(sep)
        };
        write!(f, "{}: ", Shown(&q.id))?;
        match &q.kind {
            QuestionKind::LooseEnd { end } => {
                if de {
                    let side = if *end == LineEnd::Start { "Anfang" } else { "Ende" };
                    write!(f, "{side} von {first} ohne Verbindung")
                } else {
                    write!(f, "this end of {first} joins nothing")
                }
            }
            QuestionKind::SeveralCandidates { reason, total, candidates, .. } => {
                let shown = candidates.len();
                let ids = list(q.elements.get(1..).unwrap_or_default(), if de { " oder " } else { " or " });
                match (reason, de) {
                    (Ambiguity::CrowdedSite, true) => {
                        write!(f, "{first}: zu viele Objekte am Standort bei {ids}")?
                    }
                    (Ambiguity::CrowdedSite, false) => write!(f, "{first}: crowded site at {ids}")?,
                    (Ambiguity::TooManyEnds, true) => write!(f, "{first}: zu viele Leitungsenden bei {ids}")?,
                    (Ambiguity::TooManyEnds, false) => write!(f, "{first}: too many touching ends at {ids}")?,
                    (Ambiguity::ConflictingNames, true) => {
                        write!(f, "{first}: widersprüchliche Verweise auf {ids}")?
                    }
                    (Ambiguity::ConflictingNames, false) => {
                        write!(f, "{first}: conflicting references to {ids}")?
                    }
                    (_, true) => write!(f, "{first}: mögliche Verbindung mit {ids}")?,
                    (_, false) => write!(f, "{first} could join {ids}")?,
                }
                if shown < *total {
                    if de {
                        write!(f, " ({shown} von {total} angezeigt)")?;
                    } else {
                        write!(f, " (showing {shown} of {total})")?;
                    }
                }
                Ok(())
            }
            QuestionKind::NoSource if de => {
                write!(f, "{} Elemente ohne Einspeisung, darunter {first}", q.elements.len())
            }
            QuestionKind::NoSource => {
                write!(f, "no source feeds {} element(s), among them {first}", q.elements.len())
            }
            QuestionKind::SourceLoop if de => {
                write!(f, "Geschlossener Ring mit mehreren Einspeisungen: {}", list(&q.elements, ", "))
            }
            QuestionKind::SourceLoop => {
                write!(f, "closed ring through several sources: {}", list(&q.elements, ", "))
            }
            QuestionKind::SeveralSources if de => {
                write!(f, "Einspeisungen ohne offene Trennstelle verbunden: {}", list(&q.elements, ", "))
            }
            QuestionKind::SeveralSources => {
                write!(f, "sources joined without an open point: {}", list(&q.elements, ", "))
            }
            QuestionKind::ShorterThanEnds { recorded, ends } if de => write!(
                f,
                "{first}: erfasste Länge {} m, Abstand der Enden {} m",
                recorded.to_string().replace('.', ","),
                format!("{ends:.1}").replace('.', ",")
            ),
            QuestionKind::ShorterThanEnds { recorded, ends } => {
                write!(f, "{first} is recorded as {recorded} m, its ends are {ends:.1} m apart")
            }
            QuestionKind::MixedFeeders { labels } => {
                let names =
                    labels.iter().map(|(l, n)| format!("{} ({n})", Shown(l))).collect::<Vec<_>>().join(", ");
                if de {
                    write!(
                        f,
                        "ein Abgang mit den Bezeichnungen {names}, {} Abweichungen, darunter {first}",
                        q.elements.len()
                    )
                } else {
                    write!(
                        f,
                        "one feeder, stated as {names}; {} element(s) disagree, among them {first}",
                        q.elements.len()
                    )
                }
            }
        }
    }
}

/// Comparison with the visible facts of a saved question. No outcome changes an answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Review {
    /// All visible fields agree and the impact scope is complete.
    Unchanged,
    /// At least one field differs, including a change in consumer weight.
    Changed,
    /// This id no longer arises in the current drawing.
    Absent,
    /// Visible facts agree but hidden targets or site members may differ.
    Incomplete,
}

/// How a question's consumers in doubt depend on other answers.
#[derive(Clone, Debug)]
enum Doubt {
    /// Fixed when asked.
    Fixed,
    /// The consumers of these parts (no source, or several), unless a part is accepted as meshed.
    Parts(Vec<usize>),
    /// Fixed when asked, and none once this part is accepted as meshed.
    Within(usize),
}

/// Every question of one state of the network, accepted ones included: asked once, shown many times.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    questions: Vec<Question>,
    /// Base priority, unaffected by ordinary acceptances.
    order: Vec<usize>,
    /// Per question, how its consumers in doubt depend on other answers.
    doubt: Vec<Doubt>,
    /// Questions whose acceptance makes each part intentionally meshed.
    meshes: HashMap<usize, Vec<usize>>,
    /// Question id → position.
    pub(crate) ids: HashMap<String, usize>,
}

#[cfg(test)]
thread_local! { static ROW_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

#[test]
fn copies_only_visible_rows() {
    let mut net = Network::new();
    assert!(net.check_window(42, 0).is_empty());
    assert!(net.cache.get().is_none());
    for i in 0..100 {
        net.add(crate::Element::point(format!("p{i}"), Role::Consumer, "home", crate::Coord::new(0., 0.)))
            .unwrap();
    }
    let page = |net: &Network| {
        ROW_COPIES.with(|n| n.set(0));
        assert_eq!(net.check_window(90, 5).len(), 5);
        assert_eq!(ROW_COPIES.with(|n| n.get()), 5);
    };
    page(&net);
    net.accept("no-source:p0").unwrap();
    page(&net);
}

impl Network {
    /// Everything the data leave open and no answer has settled, most consumers in doubt first, then by id.
    ///
    /// - the line ends inference could not settle ([`set_reach`](Network::set_reach)),
    /// - parts without a source, and parts fed from several sites or sources with no open point between them (an open
    ///   point separates parts; an open source still feeds what it is joined to; the sources of one
    ///   [site](crate::Reach::sites) are one feed),
    /// - recorded lengths shorter than the distance between a line's ends,
    /// - feeders whose elements state different feeders ([`Element::feeder`](crate::Element::feeder)).
    ///
    /// [Accepted](Network::accept) questions are left out. A part whose several-sources question is accepted runs
    /// meshed on purpose: it counts as fed, so the other questions in it leave none of its consumers in doubt.
    ///
    /// The questions are worked out once per state of the network; accepting and checking again is cheap.
    pub fn check(&self) -> Vec<Question> {
        self.check_limit(usize::MAX)
    }

    /// The first `limit` open questions in [Self::check] order. Zero skips graph construction.
    /// Only returned questions are cloned. Accepting a mesh can change the priority of other rows.
    pub fn check_limit(&self, limit: usize) -> Vec<Question> {
        self.check_window(0, limit)
    }

    /// Up to `limit` open questions after skipping `offset` visible rows in [Self::check] order.
    /// Only returned rows are cloned. Restart at zero after edits or answers change the order.
    /// A zero limit leaves caches cold.
    pub fn check_window(&self, offset: usize, limit: usize) -> Vec<Question> {
        if limit == 0 {
            return Vec::new();
        }
        let asked = self.asked();
        let open = |k: usize| !self.accepted.contains(&asked.questions[k].id);
        let copy = |k: usize| {
            #[cfg(test)]
            ROW_COPIES.with(|n| n.set(n.get() + 1));
            asked.questions[k].clone()
        };
        if offset >= asked.order.len() {
            return Vec::new();
        }
        if self.accepted.is_empty() {
            return asked.order[offset..].iter().take(limit).copied().map(copy).collect();
        }
        if asked.meshes.is_empty() {
            return asked
                .order
                .iter()
                .copied()
                .filter(|&k| open(k))
                .skip(offset)
                .take(limit)
                .map(copy)
                .collect();
        }
        // Reorder small keys, leaving potentially large lists of members in the cache.
        let mut keys: Vec<_> = asked
            .questions
            .iter()
            .enumerate()
            .filter(|(k, _)| open(*k))
            .map(|(k, q)| (Reverse(self.impact(asked, k)), &q.id, k))
            .collect();
        if offset >= keys.len() {
            return Vec::new();
        }
        // Partition on both boundaries before sorting. A deep page never sorts its prefix.
        if offset > 0 {
            keys.select_nth_unstable(offset);
        }
        let page = &mut keys[offset..];
        if limit < page.len() {
            page.select_nth_unstable(limit);
        }
        let len = limit.min(page.len());
        page[..len].sort_unstable();
        page[..len]
            .iter()
            .copied()
            .map(|(Reverse(consumers), _, k)| {
                let mut q = copy(k);
                q.consumers = consumers;
                q
            })
            .collect()
    }

    /// Compare a saved question with the current evidence, including already accepted
    /// questions. Treat this question as reopened, keeping every other answer in effect.
    /// No answer changes. Compare snapshots of the same network with the same reach.
    pub fn review(&self, saved: &Question) -> Review {
        let asked = self.asked();
        let Some(&k) = asked.ids.get(&saved.id) else { return Review::Absent };
        let current = &asked.questions[k];
        if current.kind != saved.kind
            || current.elements != saved.elements
            || current.at != saved.at
            || self.impact(asked, k) != saved.consumers
        {
            Review::Changed
        } else if current.impact_complete() {
            Review::Unchanged
        } else {
            Review::Incomplete
        }
    }

    fn impact(&self, asked: &Asked, k: usize) -> u64 {
        let meshed = |p: &usize| {
            !self.accepted.is_empty()
                && asked.meshes.get(p).is_some_and(|ids| {
                    ids.iter().any(|&other| other != k && self.accepted.contains(&asked.questions[other].id))
                })
        };
        match &asked.doubt[k] {
            Doubt::Parts(parts) => {
                let ix = self.index();
                parts
                    .iter()
                    .filter(|p| !meshed(p))
                    .fold(0u64, |sum, &p| sum.saturating_add(ix.part_consumers[p]))
            }
            Doubt::Within(p) if meshed(p) => 0,
            _ => asked.questions[k].consumers,
        }
    }

    /// Every question of the current state, accepted ones included.
    pub(crate) fn asked(&self) -> &Asked {
        let ix = self.index();
        ix.asked.get_or_init(|| self.ask())
    }

    fn ask(&self) -> Asked {
        let ix = self.index();
        let e = &self.elements;
        let name = |i: usize| e[i].id.clone();
        let mut out = self.inference().questions.clone();

        // Parts.
        let mut parts = members(&ix.part);
        for members in parts.values_mut() {
            members.sort_unstable_by_key(|&i| ix.rank[i]);
            let p = ix.part[members[0]];
            // Its sources, open ones beside it included.
            let sources = &ix.part_reached[p];
            match ix.part_feeds[p] {
                0 => out.push(Question {
                    id: format!("no-source:{}", e[members[0]].id),
                    kind: QuestionKind::NoSource,
                    elements: members.iter().map(|&i| name(i)).collect(),
                    at: None,
                    consumers: 0,
                }),
                1 => {}
                // Named by its first closed source, which lies in no other part; fed only by open sources beside it,
                // by its first element.
                _ => out.push(Question {
                    id: format!(
                        "several-sources:{}",
                        e[sources.iter().copied().find(|&s| ix.part[s] == p).unwrap_or(members[0])].id
                    ),
                    kind: QuestionKind::SeveralSources,
                    elements: sources.iter().map(|&i| name(i)).collect(),
                    at: None,
                    consumers: 0,
                }),
            }
        }

        for ring in self.multi_source_loops() {
            // Length prefixes distinguish arbitrary ids, including separators in the data.
            use std::fmt::Write;
            let mut id = String::from("source-loop");
            for member in &ring.elements {
                write!(id, ":{}:{member}", member.len()).unwrap();
            }
            out.push(Question {
                id,
                kind: QuestionKind::SourceLoop,
                elements: ring.elements.into_iter().map(str::to_owned).collect(),
                at: None,
                consumers: 0,
            });
        }

        // Lengths.
        for el in e {
            let (Some(recorded), Shape::Line(line)) = (el.length, &el.shape) else { continue };
            let ends = line[0].distance(line[line.len() - 1]);
            if recorded + LENGTH_SLACK < ends {
                out.push(Question {
                    id: format!("shorter-than-ends:{}", el.id),
                    kind: QuestionKind::ShorterThanEnds { recorded, ends },
                    elements: vec![el.id.clone()],
                    at: None,
                    consumers: 0,
                });
            }
        }

        // The parts in doubt, for the questions about connections.
        let mut doubt: Vec<Doubt> = out
            .iter()
            .map(|q| {
                if matches!(q.kind, QuestionKind::ShorterThanEnds { .. }) {
                    return Doubt::Fixed;
                }
                let mut seen: Vec<usize> = Vec::new();
                for id in &q.elements {
                    let Some(&i) = self.by_id.get(id) else { continue };
                    // An open source stands for the parts it feeds.
                    let around: &[usize] = if ix.part[i] == NONE && e[i].role == Role::Source {
                        &self.adjacency()[i]
                    } else {
                        &[]
                    };
                    for p in std::iter::once(i).chain(around.iter().copied()).map(|j| ix.part[j]) {
                        if p != NONE && !seen.contains(&p) && ix.part_feeds[p] != 1 {
                            seen.push(p);
                        }
                    }
                }
                Doubt::Parts(seen)
            })
            .collect();

        // Stated feeders.
        let mut groups = members(&ix.group);
        for members in groups.values_mut() {
            let mut counts: HashMap<&str, usize> = HashMap::new();
            for &i in members.iter() {
                if let Some(label) = &e[i].feeder {
                    *counts.entry(label.as_str()).or_default() += 1;
                }
            }
            if counts.len() < 2 {
                continue;
            }
            let mut labels: Vec<(String, usize)> =
                counts.into_iter().map(|(l, c)| (l.to_string(), c)).collect();
            labels.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let most = (labels[0].1 > labels[1].1).then(|| labels[0].0.as_str());
            members.sort_unstable_by_key(|&i| ix.rank[i]);
            let dissent: Vec<usize> = members
                .iter()
                .copied()
                .filter(|&i| e[i].feeder.as_deref().is_some_and(|l| Some(l) != most))
                .collect();
            out.push(Question {
                id: format!("mixed-feeders:{}", e[members[0]].id),
                consumers: ix.behind_any(self, &dissent),
                elements: dissent.into_iter().map(name).collect(),
                kind: QuestionKind::MixedFeeders { labels },
                at: None,
            });
            doubt.push(Doubt::Within(ix.part[members[0]]));
        }

        for (q, scope) in out.iter_mut().zip(&doubt) {
            if let Doubt::Parts(parts) = scope {
                q.consumers = parts.iter().fold(0u64, |sum, &p| sum.saturating_add(ix.part_consumers[p]));
            }
        }
        let mut order: Vec<_> = (0..out.len()).collect();
        order.sort_unstable_by_key(|&k| (Reverse(out[k].consumers), &out[k].id));
        let ids = out.iter().enumerate().map(|(k, q)| (q.id.clone(), k)).collect();
        let mut meshes: HashMap<_, Vec<_>> = HashMap::new();
        for (k, q) in out.iter().enumerate() {
            if q.kind == QuestionKind::SeveralSources {
                if let Doubt::Parts(parts) = &doubt[k] {
                    for &p in parts {
                        meshes.entry(p).or_default().push(k);
                    }
                }
            }
        }
        Asked { questions: out, order, doubt, ids, meshes }
    }
}
