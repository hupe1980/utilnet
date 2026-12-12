//! What tracing, checks and feeders need, built once per state of the network.
//!
//! Everything is ordered by id, so that no answer depends on the order in which elements were added.

use std::collections::{HashMap, VecDeque};
use std::sync::OnceLock;

use crate::check::Asked;
use crate::geom::{along, to_line};
use crate::{Network, Role, Shape, TOUCH};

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
    /// Steps from the nearest source; `NONE` when no source reaches it.
    pub(crate) steps: Vec<usize>,
    /// Tracing reads a line with closed points of a passed-through kind on it as its pieces between them. Nodes
    /// `0..n` are the elements (a cut line is its first piece), the others its further pieces.
    pieces: Pieces,
    /// Per node: steps from the nearest source and the node one step nearer to it, `NONE` when no source reaches it.
    node_steps: Vec<usize>,
    parent: Vec<usize>,
    /// The dominator tree below a virtual root that feeds every source: `idom` per node, `NONE` if unreached.
    idom: Vec<usize>,
    dominated: Vec<Vec<usize>>,
    /// Per node, the consumers that lose every source without it, by weight.
    behind_count: Vec<u64>,
    /// Per element, the same: for a cut line, without the whole line.
    count: Vec<u64>,
    /// When lines are cut: the dominator tree of the element graph, for what a whole cut line carries.
    lines: Option<(Vec<usize>, Vec<Vec<usize>>)>,
    /// Every question of this state, asked on first use.
    pub(crate) asked: OnceLock<Asked>,
}

