//! What tracing, checks and feeders need, built once per state of the network.
//!
//! Everything is ordered by id, so that no answer depends on the order in which elements were added.

use std::collections::{BTreeMap, HashMap, VecDeque};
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
    /// The part of each closed element (joined through closed elements); `NONE` for open elements and containers.
    pub(crate) part: Vec<usize>,
    /// Per part root: its feeds, by site: the sources in it and the open sources joined to it.
    pub(crate) part_feeds: Vec<u32>,
    /// Per part root: its consumers, by weight.
    pub(crate) part_consumers: Vec<u64>,
    /// Per part root: the sources tracing reaches from inside it, by id (closed ones inside, open ones beside it).
    pub(crate) part_reached: Vec<Vec<usize>>,
    /// The feeder group of each member (closed, not a source, not a container); `NONE` otherwise.
    pub(crate) group: Vec<usize>,
    /// Steps from the nearest source; `NONE` when no source reaches it.
    pub(crate) steps: Vec<usize>,
    /// Tracing reads a line with closed points of a passed-through kind on it as its pieces between them. Nodes
    /// `0..n` are the elements (a cut line is its first piece), the others its further pieces.
    pieces: Pieces,
    /// Number of reachable pieces per split line, including partially supplied open lines.
    fed_pieces: HashMap<usize, usize>,
    /// Per node: steps from the nearest source and the node one step nearer to it, `NONE` when no source reaches it.
    node_steps: Vec<usize>,
    parent: Vec<usize>,
    /// The dominator tree below a virtual root that feeds every source: `idom` per node, `NONE` if unreached.
    idom: Vec<usize>,
    dominated: Vec<Vec<usize>>,
    /// Per node, the consumers that lose every source without it, by weight. Nodes from `starts_at` on are the
    /// sites of several sources, each started as one.
    behind_count: Vec<u64>,
    /// Per element, its site's start if it is a source at a site with other sources; `NONE` otherwise.
    start: Vec<usize>,
    /// The node of the first site start in the tracing graph's dominator tree.
    starts_at: usize,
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
        let adjacent = net.adjacency();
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
        let site = &net.inference().site;
        // A source's feed: its site, or itself at no site.
        let feed = |i: usize| if site[i] == NONE { i } else { n + site[i] };
        let mut feeds: Vec<(usize, usize)> = Vec::new();
        let mut part_consumers = vec![0u64; n];
        let mut part_reached: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            if closed(i) {
                let r = find(&mut proot, i);
                part[i] = r;
                match e[i].role {
                    Role::Source => {
                        feeds.push((r, feed(i)));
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
        // An open source feeds the parts it is joined to, as tracing starts from it.
        for l in net.all_links() {
            for (s, x) in [(l.a, l.b), (l.b, l.a)] {
                if source(s) && e[s].open && closed(x) {
                    part_reached[part[x]].push(s);
                    feeds.push((part[x], feed(s)));
                }
            }
        }
        feeds.sort_unstable();
        feeds.dedup();
        let mut part_feeds = vec![0u32; n];
        for &(r, _) in &feeds {
            part_feeds[r] += 1;
        }
        for list in &mut part_reached {
            list.sort_unstable_by_key(|&j| rank[j]);
            list.dedup();
        }

        // Every source starts; an open element is entered and not left, unless it is a start.
        // The sources of a site with several start as one; the others alone.
        let mut sources: Vec<usize> = (0..n).filter(|&i| source(i)).collect();
        sources.sort_unstable_by_key(|&i| rank[i]);
        let mut at_site: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &s in &sources {
            if site[s] != NONE {
                at_site.entry(site[s]).or_default().push(s);
            }
        }
        let starts: Vec<Vec<usize>> = at_site.into_values().filter(|m| m.len() > 1).collect();
        let mut start = vec![NONE; n];
        for (k, members) in starts.iter().enumerate() {
            for &s in members {
                start[s] = k;
            }
        }
        let alone: Vec<usize> = sources.iter().copied().filter(|&s| start[s] == NONE).collect();
        let pieces = Pieces::build(net, &rank, adjacent);
        let graph = pieces.graph.as_deref().unwrap_or(adjacent);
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
        let fed_pieces = pieces
            .of
            .iter()
            .map(|(&line, pieces)| (line, pieces.iter().filter(|&&v| node_steps[v] != NONE).count()))
            .collect();
        let mut steps = node_steps[..n].to_vec();
        for (v, &s) in node_steps.iter().enumerate().skip(n) {
            let o = owner(v);
            steps[o] = steps[o].min(s);
        }

        let (idom, dominated) = dominators(nodes, &alone, &starts, graph, passes);
        let consumer = |v: usize| if v < n && e[v].role == Role::Consumer { weight(v) } else { 0 };
        let behind_count = counts(&idom, &dominated, consumer);
        // A source of a site with several carries what the site carries.
        let mut count: Vec<u64> =
            (0..n).map(|i| behind_count[if start[i] == NONE { i } else { nodes + start[i] }]).collect();
        // A cut line is lost as a whole: what it carries is read from the element graph, where it is one node. Its
        // pieces alone would miss what a ring feeds past each of them.
        let lines = pieces.graph.is_some().then(|| {
            let (idom, dominated) = dominators(n, &alone, &starts, adjacent, |v| source(v) || !e[v].open);
            let whole = counts(&idom, &dominated, consumer);
            for &line in pieces.of.keys() {
                count[line] = whole[line];
            }
            (idom, dominated)
        });
        Index {
            rank,
            part,
            part_feeds,
            part_consumers,
            part_reached,
            group,
            steps,
            pieces,
            fed_pieces,
            node_steps,
            parent,
            idom,
            dominated,
            behind_count,
            start,
            starts_at: nodes,
            count,
            lines,
            asked: OnceLock::new(),
        }
    }

    /// How many consumers, by weight, lose every source without `i`.
    pub(crate) fn behind_count(&self, i: usize) -> u64 {
        self.count[i]
    }

    pub(crate) fn graph<'a>(&'a self, net: &'a Network) -> &'a [Vec<usize>] {
        self.pieces.graph.as_deref().unwrap_or_else(|| net.adjacency())
    }

    pub(crate) fn owner(&self, v: usize) -> usize {
        self.pieces.owner(v)
    }

    pub(crate) fn end_node(&self, line: usize, last: bool) -> usize {
        self.pieces.end_node(line, last)
    }

    /// Breadth first from every piece of the start. Only endpoints may be open.
    pub(crate) fn between(&self, net: &Network, a: usize, b: usize) -> Option<Vec<usize>> {
        // Closed endpoints in different parts cannot meet, even on a split line.
        if self.part[a] != NONE && self.part[b] != NONE && self.part[a] != self.part[b] {
            return None;
        }
        let graph = self.graph(net);
        let mut parent = vec![NONE; graph.len()];
        let mut queue = VecDeque::from(self.nodes(a));
        for &v in &queue {
            parent[v] = v;
        }
        while let Some(v) = queue.pop_front() {
            for &w in &graph[v] {
                if parent[w] != NONE {
                    continue;
                }
                parent[w] = v;
                let id = self.owner(w);
                if id == b {
                    let mut path = vec![b];
                    let mut x = v;
                    loop {
                        path.push(self.owner(x));
                        if parent[x] == x {
                            break;
                        }
                        x = parent[x];
                    }
                    path.reverse();
                    return Some(path);
                }
                if !net.elements[id].open {
                    queue.push_back(w);
                }
            }
        }
        None
    }

    /// The nodes of an element: itself, and a cut line's further pieces.
    pub(crate) fn nodes(&self, i: usize) -> Vec<usize> {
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
        // A source of a site with several stands for its site.
        let node = |i: usize| if self.start[i] == NONE { i } else { self.starts_at + self.start[i] };
        let marked: std::collections::HashSet<usize> = set.iter().map(|&i| node(i)).collect();
        // Whether a strict dominator of each element visited is marked, remembered along the way.
        let mut covered: HashMap<usize, bool> = HashMap::new();
        let n = self.idom.len();
        let mut total = 0u64;
        for &d in &marked {
            if self.idom[d] == NONE {
                if d < net.elements.len() && consumer(&d) {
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
        for &y in &net.adjacency()[i] {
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

    // A partial outage does not take a line out of service. Count only previously fed pieces.
    pub(crate) fn lost(&self, i: usize) -> Vec<usize> {
        if self.pieces.of.is_empty() || self.pieces.of.contains_key(&i) {
            return self.behind(i);
        }
        let root = if self.start[i] != NONE { self.starts_at + self.start[i] } else { i };
        if self.idom[root] == NONE {
            return vec![];
        }
        let mut lost = Vec::new();
        let mut tally = HashMap::<usize, usize>::new();
        for v in subtree(&self.dominated, root) {
            if v >= self.starts_at {
                continue;
            }
            let owner = self.pieces.owner(v);
            if self.pieces.of.contains_key(&owner) {
                *tally.entry(owner).or_default() += 1;
            } else {
                lost.push(owner);
            }
        }
        for (line, count) in tally {
            if count == self.fed_pieces[&line] {
                lost.push(line);
            }
        }
        lost
    }

    /// Original element nodes in the dominator subtree, for consumer queries.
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
            _ if self.start[i] != NONE => subtree(&self.dominated, self.starts_at + self.start[i])
                .into_iter()
                .filter(|&v| v < n)
                .collect(),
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

    fn end_node(&self, line: usize, last: bool) -> usize {
        if last { self.of.get(&line).and_then(|v| v.last()).copied().unwrap_or(line) } else { line }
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
                        && !el.recorded_only
                        && !e[x].recorded_only
                        && !net.names_pair(l, x)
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
                // Match sides together. A Cartesian product would connect opposite ends.
                if let Some(contacts) = net.contacts_at(a, b) {
                    for (left, right) in contacts.sides() {
                        let u = pieces.end_node(a, left);
                        let v = pieces.end_node(b, right);
                        graph[u].push(v);
                        graph[v].push(u);
                    }
                    continue;
                }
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
///
/// Each group of `starts` (the sources of one site) is one node, `n + k` for the `k`th: every way into or out of
/// one of them goes through it, and its members hang on it alone. The root feeds it and each source `alone`. The tree
/// has `n + starts.len()` nodes; the root is the next number.
fn dominators(
    n: usize,
    alone: &[usize],
    starts: &[Vec<usize>],
    adjacent: &[Vec<usize>],
    passes: impl Fn(usize) -> bool,
) -> (Vec<usize>, Vec<Vec<usize>>) {
    let nodes = n + starts.len();
    let root = nodes;
    let first: Vec<usize> = alone.iter().copied().chain(n..nodes).collect();
    // With sites of sources: the graph with each site contracted, its members leaves below it. Built only then.
    let contracted: Option<Vec<Vec<usize>>> = (!starts.is_empty()).then(|| {
        let mut of = vec![NONE; n];
        for (k, members) in starts.iter().enumerate() {
            for &m in members {
                of[m] = n + k;
            }
        }
        let map = |w: usize| if of[w] == NONE { w } else { of[w] };
        let mut out: Vec<Vec<usize>> = vec![Vec::new(); nodes];
        for v in (0..n).filter(|&v| of[v] == NONE) {
            out[v] = adjacent[v].iter().map(|&w| map(w)).collect();
            out[v].sort_unstable();
            out[v].dedup();
        }
        for (k, members) in starts.iter().enumerate() {
            let mut list: Vec<usize> = members.clone();
            for &m in members {
                list.extend(adjacent[m].iter().map(|&w| map(w)).filter(|&w| w != n + k));
            }
            list[members.len()..].sort_unstable();
            list.dedup();
            out[n + k] = list;
        }
        out
    });
    let successors = |v: usize| -> &[usize] {
        if v == root {
            &first
        } else if v < n && !passes(v) {
            &[]
        } else if let Some(graph) = &contracted {
            &graph[v]
        } else {
            &adjacent[v]
        }
    };

    // Reverse postorder by an iterative depth-first search: networks are deeper than any stack.
    let mut order = vec![NONE; nodes + 1];
    let mut postorder: Vec<usize> = Vec::with_capacity(nodes + 1);
    let mut seen = vec![false; nodes + 1];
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

    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); nodes + 1];
    for v in 0..=nodes {
        for &w in successors(v) {
            predecessors[w].push(v);
        }
    }

    let mut idom = vec![NONE; nodes + 1];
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

    let mut dominated = vec![Vec::new(); nodes];
    for v in 0..nodes {
        if idom[v] != NONE && idom[v] != root {
            dominated[idom[v]].push(v);
        }
    }
    idom.truncate(nodes);
    (idom, dominated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Coord, Element, Reach};

    #[test]
    fn a_source_at_a_site_carries_its_site_in_behind_any() {
        let mut net = Network::new();
        net.add(Element::point("A", Role::Source, "source", Coord::new(0.0, 0.0))).unwrap();
        net.add(Element::point("B", Role::Source, "source", Coord::new(0.005, 0.0))).unwrap();
        net.add(Element::line("C", "cable", vec![Coord::new(0.0, 0.0), Coord::new(10.0, 0.0)])).unwrap();
        net.add(Element::point("H", Role::Consumer, "house", Coord::new(10.0, 0.0))).unwrap();
        net.set_reach(Reach::new().sites(0.01));
        let (a, b) = (net.index_of("A").unwrap(), net.index_of("B").unwrap());
        let ix = net.index();
        assert_eq!(ix.behind_count(a), 1);
        assert_eq!(ix.behind_any(&net, &[a]), 1);
        assert_eq!(ix.behind_any(&net, &[a, b]), 1, "one site, counted once");
    }

    /// Brute force: `w` is behind `blocked` when `w` is reached from the sources, and not once all of `blocked` are.
    fn behind_brute(
        n: usize,
        sources: &[usize],
        adjacent: &[Vec<usize>],
        open: &[bool],
        blocked: &[usize],
    ) -> Vec<usize> {
        let reach = |blocked: &[usize]| {
            let mut seen = vec![false; n];
            let mut todo: Vec<usize> = sources.iter().copied().filter(|s| !blocked.contains(s)).collect();
            for &s in &todo {
                seen[s] = true;
            }
            while let Some(x) = todo.pop() {
                if open[x] && !sources.contains(&x) {
                    continue;
                }
                for &y in &adjacent[x] {
                    if !seen[y] && !blocked.contains(&y) {
                        seen[y] = true;
                        todo.push(y);
                    }
                }
            }
            seen
        };
        let (with, without) = (reach(&[]), reach(blocked));
        (0..n).filter(|&w| with[w] && !without[w]).collect()
    }

    #[test]
    fn dominators_match_brute_force() {
        // Small pseudo-random graphs with rings, open elements, several sources, and sources grouped into sites.
        let mut seed = 7u64;
        let mut next = |m: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % m
        };
        for round in 0..600 {
            let n = 2 + next(12);
            let mut adjacent = vec![Vec::new(); n];
            for _ in 0..next(2 * n) {
                let (a, b) = (next(n), next(n));
                if a != b && !adjacent[a].contains(&b) {
                    adjacent[a].push(b);
                    adjacent[b].push(a);
                }
            }
            let sources: Vec<usize> = (0..n).filter(|_| next(3) == 0).collect();
            let open: Vec<bool> = (0..n).map(|_| next(5) == 0).collect();
            // Every other round, the sources in pairs of a site each.
            let starts: Vec<Vec<usize>> = if round % 2 == 0 {
                Vec::new()
            } else {
                sources.chunks(2).filter(|c| c.len() == 2).map(<[usize]>::to_vec).collect()
            };
            let alone: Vec<usize> =
                sources.iter().copied().filter(|s| !starts.iter().flatten().any(|x| x == s)).collect();
            let passes = |v: usize| sources.contains(&v) || !open[v];
            let (idom, dominated) = dominators(n, &alone, &starts, &adjacent, passes);
            assert_eq!(idom.len(), n + starts.len());
            for v in 0..idom.len() {
                // A site's source hangs on its site alone and stands for it.
                if let Some(k) = starts.iter().position(|m| m.contains(&v)) {
                    assert_eq!(idom[v], n + k);
                    continue;
                }
                let mut got = Vec::new();
                if idom[v] != NONE {
                    let mut todo = vec![v];
                    while let Some(x) = todo.pop() {
                        if x < n {
                            got.push(x);
                        }
                        todo.extend_from_slice(&dominated[x]);
                    }
                }
                got.sort_unstable();
                // A site's sources are lost with it by definition; what it dominates is everything else.
                let blocked = if v < n { vec![v] } else { starts[v - n].clone() };
                let mut want = behind_brute(n, &sources, &adjacent, &open, &blocked);
                if v >= n {
                    got.retain(|x| !blocked.contains(x));
                    want.retain(|x| !blocked.contains(x));
                }
                assert_eq!(got, want, "{adjacent:?} {sources:?} {starts:?} {open:?} {v}");
            }
        }
    }
}
