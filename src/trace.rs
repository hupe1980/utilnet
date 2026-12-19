//! Tracing: what feeds an element, by which path, and what hangs on it.
//!
//! Supply queries share an index for each state. A direct route needs only the connection.
//! Longer point-to-point routes search the indexed pieces on demand.

use crate::{Error, Network, Role};

impl Network {
    /// The sources that feed an element, by id. Open points stop the way, except where the element itself is open: an
    /// open switch is fed from both sides.
    pub fn sources_of(&self, id: &str) -> Result<Vec<&str>, Error> {
        let i = self.index_of(id)?;
        let ix = self.index();
        Ok(ix.sources_of(self, i).into_iter().map(|s| self.elements[s].id.as_str()).collect())
    }

    /// The shortest way from an element to a source, by number of elements, both included. Between equally near
    /// sources the one whose id sorts first wins. `None` when no source feeds it.
    pub fn path_to_source(&self, id: &str) -> Result<Option<Vec<&str>>, Error> {
        let i = self.index_of(id)?;
        Ok(self.index().path(i).map(|p| p.into_iter().map(|k| self.elements[k].id.as_str()).collect()))
    }

    /// The consumers that lose every source without this element, by id: which homes hang on this cable.
    ///
    /// In a network with rings, a consumer that another way still feeds is not counted. The answer is read from the
    /// dominator tree of the current state, so it costs its own length; to colour a map, use
    /// [`count_behind`](Network::count_behind).
    pub fn consumers_behind(&self, id: &str) -> Result<Vec<&str>, Error> {
        let i = self.index_of(id)?;
        let ix = self.index();
        let mut out: Vec<usize> =
            ix.behind(i).into_iter().filter(|&k| self.elements[k].role == Role::Consumer).collect();
        out.sort_unstable_by_key(|&k| ix.rank[k]);
        Ok(out.into_iter().map(|k| self.elements[k].id.as_str()).collect())
    }

    /// How many consumers lose every source without this element, each counted by its
    /// [weight](crate::Element::weight): with no weights set, the length of
    /// [`consumers_behind`](Network::consumers_behind), without listing them.
    ///
    /// Counted once for the whole network: constant time per element after the first question.
    pub fn count_behind(&self, id: &str) -> Result<u64, Error> {
        let i = self.index_of(id)?;
        Ok(self.index().behind_count(i))
    }
}

/// One step along a route. The evidence belongs to the current network.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Hop<'a> {
    /// Nearer the starting element.
    pub from: &'a str,
    /// Nearer the destination.
    pub to: &'a str,
    /// Recorded attribution or inference evidence.
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub basis: &'a crate::Basis,
}

impl Network {
    /// How two elements are joined, or `None` if there is no direct connection.
    /// Expected constant time after inference.
    pub fn basis(&self, a: &str, b: &str) -> Result<Option<&crate::Basis>, Error> {
        let (i, j) = (self.index_of(a)?, self.index_of(b)?);
        Ok(self.basis_at(i, j))
    }
    pub(crate) fn basis_at(&self, i: usize, j: usize) -> Option<&crate::Basis> {
        let key = (i.min(j), i.max(j));
        if let Some(&k) = self.pairs.get(&key) {
            return Some(&self.links[k].basis);
        }
        let inferred = self.inference();
        inferred.pairs.get(&key).map(|&k| &inferred.links[k].basis)
    }

    /// The steps of [Self::path_to_source], with the evidence for each.
    /// A source has an empty path of steps. An unfed element has no path.
    pub fn path_to_source_with_basis(&self, id: &str) -> Result<Option<Vec<Hop<'_>>>, Error> {
        let i = self.index_of(id)?;
        Ok(self.index().path(i).map(|path| self.hops(&path)))
    }

    /// A shortest route in steps, including both endpoints. Ties follow id order.
    /// Open elements are valid endpoints but cannot be crossed. No source is required.
    /// A line cut at a through point can appear once for each piece visited.
    pub fn path(&self, a: &str, b: &str) -> Result<Option<Vec<&str>>, Error> {
        Ok(self.route(a, b)?.map(|path| path.into_iter().map(|i| self.elements[i].id.as_str()).collect()))
    }

    /// The steps of [Self::path] with their evidence. A self route has no steps.
    pub fn path_with_basis(&self, a: &str, b: &str) -> Result<Option<Vec<Hop<'_>>>, Error> {
        Ok(self.route(a, b)?.map(|path| self.hops(&path)))
    }

    fn route(&self, a: &str, b: &str) -> Result<Option<Vec<usize>>, Error> {
        let (a, b) = (self.index_of(a)?, self.index_of(b)?);
        if a == b {
            return Ok(Some(vec![a]));
        }
        // Every piece is eligible at either endpoint, so a direct link is always optimal.
        if self.basis_at(a, b).is_some() {
            return Ok(Some(vec![a, b]));
        }
        Ok(self.index().between(self, a, b))
    }

    pub(crate) fn hops(&self, path: &[usize]) -> Vec<Hop<'_>> {
        path.windows(2)
            .map(|w| Hop {
                from: &self.elements[w[0]].id,
                to: &self.elements[w[1]].id,
                basis: self.basis_at(w[0], w[1]).expect("each path edge comes from a connection"),
            })
            .collect()
    }

    /// All elements losing their last source, including the cut itself if fed, in id order.
    /// A line still fed on any piece stays out. Sources sharing a site count as one feed.
    pub fn elements_behind(&self, id: &str) -> Result<Vec<&str>, Error> {
        let i = self.index_of(id)?;
        let ix = self.index();
        let mut out = ix.lost(i);
        out.sort_unstable_by_key(|&k| ix.rank[k]);
        Ok(out.into_iter().map(|k| self.elements[k].id.as_str()).collect())
    }
}