pub(crate) fn find(root: &mut [usize], mut i: usize) -> usize {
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
        let pieces = Pieces::build(net, &rank, &adjacent);
        let graph = pieces.graph.as_deref().unwrap_or(&adjacent);
        let nodes = graph.len();
        let owner = |v: usize| pieces.owner(v);
        let passes = |v: usize| source(owner(v)) || !e[owner(v)].open;
        let (mut node_steps, mut parent) = (vec![NONE; nodes], vec![NONE; nodes]);
        let mut queue = VecDeque::new();
        for &s in &sources {
            node_steps[s] = 0;
            parent[s] = s;
            queue.push_back(s);
        }
        while let Some(v) = queue.pop_front() {
            if !passes(v) {
                continue;
            }
            for &w in &graph[v] {
                if node_steps[w] == NONE {
                    node_steps[w] = node_steps[v] + 1;
                    parent[w] = v;
                    queue.push_back(w);
                }
            }
        }
        let mut steps = node_steps[..n].to_vec();
        for (v, &s) in node_steps.iter().enumerate().skip(n) {
            let o = owner(v);
            steps[o] = steps[o].min(s);
        }

        let (idom, dominated) = dominators(nodes, &sources, graph, passes);
        let consumer = |v: usize| if v < n && e[v].role == Role::Consumer { weight(v) } else { 0 };
        let behind_count = counts(&idom, &dominated, consumer);
        // A cut line is lost as a whole: what it carries is read from the element graph, where it is one node. Its
        // pieces alone would miss what a ring feeds past each of them.
        let mut count = behind_count[..n].to_vec();
        let lines = pieces.graph.is_some().then(|| {
            let (idom, dominated) = dominators(n, &sources, &adjacent, |v| source(v) || !e[v].open);
            let whole = counts(&idom, &dominated, consumer);
            for &line in pieces.of.keys() {
                count[line] = whole[line];
            }
            (idom, dominated)
        });
        Index {
            rank,
            adjacent,
            part,
            part_sources,
            part_consumers,
            part_reached,
            group,
            steps,
            pieces,
            node_steps,
            parent,
            idom,
            dominated,
            behind_count,
            count,
            lines,
            asked: OnceLock::new(),
        }
    }

    /// How many consumers, by weight, lose every source without `i`.
    pub(crate) fn behind_count(&self, i: usize) -> u64 {
        self.count[i]
    }

    /// The nodes of an element: itself, and a cut line's further pieces.
    fn nodes(&self, i: usize) -> Vec<usize> {
        self.pieces.of.get(&i).cloned().unwrap_or_else(|| vec![i])
    }

    /// The consumers that lose every source without at least one of `set`: each counted once, however many of
    /// `set` stand before it. Elements no source reaches count themselves when they are consumers.
    pub(crate) fn behind_any(&self, net: &Network, set: &[usize]) -> u64 {
        let consumer = |i: &usize| net.elements[*i].role == Role::Consumer;
        let weight = |i: usize| u64::from(net.elements[i].weight);
        if set.iter().any(|i| self.pieces.of.contains_key(i)) {
            // A cut line counts as a whole: listed, each consumer once.
            let mut lost: std::collections::HashSet<usize> = set.iter().copied().filter(consumer).collect();
            for &i in set {
                lost.extend(self.behind(i).into_iter().filter(consumer));
            }
            return lost.into_iter().map(weight).fold(0, u64::saturating_add);
        }
        let marked: std::collections::HashSet<usize> = set.iter().copied().collect();
        // Whether a strict dominator of each element visited is marked, remembered along the way.
        let mut covered: HashMap<usize, bool> = HashMap::new();
        let n = self.idom.len();
        let mut total = 0u64;
        for &d in &marked {
            if self.idom[d] == NONE {
                if consumer(&d) {
                    total = total.saturating_add(weight(d));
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

    /// The way from `i` to its nearest source, both included; a cut line once per piece it passes.
    pub(crate) fn path(&self, i: usize) -> Option<Vec<usize>> {
        // A cut line starts from its piece nearest to a source; between equals the first.
        let mut v = self
            .nodes(i)
            .into_iter()
            .filter(|&v| self.parent[v] != NONE)
            .min_by_key(|&v| self.node_steps[v])?;
        let mut path = vec![i];
        while self.parent[v] != v {
            v = self.parent[v];
            let o = self.pieces.owner(v);
            if path.last() != Some(&o) {
                path.push(o);
            }
        }
        Some(path)
    }

    /// Every element that loses all its sources without `i`, `i` included if it is reached at all.
    pub(crate) fn behind(&self, i: usize) -> Vec<usize> {
        let n = self.rank.len();
        match &self.lines {
            Some((idom, dominated)) if self.pieces.of.contains_key(&i) => {
                if idom[i] == NONE {
                    Vec::new()
                } else {
                    subtree(dominated, i)
                }
            }
            _ if self.idom[i] == NONE => Vec::new(),
            _ => subtree(&self.dominated, i).into_iter().filter(|&v| v < n).collect(),
        }
    }
}

/// A line cut for tracing at the closed points of a passed-through kind lying on it.
#[derive(Clone, Debug, Default)]
struct Pieces {
    /// The tracing graph, when any line is cut; otherwise tracing reads the element graph.
    graph: Option<Vec<Vec<usize>>>,
    /// Per cut line, its nodes in order along it: the line itself first.
    of: HashMap<usize, Vec<usize>>,
    /// The line of each further piece, from node `elements` on.
    lines: Vec<usize>,
    elements: usize,
}

impl Pieces {
    fn owner(&self, v: usize) -> usize {
        if v < self.elements { v } else { self.lines[v - self.elements] }
    }

    /// Cuts every line at its closed partners of a passed-through kind more than [`TOUCH`] from its ends, in order
    /// along it, the same place by id. Each other partner hangs on the piece at its nearest position along the line:
    /// inference says where it met the line, a recorded partner is measured. An open point is no cut: a line is not
    /// cut by a point drawn on it, so reachability stays that of the element graph.
    fn build(net: &Network, rank: &[u32], adjacent: &[Vec<usize>]) -> Pieces {
        let n = adjacent.len();
        let e = &net.elements;
        let mut pieces = Pieces { elements: n, ..Pieces::default() };
        if net.reach.through_nothing() {
            return pieces;
        }
        let inferred = &net.inference().along;
        // Where `x` meets line `l`, in metres from its start.
        let position = |l: usize, x: usize| -> f64 {
            if let Some(&m) = inferred.get(&(l, x)) {
                return m;
            }
            let Shape::Line(line) = &e[l].shape else { return 0.0 };
            match &e[x].shape {
                Shape::Point(c) => along(*c, line),
                Shape::Line(other) => {
                    let (a, b) = (other[0], other[other.len() - 1]);
                    along(if to_line(a, line) <= to_line(b, line) { a } else { b }, line)
                }
            }
        };
        // Per cut line: the cut positions in order and, per cut point, its number.
        let mut cuts: HashMap<usize, (Vec<f64>, HashMap<usize, usize>)> = HashMap::new();
        for (l, el) in e.iter().enumerate() {
            let (Shape::Line(_), Role::Line, Some([s, t])) = (&el.shape, el.role, el.ends()) else {
                continue;
            };
            let mut on: Vec<(f64, usize)> = adjacent[l]
                .iter()
                .copied()
                .filter(|&x| {
                    let Shape::Point(c) = e[x].shape else { return false };
                    !e[x].open
                        && net.reach.passes(&e[x].kind)
                        && c.distance(s) > TOUCH
                        && c.distance(t) > TOUCH
                })
                .map(|x| (position(l, x), x))
                .collect();
            if on.is_empty() {
                continue;
            }
            on.sort_by(|a, b| a.0.total_cmp(&b.0).then(rank[a.1].cmp(&rank[b.1])));
            let mut nodes = vec![l];
            for _ in &on {
                nodes.push(n + pieces.lines.len());
                pieces.lines.push(l);
            }
            pieces.of.insert(l, nodes);
            let number = on.iter().enumerate().map(|(k, &(_, x))| (x, k)).collect();
            cuts.insert(l, (on.into_iter().map(|(m, _)| m).collect(), number));
        }
        if cuts.is_empty() {
            return pieces;
        }
        // The nodes of `l` that `x` joins: the pieces beside a cut, or the piece at its position.
        let attach = |l: usize, x: usize| -> Vec<usize> {
            let (Some((at, number)), Some(nodes)) = (cuts.get(&l), pieces.of.get(&l)) else { return vec![l] };
            match number.get(&x) {
                Some(&k) => vec![nodes[k], nodes[k + 1]],
                None => {
                    let m = position(l, x);
                    vec![nodes[at.partition_point(|&c| c < m)]]
                }
            }
        };
        let total = n + pieces.lines.len();
        let mut graph = vec![Vec::new(); total];
        for (a, list) in adjacent.iter().enumerate() {
            for &b in list.iter().filter(|&&b| a < b) {
                for &u in &attach(a, b) {
                    for &v in &attach(b, a) {
                        graph[u].push(v);
                        graph[v].push(u);
                    }
                }
            }
        }
        let key = |v: usize| (rank[pieces.owner(v)], v);
        for list in &mut graph {
            list.sort_unstable_by_key(|&v| key(v));
            list.dedup();
        }
        pieces.graph = Some(graph);
        pieces
    }
}

/// Per node, the weights of the consumers that lose every source without it, summed from the leaves of the
/// dominator tree up.
fn counts(idom: &[usize], dominated: &[Vec<usize>], weight: impl Fn(usize) -> u64) -> Vec<u64> {
    let nodes = idom.len();
    let mut order: Vec<usize> = (0..nodes).filter(|&v| idom[v] == nodes).collect();
    let mut k = 0;
    while k < order.len() {
        order.extend_from_slice(&dominated[order[k]]);
        k += 1;
    }
    let mut count = vec![0u64; nodes];
    for &v in order.iter().rev() {
        count[v] = count[v].saturating_add(weight(v));
        if idom[v] != nodes {
            count[idom[v]] = count[idom[v]].saturating_add(count[v]);
        }
    }
    count
}

/// `start` and every node it dominates.
fn subtree(dominated: &[Vec<usize>], start: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut todo = vec![start];
    while let Some(v) = todo.pop() {
        out.push(v);
        todo.extend_from_slice(&dominated[v]);
    }
    out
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
