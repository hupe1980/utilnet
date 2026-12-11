//! Tracing: what feeds an element, by which path, and what hangs on it.

use std::collections::VecDeque;

use crate::{Error, Network, Role};

impl Network {
    pub(crate) fn adjacency(&self) -> Vec<Vec<usize>> {
        let mut adjacent = vec![Vec::new(); self.elements.len()];
        for l in &self.links {
            adjacent[l.a].push(l.b);
            adjacent[l.b].push(l.a);
        }
        adjacent
    }

    /// Breadth first from `starts`; an open point is reached but not passed, and `blocked` is not entered.
    /// Returns the parent of every element reached (`usize::MAX` for a start).
    fn reach_from(
        &self,
        adjacent: &[Vec<usize>],
        starts: &[usize],
        blocked: Option<usize>,
    ) -> Vec<Option<usize>> {
        let mut parent = vec![None; self.elements.len()];
        let mut queue = VecDeque::new();
        for &s in starts {
            if Some(s) != blocked && parent[s].is_none() {
                parent[s] = Some(usize::MAX);
                queue.push_back(s);
            }
        }
        while let Some(v) = queue.pop_front() {
            if parent[v] != Some(usize::MAX) && self.elements[v].open {
                continue;
            }
            for &w in &adjacent[v] {
                if parent[w].is_none() && Some(w) != blocked {
                    parent[w] = Some(v);
                    queue.push_back(w);
                }
            }
        }
        parent
    }

    fn sources(&self) -> Vec<usize> {
        (0..self.elements.len()).filter(|&i| self.elements[i].role == Role::Source).collect()
    }

    /// The sources that feed an element, in the order added. Open points stop the way.
    pub fn sources_of(&self, id: &str) -> Result<Vec<&str>, Error> {
        let i = self.index(id)?;
        let reached = self.reach_from(&self.adjacency(), &[i], None);
        Ok(self
            .sources()
            .into_iter()
            .filter(|&s| reached[s].is_some())
            .map(|s| self.elements[s].id.as_str())
            .collect())
    }

    /// The shortest way from an element to a source, by number of elements, both included. `None` when no source
    /// feeds it.
    pub fn path_to_source(&self, id: &str) -> Result<Option<Vec<&str>>, Error> {
        let i = self.index(id)?;
        let parent = self.reach_from(&self.adjacency(), &[i], None);
        // The nearest source: the one found first, by distance in steps.
        let mut best: Option<(usize, usize)> = None;
        for s in self.sources() {
            if parent[s].is_none() {
                continue;
            }
            let mut steps = 0;
            let mut v = s;
            while let Some(p) = parent[v].filter(|&p| p != usize::MAX) {
                v = p;
                steps += 1;
            }
            if best.is_none_or(|(_, b)| steps < b) {
                best = Some((s, steps));
            }
        }
        let Some((s, _)) = best else { return Ok(None) };
        let mut path = vec![self.elements[s].id.as_str()];
        let mut v = s;
        while let Some(p) = parent[v].filter(|&p| p != usize::MAX) {
            v = p;
            path.push(self.elements[v].id.as_str());
        }
        path.reverse();
        Ok(Some(path))
    }

    /// The consumers that lose every source without this element: which homes hang on this cable.
    ///
    /// In a network with rings, a consumer that another way still feeds is not counted.
    pub fn consumers_behind(&self, id: &str) -> Result<Vec<&str>, Error> {
        let i = self.index(id)?;
        let adjacent = self.adjacency();
        let sources = self.sources();
        let with = self.reach_from(&adjacent, &sources, None);
        let without = self.reach_from(&adjacent, &sources, Some(i));
        Ok((0..self.elements.len())
            .filter(|&k| self.elements[k].role == Role::Consumer && with[k].is_some() && without[k].is_none())
            .map(|k| self.elements[k].id.as_str())
            .collect())
    }
}
