//! Questions: what the data leave open.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Coord, Network, Role, Shape, Shown};

/// A recorded length may be this much shorter than the distance between the ends before it is a question: one metre
/// for rounding.
pub(crate) const LENGTH_SLACK: f64 = 1.0;

use crate::index::{NONE, members};

/// What a question is about.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum QuestionKind {
    /// A line end that joins nothing. Many are plain ends of a cable; the question is whether something belongs there.
    LooseEnd,
    /// A line end within reach of several objects or lines, or touching several points: which one does it join?
    SeveralCandidates,
    /// A connected part that no source feeds.
    NoSource,
    /// A connected part fed from several places with no open point between them: sources at different
    /// [sites](crate::Reach::sites), or at none. The sources of one site are one feed.
    SeveralSources,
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
    /// Where, if it is about one place.
    pub at: Option<Coord>,
    /// How many consumers it leaves in doubt, each counted by its [weight](crate::Element::weight): those in parts that
    /// no source feeds or several feed, or those behind the elements that state another feeder. Answer the questions
    /// with the most first.
    pub consumers: u64,
}

impl fmt::Display for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let id = Shown(&self.id);
        let first = Shown(self.elements.first().map_or("", String::as_str));
        let list = |items: &[String], sep: &str| {
            items.iter().map(|s| Shown(s).to_string()).collect::<Vec<_>>().join(sep)
        };
        match &self.kind {
            QuestionKind::LooseEnd => write!(f, "{id}: this end of {first} joins nothing"),
            QuestionKind::SeveralCandidates => {
                write!(f, "{id}: {first} could join {}", list(&self.elements[1..], " or "))
            }
            QuestionKind::NoSource => {
                write!(f, "{id}: no source feeds {} element(s), among them {first}", self.elements.len())
            }
            QuestionKind::SeveralSources => {
                write!(f, "{id}: sources joined without an open point: {}", list(&self.elements, ", "))
            }
            QuestionKind::ShorterThanEnds { recorded, ends } => {
                write!(f, "{id}: {first} is recorded as {recorded} m, its ends are {ends:.1} m apart")
            }
            QuestionKind::MixedFeeders { labels } => {
                let labels: Vec<String> = labels.iter().map(|(l, n)| format!("{} ({n})", Shown(l))).collect();
                write!(
                    f,
                    "{id}: one feeder, stated as {}; {} element(s) disagree, among them {first}",
                    labels.join(", "),
                    self.elements.len()
                )
            }
        }
    }
}

/// Every question of one state of the network, accepted ones included: asked once, shown many times.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    questions: Vec<Question>,
    /// Per question about connections, the parts it touches that no source feeds or several feed; `None` for
    /// questions whose consumers do not depend on other answers.
    parts: Vec<Option<Vec<usize>>>,
    /// Question id → position.
    pub(crate) ids: HashMap<String, usize>,
}

impl Network {
    /// Everything the data leave open and no answer has settled, most consumers in doubt first, then by id.
    ///
    /// - the line ends inference could not settle ([`set_reach`](Network::set_reach)),
    /// - parts without a source, and parts fed from several sites or sources with no open point between them (an open
    ///   point separates parts; the sources of one [site](crate::Reach::sites) are one feed),
    /// - recorded lengths shorter than the distance between a line's ends,
    /// - feeders whose elements state different feeders ([`Element::feeder`](crate::Element::feeder)).
    ///
    /// [Accepted](Network::accept) questions are left out. A part whose several-sources question is accepted runs
    /// meshed on purpose: it counts as fed, so the other questions in it leave none of its consumers in doubt.
    ///
    /// The questions are worked out once per state of the network; accepting and checking again is cheap.
    pub fn check(&self) -> Vec<Question> {
        let ix = self.index();
        let asked = self.asked();
        let meshed: Vec<usize> = self
            .accepted
            .iter()
            .filter_map(|id| asked.ids.get(id))
            .filter(|&&k| asked.questions[k].kind == QuestionKind::SeveralSources)
            .filter_map(|&k| asked.parts[k].as_ref())
            .flatten()
            .copied()
            .collect();
        let mut out: Vec<Question> = asked
            .questions
            .iter()
            .zip(&asked.parts)
            .filter(|(q, _)| !self.accepted.contains(&q.id))
            .map(|(q, parts)| {
                let mut q = q.clone();
                if let Some(parts) = parts {
                    q.consumers = parts
                        .iter()
                        .filter(|p| !meshed.contains(p))
                        .fold(0u64, |sum, &p| sum.saturating_add(ix.part_consumers[p]));
                }
                q
            })
            .collect();
        out.sort_by(|a, b| (Reverse(a.consumers), &a.id).cmp(&(Reverse(b.consumers), &b.id)));
        out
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
            let sources: Vec<usize> =
                members.iter().copied().filter(|&i| e[i].role == Role::Source).collect();
            match ix.part_feeds[ix.part[members[0]]] {
                0 => out.push(Question {
                    id: format!("no-source:{}", e[members[0]].id),
                    kind: QuestionKind::NoSource,
                    elements: members.iter().map(|&i| name(i)).collect(),
                    at: None,
                    consumers: 0,
                }),
                1 => {}
                _ => out.push(Question {
                    id: format!("several-sources:{}", e[sources[0]].id),
                    kind: QuestionKind::SeveralSources,
                    elements: sources.iter().map(|&i| name(i)).collect(),
                    at: None,
                    consumers: 0,
                }),
            }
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
        let mut doubt: Vec<Option<Vec<usize>>> = out
            .iter()
            .map(|q| {
                if matches!(q.kind, QuestionKind::ShorterThanEnds { .. }) {
                    return None;
                }
                let mut seen: Vec<usize> = Vec::new();
                for id in &q.elements {
                    let Some(&i) = self.by_id.get(id) else { continue };
                    let p = ix.part[i];
                    if p != NONE && !seen.contains(&p) && ix.part_feeds[p] != 1 {
                        seen.push(p);
                    }
                }
                Some(seen)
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
            doubt.push(None);
        }

        let ids = out.iter().enumerate().map(|(k, q)| (q.id.clone(), k)).collect();
        Asked { questions: out, parts: doubt, ids }
    }
}
