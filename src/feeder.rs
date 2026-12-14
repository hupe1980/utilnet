//! Feeders: what hangs together behind a source, up to the open points.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Network, QuestionKind, Role};

use crate::index::{NONE, members};

/// A connected group of elements bounded by sources and open points.
///
/// A station with two cables to separate streets has two feeders; two cables that meet again in a closed ring are one.
/// A part that no source feeds is a feeder without a source.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Feeder {
    /// The smallest id among its elements, stable as long as the feeder keeps that element.
    pub id: String,
    /// The sources it hangs on, by id.
    pub sources: Vec<String>,
    /// Its elements (no sources, open points or containers), nearest to a source first, then by id; elements no
    /// source reaches come last, by id. Each element comes after one it hangs on.
    pub elements: Vec<String>,
    /// The open points at its edge, by id.
    pub open_points: Vec<String>,
    /// The ids of the open questions about any of its elements, in the order of [`check`](Network::check); accepted
    /// ones are left out.
    pub questions: Vec<String>,
}

impl Feeder {
    /// Fed and no open question: ready to calculate. A feeder fed from several places is complete only once its
    /// several-sources question is [accepted](Network::accept) as meshed on purpose; the sources of one
    /// [site](crate::Reach::sites) are one feed and ask nothing.
    pub fn is_complete(&self) -> bool {
        !self.sources.is_empty() && self.questions.is_empty()
    }
}

impl Network {
    /// Every feeder, by id.
    ///
    /// ```
    /// use utilnet::{Coord, Element, Network, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::point("S", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    /// net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(0.0, 50.0)]))?;
    /// net.add(Element::line("C2", "cable", vec![Coord::new(0.0, 0.0), Coord::new(50.0, 0.0)]))?;
    /// net.add(Element::point("H1", Role::Consumer, "house", Coord::new(0.0, 50.0)))?;
    /// net.add(Element::point("H2", Role::Consumer, "house", Coord::new(50.0, 0.0)))?;
    ///
    /// let feeders = net.feeders();
    /// assert_eq!(feeders.len(), 2);
    /// assert_eq!(feeders[0].elements, ["C1", "H1"]);
    /// assert!(feeders.iter().all(|f| f.is_complete()));
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn feeders(&self) -> Vec<Feeder> {
        let ix = self.index();
        let e = &self.elements;
        let groups = members(&ix.group);
        // Every feeder in a part, for questions about the whole part.
        let mut in_part: HashMap<usize, Vec<usize>> = HashMap::new();
        for &g in groups.keys() {
            in_part.entry(ix.part[g]).or_default().push(g);
        }
        let mut questions_of: HashMap<usize, Vec<String>> = HashMap::new();
        for q in self.check() {
            let mut seen: Vec<usize> = Vec::new();
            for id in &q.elements {
                let Some(&i) = self.by_id.get(id) else { continue };
                let touched: &[usize] = if q.kind == QuestionKind::SeveralSources {
                    in_part.get(&ix.part[i]).map_or(&[], Vec::as_slice)
                } else if ix.group[i] != NONE {
                    std::slice::from_ref(&ix.group[i])
                } else {
                    &[]
                };
                for &g in touched {
                    if !seen.contains(&g) {
                        seen.push(g);
                        questions_of.entry(g).or_default().push(q.id.clone());
                    }
                }
            }
        }

        let adjacent = self.adjacency();
        let mut out: Vec<(u32, Feeder)> = groups
            .into_iter()
            .map(|(g, mut members)| {
                members.sort_unstable_by_key(|&i| (ix.steps[i], ix.rank[i]));
                let (mut sources, mut open) = (Vec::new(), Vec::new());
                for &m in &members {
                    for &y in &adjacent[m] {
                        if ix.group[y] != g {
                            if e[y].role == Role::Source {
                                sources.push(y);
                            } else if e[y].open {
                                open.push(y);
                            }
                        }
                    }
                }
                let ids = |mut v: Vec<usize>| {
                    v.sort_unstable_by_key(|&i| ix.rank[i]);
                    v.dedup();
                    v.into_iter().map(|i| e[i].id.clone()).collect::<Vec<_>>()
                };
                let first = members.iter().copied().min_by_key(|&i| ix.rank[i]).unwrap_or(g);
                let feeder = Feeder {
                    id: e[first].id.clone(),
                    sources: ids(sources),
                    elements: members.iter().map(|&i| e[i].id.clone()).collect(),
                    open_points: ids(open),
                    questions: questions_of.remove(&g).unwrap_or_default(),
                };
                (ix.rank[first], feeder)
            })
            .collect();
        out.sort_unstable_by_key(|(r, _)| *r);
        out.into_iter().map(|(_, f)| f).collect()
    }
}
