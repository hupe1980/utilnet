//! What tracing, checks and feeders need, built once per state of the network.
//!
//! Everything is ordered by id, so that no answer depends on the order in which elements were added.

use std::collections::{HashMap, VecDeque};
use std::sync::OnceLock;

use crate::check::Asked;
use crate::{Network, Role};

/// No part, no group, not reached.
pub(crate) const NONE: usize = usize::MAX;

/// The members of each label (part or group), each list in index order; `NONE` is no label.
pub(crate) fn members(labels: &[usize]) -> HashMap<usize, Vec<usize>> {
    let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, &label) in labels.iter().enumerate() {
        if label != NONE {
            out.entry(label).or_default().push(i);
        }
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct Index {
    /// Each element's position when sorted by id.
    pub(crate) rank: Vec<u32>,
    /// Neighbours by id.
    pub(crate) adjacent: Vec<Vec<usize>>,
    /// The part of each closed element (joined through closed elements); `NONE` for open elements and containers.
    pub(crate) part: Vec<usize>,
    /// Per part root: closed sources and consumers in it.
    pub(crate) part_sources: Vec<u32>,
    /// Per part root: its consumers, by weight.
    pub(crate) part_consumers: Vec<u64>,
    /// Per part root: the sources tracing reaches from inside it, by id (closed ones inside, open ones beside it).
    part_reached: Vec<Vec<usize>>,
    /// The feeder group of each member (closed, not a source, not a container); `NONE` otherwise.
    pub(crate) group: Vec<usize>,
    /// Steps from the nearest source and the element one step nearer to it; `NONE` when no source reaches it.
    pub(crate) steps: Vec<usize>,
    parent: Vec<usize>,
    /// The dominator tree below a virtual root that feeds every source: `idom` per element, `NONE` if unreached.
    idom: Vec<usize>,
    dominated: Vec<Vec<usize>>,
    /// Per element, the consumers that lose every source without it, by weight.
    behind_count: Vec<u64>,
    /// Every question of this state, asked on first use.
    pub(crate) asked: OnceLock<Asked>,
}

fn find(root: &mut [usize], mut i: usize) -> usize {
    while root[i] != i {
        root[i] = root[root[i]];
        i = root[i];
    }
    i
}

fn unite(root: &mut [usize], a: usize, b: usize) {
    let (a, b) = (find(root, a), find(root, b));
    if a != b {
        root[a.max(b)] = a.min(b);
    }
}

impl Index {
    pub(crate) fn build(net: &Network) -> Index {
        let n = net.elements.len();
        let rank = net.inference().rank.clone();
        let e = &net.elements;
        let mut adjacent = vec![Vec::new(); n];
        for l in net.all_links() {
            adjacent[l.a].push(l.b);
            adjacent[l.b].push(l.a);
        }
        for list in &mut adjacent {
            list.sort_unstable_by_key(|&j| rank[j]);
            list.dedup();
        }
        let closed = |i: usize| !e[i].open && e[i].role != Role::Container;
        let source = |i: usize| e[i].role == Role::Source;
        let member = |i: usize| closed(i) && !source(i);
        let weight = |i: usize| u64::from(e[i].weight);

        // Parts and groups.
        let mut proot: Vec<usize> = (0..n).collect();
        let mut groot: Vec<usize> = (0..n).collect();
        for l in net.all_links() {
            if closed(l.a) && closed(l.b) {
                unite(&mut proot, l.a, l.b);
            }
            if member(l.a) && member(l.b) {
                unite(&mut groot, l.a, l.b);
            }
        }
        let mut part = vec![NONE; n];
        let mut group = vec![NONE; n];
        let (mut part_sources, mut part_consumers) = (vec![0u32; n], vec![0u64; n]);
        let mut part_reached: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            if closed(i) {
                let r = find(&mut proot, i);
                part[i] = r;
                match e[i].role {
                    Role::Source => {
                        part_sources[r] += 1;
                        part_reached[r].push(i);
                    }
                    Role::Consumer => part_consumers[r] = part_consumers[r].saturating_add(weight(i)),
                    _ => {}
                }
            }
            if member(i) {
                group[i] = find(&mut groot, i);
            }
        }
        for l in net.all_links() {
            for (s, x) in [(l.a, l.b), (l.b, l.a)] {
                if source(s) && e[s].open && closed(x) {
                    part_reached[part[x]].push(s);
                }
            }
        }
        for list in &mut part_reached {
            list.sort_unstable_by_key(|&j| rank[j]);
            list.dedup();
        }

        // Every source starts; an open element is entered and not left, unless it is a start.
        let mut sources: Vec<usize> = (0..n).filter(|&i| source(i)).collect();
        sources.sort_unstable_by_key(|&i| rank[i]);
        let passes = |i: usize| source(i) || !e[i].open;
        let (mut steps, mut parent) = (vec![NONE; n], vec![NONE; n]);
        let mut queue = VecDeque::new();
        for &s in &sources {
            steps[s] = 0;
            parent[s] = s;
            queue.push_back(s);
        }
        while let Some(v) = queue.pop_front() {
            if !passes(v) {
                continue;
            }
            for &w in &adjacent[v] {
                if steps[w] == NONE {
                    steps[w] = steps[v] + 1;
                    parent[w] = v;
                    queue.push_back(w);
                }
            }
        }

        let (idom, dominated) = dominators(n, &sources, &adjacent, passes);
        // Counts from the leaves of the dominator tree up.
        let mut order: Vec<usize> = (0..n).filter(|&v| idom[v] == n).collect();
        let mut k = 0;
        while k < order.len() {
            order.extend_from_slice(&dominated[order[k]]);
            k += 1;
        }
        let mut behind_count = vec![0u64; n];
        for &v in order.iter().rev() {
            if e[v].role == Role::Consumer {
                behind_count[v] = behind_count[v].saturating_add(weight(v));
            }
            if idom[v] != n {
                behind_count[idom[v]] = behind_count[idom[v]].saturating_add(behind_count[v]);
            }
        }
        Index {
            rank,
            adjacent,
            part,
            part_sources,
            part_consumers,
            part_reached,
            group,
            steps,
            parent,
            idom,
            dominated,
            behind_count,
            asked: OnceLock::new(),
        }
    }

    /// How many consumers, by weight, lose every source without `i`.
    pub(crate) fn behind_count(&self, i: usize) -> u64 {
        self.behind_count[i]
    }

    /// The consumers that lose every source without at least one of `set`: each counted once, however many of
    /// `set` stand before it. Elements no source reaches count themselves when they are consumers.
    pub(crate) fn behind_any(&self, net: &Network, set: &[usize]) -> u64 {
        let marked: std::collections::HashSet<usize> = set.iter().copied().collect();
        // Whether a strict dominator of each element visited is marked, remembered along the way.
        let mut covered: HashMap<usize, bool> = HashMap::new();
        let n = self.idom.len();
        let mut total = 0u64;
        for &d in &marked {
            if self.idom[d] == NONE {
                if net.elements[d].role == Role::Consumer {
                    total = total.saturating_add(u64::from(net.elements[d].weight));
                }
                continue;
            }
            let mut walked = Vec::new();
            let mut v = self.idom[d];
            let mut hit = false;
            while v < n {
                if let Some(&known) = covered.get(&v) {
                    hit = known;
                    break;
                }
                if marked.contains(&v) {
                    hit = true;
                    break;
                }
                walked.push(v);
                v = self.idom[v];
            }
            for w in walked {
                covered.insert(w, hit);
            }
            if !hit {
                total = total.saturating_add(self.behind_count[d]);
            }
        }
        total
    }

    /// The sources tracing reaches from `i`, by id.
    pub(crate) fn sources_of(&self, net: &Network, i: usize) -> Vec<usize> {
        let e = &net.elements[i];
        if self.part[i] != NONE {
            return self.part_reached[self.part[i]].clone();
        }
        if e.role == Role::Container {
            return Vec::new();
        }
        // An open start is left to every side.
        let mut out: Vec<usize> = if e.role == Role::Source { vec![i] } else { Vec::new() };
        for &y in &self.adjacent[i] {
            if self.part[y] != NONE {
                out.extend_from_slice(&self.part_reached[self.part[y]]);
            } else if net.elements[y].role == Role::Source {
                out.push(y);
            }
        }
        out.sort_unstable_by_key(|&j| self.rank[j]);
        out.dedup();
        out
    }

    /// The way from `i` to its nearest source, both included.
    pub(crate) fn path(&self, i: usize) -> Option<Vec<usize>> {
        if self.parent[i] == NONE {
            return None;
        }
        let mut path = vec![i];
        let mut v = i;
        while self.parent[v] != v {
            v = self.parent[v];
            path.push(v);
        }
        Some(path)
    }

    /// Every element that loses all its sources without `i`, `i` included if it is reached at all.
    pub(crate) fn behind(&self, i: usize) -> Vec<usize> {
        if self.idom[i] == NONE {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut todo = vec![i];
        while let Some(v) = todo.pop() {
            out.push(v);
            todo.extend_from_slice(&self.dominated[v]);
        }
        out
    }
}

/// The dominator tree of the network seen from a virtual root that feeds every source, after Cooper, Harvey and
/// Kennedy, "A Simple, Fast Dominance Algorithm" (2001). `v` dominates `w` when every way from a source to `w` passes
/// `v`. A way leaves an element only if `passes` it.
fn dominators(
    n: usize,
    sources: &[usize],
    adjacent: &[Vec<usize>],
    passes: impl Fn(usize) -> bool,
) -> (Vec<usize>, Vec<Vec<usize>>) {
    let root = n;
    let successors = |v: usize| -> &[usize] {
        if v == root {
            sources
        } else if passes(v) {
            &adjacent[v]
        } else {
            &[]
        }
    };

    // Reverse postorder by an iterative depth-first search: networks are deeper than any stack.
    let mut order = vec![NONE; n + 1];
    let mut postorder: Vec<usize> = Vec::with_capacity(n + 1);
    let mut seen = vec![false; n + 1];
    let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
    seen[root] = true;
    while let Some(top) = stack.last_mut() {
        let (v, next) = *top;
        let succ = successors(v);
        if next < succ.len() {
            top.1 += 1;
            let w = succ[next];
            if !seen[w] {
                seen[w] = true;
                stack.push((w, 0));
            }
        } else {
            order[v] = postorder.len();
            postorder.push(v);
            stack.pop();
        }
    }

    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
    for &s in sources {
        predecessors[s].push(root);
    }
    for (v, list) in adjacent.iter().enumerate() {
        if passes(v) {
            for &w in list {
                predecessors[w].push(v);
            }
        }
    }

    let mut idom = vec![NONE; n + 1];
    idom[root] = root;
    let intersect = |idom: &[usize], mut a: usize, mut b: usize| {
        while a != b {
            while order[a] < order[b] {
                a = idom[a];
            }
            while order[b] < order[a] {
                b = idom[b];
            }
        }
        a
    };
    let mut changed = true;
    while changed {
        changed = false;
        for &v in postorder.iter().rev().skip(1) {
            let mut new = NONE;
            for &p in &predecessors[v] {
                if idom[p] != NONE {
                    new = if new == NONE { p } else { intersect(&idom, p, new) };
                }
            }
            if new != NONE && idom[v] != new {
                idom[v] = new;
                changed = true;
            }
        }
    }

    let mut dominated = vec![Vec::new(); n];
    for v in 0..n {
        if idom[v] != NONE && idom[v] != root {
            dominated[idom[v]].push(v);
        }
    }
    idom.truncate(n);
    (idom, dominated)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brute force: `w` is behind `v` when `w` is reached from the sources, and not once `v` is blocked.
    fn behind_brute(
        n: usize,
        sources: &[usize],
        adjacent: &[Vec<usize>],
        open: &[bool],
        v: usize,
    ) -> Vec<usize> {
        let reach = |blocked: Option<usize>| {
            let mut seen = vec![false; n];
            let mut todo: Vec<usize> = sources.iter().copied().filter(|&s| Some(s) != blocked).collect();
            for &s in &todo {
                seen[s] = true;
            }
            while let Some(x) = todo.pop() {
                if open[x] && !sources.contains(&x) {
                    continue;
                }
                for &y in &adjacent[x] {
                    if !seen[y] && Some(y) != blocked {
                        seen[y] = true;
                        todo.push(y);
                    }
                }
            }
            seen
        };
        let (with, without) = (reach(None), reach(Some(v)));
        (0..n).filter(|&w| with[w] && !without[w]).collect()
    }

    #[test]
    fn dominators_match_brute_force() {
        // Small pseudo-random graphs with rings, open elements and several sources.
        let mut seed = 7u64;
        let mut next = |m: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % m
        };
        for _ in 0..300 {
            let n = 2 + next(12);
            let mut adjacent = vec![Vec::new(); n];
            for _ in 0..next(2 * n) {
                let (a, b) = (next(n), next(n));
                if a != b && !adjacent[a].contains(&b) {
                    adjacent[a].push(b);
                    adjacent[b].push(a);
                }
            }
            let sources: Vec<usize> = (0..n).filter(|_| next(4) == 0).collect();
            let open: Vec<bool> = (0..n).map(|_| next(5) == 0).collect();
            let passes = |v: usize| sources.contains(&v) || !open[v];
            let (idom, dominated) = dominators(n, &sources, &adjacent, passes);
            for (v, &d) in idom.iter().enumerate() {
                let mut got = Vec::new();
                if d != NONE {
                    let mut todo = vec![v];
                    while let Some(x) = todo.pop() {
                        got.push(x);
                        todo.extend_from_slice(&dominated[x]);
                    }
                }
                got.sort_unstable();
                assert_eq!(
                    got,
                    behind_brute(n, &sources, &adjacent, &open, v),
                    "{adjacent:?} {sources:?} {open:?}"
                );
            }
        }
    }
}
