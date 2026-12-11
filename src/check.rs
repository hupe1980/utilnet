//! Questions: what the data leave open.

use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Coord, Network, Role, Shape};

/// A recorded length may be this much shorter than the distance between the ends before it is a question: one metre
/// for rounding.
pub(crate) const LENGTH_SLACK: f64 = 1.0;

/// What a question is about.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum QuestionKind {
    /// A line end that joins nothing. Many are plain ends of a cable; the question is whether something belongs there.
    LooseEnd,
    /// A line end within reach of several objects or lines: which one does it join?
    SeveralCandidates,
    /// A connected part that no source feeds.
    NoSource,
    /// A connected part with several sources and no open point between them.
    SeveralSources,
    /// A recorded length shorter than the straight distance between the line's ends.
    ShorterThanEnds {
        /// The recorded length in metres.
        recorded: f64,
        /// The distance between the ends in metres.
        ends: f64,
    },
}

/// Something the data leave open, with a stable id so that an answer can refer to it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Question {
    /// Stable across runs on the same data, such as `loose-end:C17:start` or `no-source:H4`.
    pub id: String,
    /// What it is about.
    pub kind: QuestionKind,
    /// The elements concerned: the line first, then the candidates nearest first; or every element of the part.
    pub elements: Vec<String>,
    /// Where, if it is about one place.
    pub at: Option<Coord>,
}

impl fmt::Display for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let first = self.elements.first().map_or("", String::as_str);
        match &self.kind {
            QuestionKind::LooseEnd => write!(f, "{}: this end of {first} joins nothing", self.id),
            QuestionKind::SeveralCandidates => {
                write!(f, "{}: {first} could join {}", self.id, self.elements[1..].join(" or "))
            }
            QuestionKind::NoSource => {
                write!(
                    f,
                    "{}: no source feeds {} element(s), among them {first}",
                    self.id,
                    self.elements.len()
                )
            }
            QuestionKind::SeveralSources => {
                write!(f, "{}: sources joined without an open point: {}", self.id, self.elements.join(", "))
            }
            QuestionKind::ShorterThanEnds { recorded, ends } => {
                write!(f, "{}: {first} is recorded as {recorded} m, its ends are {ends:.1} m apart", self.id)
            }
        }
    }
}

impl Network {
    /// Everything the data leave open: the questions of the last [`connect`](Network::connect), then parts without a
    /// source or with several, then recorded lengths that cannot be right.
    ///
    /// A part is what hangs together through connections; an open point separates parts.
    pub fn check(&self) -> Vec<Question> {
        let mut out = self.questions.clone();
        let n = self.elements.len();
        let mut root: Vec<usize> = (0..n).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        for l in &self.links {
            if self.elements[l.a].open || self.elements[l.b].open {
                continue;
            }
            let (a, b) = (find(&mut root, l.a), find(&mut root, l.b));
            if a != b {
                root[a.max(b)] = a.min(b);
            }
        }
        let mut parts: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, e) in self.elements.iter().enumerate() {
            if e.role == Role::Container || e.open {
                continue;
            }
            let r = find(&mut root, i);
            parts[r].push(i);
        }
        for part in parts.iter().filter(|p| !p.is_empty()) {
            let ids = || part.iter().map(|&i| self.elements[i].id.clone()).collect::<Vec<_>>();
            let sources: Vec<&str> = part
                .iter()
                .filter(|&&i| self.elements[i].role == Role::Source)
                .map(|&i| self.elements[i].id.as_str())
                .collect();
            match sources.len() {
                0 => out.push(Question {
                    id: format!("no-source:{}", self.elements[part[0]].id),
                    kind: QuestionKind::NoSource,
                    elements: ids(),
                    at: None,
                }),
                1 => {}
                _ => out.push(Question {
                    id: format!("several-sources:{}", sources.join("+")),
                    kind: QuestionKind::SeveralSources,
                    elements: sources.iter().map(|s| s.to_string()).collect(),
                    at: None,
                }),
            }
        }
        for e in &self.elements {
            let (Some(recorded), Shape::Line(line)) = (e.length, &e.shape) else { continue };
            let ends = line[0].distance(line[line.len() - 1]);
            if recorded + LENGTH_SLACK < ends {
                out.push(Question {
                    id: format!("shorter-than-ends:{}", e.id),
                    kind: QuestionKind::ShorterThanEnds { recorded, ends },
                    elements: vec![e.id.clone()],
                    at: None,
                });
            }
        }
        out
    }
}
