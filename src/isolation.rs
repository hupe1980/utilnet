//! Read-only isolation using a caller-selected set of eligible controls.
use crate::{Error, Hop, Network, Role, index::NONE};
use std::collections::VecDeque;

/// A topology preview. The boundary can include redundant devices. It does not establish safe switching.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(tag = "outcome", rename_all = "kebab-case"))]
pub enum Isolation<'a> {
    /// No source currently feeds the line.
    AlreadyUnfed,
    /// The proposed controls cannot stop every supply path.
    Unblocked {
        /// A shortest surviving route from the line to a source.
        path: Vec<Hop<'a>>,
    },
    /// Opening all boundary devices together removes supply from the line.
    Isolated {
        /// First eligible devices reached on every branch, including dead ends, by id.
        boundary: Vec<&'a str>,
        /// Consumers losing their last source, by id.
        consumers: Vec<&'a str>,
        /// Sum of those consumers' weights.
        weight: u64,
    },
}

impl Network {
    /// Preview isolation of a closed line using eligible closed devices.
    ///
    /// Flood from all pieces of the line to the first controls, then verify the
    /// entire boundary together from all sources. A through tap is ineligible:
    /// opening it leaves the continuous line intact. No switch state changes.
    pub fn isolation(&self, target: &str, controls: &[&str]) -> Result<Isolation<'_>, Error> {
        let mut ids = controls.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let mut line = NONE;
        let mut devices = Vec::with_capacity(ids.len());
        // Merge the target into lexical validation order, ahead of a duplicate control.
        let pos = ids.partition_point(|id| *id < target);
        ids.insert(pos, target);
        for (k, id) in ids.into_iter().enumerate() {
            let i = self.index_of(id)?;
            let e = &self.elements[i];
            if k == pos {
                if e.role != Role::Line || e.open {
                    return Err(Error::InvalidTarget(id.into()));
                }
                line = i;
            } else {
                if e.role != Role::Device || e.open {
                    return Err(Error::InvalidControl(id.into()));
                }
                // Neighbours are grouped by owner. A through point meets two pieces of the same line.
                let ix = self.index();
                if ix.graph(self)[i].windows(2).any(|p| ix.owner(p[0]) == ix.owner(p[1])) {
                    return Err(Error::InvalidControl(id.into()));
                }
                devices.push(i);
            }
        }
        let ix = self.index();
        if ix.steps[line] == NONE {
            return Ok(Isolation::AlreadyUnfed);
        }
        let graph = ix.graph(self);
        let mut blocked = vec![false; self.elements.len()];
        for &i in &devices {
            blocked[i] = true;
        }
        let mut queue = VecDeque::from(ix.nodes(line));
        let mut seen = vec![false; graph.len()];
        for &v in &queue {
            seen[v] = true;
        }
        while let Some(v) = queue.pop_front() {
            for &w in &graph[v] {
                if seen[w] {
                    continue;
                }
                seen[w] = true;
                let i = ix.owner(w);
                let e = &self.elements[i];
                if !blocked[i] && !e.open && e.role != Role::Source {
                    queue.push_back(w);
                }
            }
        }
        for &i in &devices {
            blocked[i] = seen[i];
        }
        // Verify against the joint cut. Open sources still feed their neighbours.
        let mut parent = vec![NONE; graph.len()];
        let mut sources: Vec<_> = self
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| (e.role == Role::Source).then_some(i))
            .collect();
        sources.sort_unstable_by_key(|&i| ix.rank[i]);
        for s in sources {
            parent[s] = s;
            queue.push_back(s);
        }
        while let Some(v) = queue.pop_front() {
            if ix.owner(v) == line {
                let mut path = vec![line];
                let mut x = v;
                while parent[x] != x {
                    x = parent[x];
                    path.push(ix.owner(x));
                }
                return Ok(Isolation::Unblocked { path: self.hops(&path) });
            }
            for &w in &graph[v] {
                let i = ix.owner(w);
                if parent[w] == NONE && !blocked[i] {
                    parent[w] = v;
                    if !self.elements[i].open {
                        queue.push_back(w);
                    }
                }
            }
        }
        let boundary =
            devices.into_iter().filter(|&i| blocked[i]).map(|i| self.elements[i].id.as_str()).collect();
        let mut consumers = Vec::new();
        let mut weight = 0u64;
        for (i, e) in self.elements.iter().enumerate() {
            if e.role == Role::Consumer && ix.steps[i] != NONE && parent[i] == NONE {
                consumers.push(e.id.as_str());
                weight += u64::from(e.weight);
            }
        }
        consumers.sort_unstable();
        Ok(Isolation::Isolated { boundary, consumers, weight })
    }
}
