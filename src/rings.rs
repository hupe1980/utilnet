//! Fundamental cycles of the closed tracing graph, including unfed parts.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::index::NONE;
use crate::{Network, Role};

/// A closed route. The last element joins the first.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Loop<'a> {
    /// Traversal order from the smallest id, without repeating the start at the end.
    /// A line can appear again on the other side of a point it passes through.
    pub elements: Vec<&'a str>,
}

impl Network {
    /// A deterministic cycle basis, ordered by element ids. Each independent return path
    /// contributes one witness. A mesh can have many more routes than witnesses.
    ///
    /// Open elements are excluded. Line ends all joined to one another count as
    /// one joint. Two lines touching at both distinct ends form a two-element ring,
    /// even though [Self::connections] exports a pair only once.
    pub fn loops(&self) -> Vec<Loop<'_>> {
        self.cycle_basis(false)
    }

    /// Open elements with two sides still joined by a closed route, even through a single parallel line.
    /// Lines touching the same end count as one side. With more than two sides the
    /// bypass can be partial.
    /// Works without a source. Results are in id order.
    pub fn bypassed_open_points(&self) -> Vec<&str> {
        let mut open = self.elements.iter().enumerate().filter(|(_, el)| el.open).peekable();
        if open.peek().is_none() {
            return Vec::new();
        }
        let ix = self.index();
        let mut seen = vec![(NONE, None); self.elements.len()];
        let mut out = Vec::new();
        for (i, element) in open {
            for &j in &self.adjacency()[i] {
                let part = ix.part[j];
                if part != NONE {
                    // Several lines on the same end represent only one side.
                    let contacts = self.contacts_at(i, j);
                    let end = contacts.map(|c| c.first.0);
                    if contacts.is_some_and(|c| c.both)
                        || (seen[part].0 == i && (end.is_none() || seen[part].1 != end))
                    {
                        out.push(element.id.as_str());
                        break;
                    }
                    seen[part] = (i, end);
                }
            }
        }
        out.sort_unstable();
        out
    }

    pub(crate) fn multi_source_loops(&self) -> Vec<Loop<'_>> {
        if self.index().part_feeds.iter().any(|&count| count > 1) {
            self.cycle_basis(true)
        } else {
            Vec::new()
        }
    }

    fn cycle_basis(&self, multi_source: bool) -> Vec<Loop<'_>> {
        let ix = self.index();
        let pieces = ix.graph(self);
        let include = |v: usize| {
            let part = ix.part[ix.owner(v)];
            part != NONE && (!multi_source || ix.part_feeds[part] > 1)
        };
        let key = |v: usize| (ix.rank[ix.owner(v)], v);
        let mut roots: Vec<_> = (0..pieces.len()).filter(|&v| include(v)).collect();
        roots.sort_unstable_by_key(|&v| key(v));
        let graph = self.with_joints(pieces, &roots);
        let mut parent = vec![NONE; graph.len()];
        let mut depth = vec![0; graph.len()];
        let mut queue = VecDeque::new();
        let mut out = Vec::new();

        // Each non-tree edge closes exactly one path in a breadth-first forest.
        // Climb only to the common ancestor, including in very deep networks.
        for root in roots {
            if parent[root] != NONE {
                continue;
            }
            parent[root] = root;
            queue.push_back(root);
            while let Some(v) = queue.pop_front() {
                for &w in &graph[v] {
                    if w < pieces.len() && !include(w) {
                        continue;
                    }
                    if parent[w] == NONE {
                        parent[w] = v;
                        depth[w] = depth[v] + 1;
                        queue.push_back(w);
                    } else if v < w && parent[v] != w && parent[w] != v {
                        let mut path = tree_path(v, w, &parent, &depth);
                        path.retain(|&x| x < pieces.len());
                        if multi_source && !self.two_feeds(&path) {
                            continue;
                        }
                        // A piece has a unique key even if its owner occurs more than once.
                        let first = (0..path.len()).min_by_key(|&i| key(path[i])).unwrap();
                        path.rotate_left(first);
                        if key(path[1]) > key(path[path.len() - 1]) {
                            path[1..].reverse();
                        }
                        let elements = path.iter().map(|&x| self.elements[ix.owner(x)].id.as_str()).collect();
                        out.push(Loop { elements });
                    }
                }
            }
        }
        out.sort_unstable_by(|a, b| a.elements.cmp(&b.elements));
        out
    }

    fn two_feeds(&self, path: &[usize]) -> bool {
        let ix = self.index();
        let sites = &self.inference().site;
        let mut first = None;
        for i in path.iter().map(|&v| ix.owner(v)).filter(|&i| self.elements[i].role == Role::Source) {
            let feed = if sites[i] == NONE { (false, i) } else { (true, sites[i]) };
            if *first.get_or_insert(feed) != feed {
                return true;
            }
        }
        false
    }

    // Three cables meeting at one joint yield three pairwise connections. Traversing
    // that triangle would report a false ring. Insert a virtual junction only when the
    // entire group mutually touches at the same ends. A separated pair stays separate.
    fn with_joints<'a>(&self, pieces: &'a [Vec<usize>], roots: &[usize]) -> Cow<'a, [Vec<usize>]> {
        let ix = self.index();
        let mut ends = HashMap::<(usize, bool), Vec<(usize, bool)>>::new();
        for &v in roots {
            let a = ix.owner(v);
            if self.elements[a].role != Role::Line {
                continue;
            }
            for &w in &pieces[v] {
                let b = ix.owner(w);
                if ix.rank[a] >= ix.rank[b] || self.elements[b].open {
                    continue;
                }
                let Some(contacts) = self.contacts_at(a, b) else { continue };
                for (i, j) in contacts.sides() {
                    if ix.end_node(a, i) == v && ix.end_node(b, j) == w {
                        ends.entry((v, i)).or_insert_with(|| vec![(v, i)]).push((w, j));
                        ends.entry((w, j)).or_insert_with(|| vec![(w, j)]).push((v, i));
                    }
                }
            }
        }
        let mut graph = Cow::Borrowed(pieces);
        if ends.is_empty() {
            return graph;
        }
        for group in ends.values_mut() {
            group.sort_unstable_by_key(|&(v, _)| ix.rank[ix.owner(v)]);
        }
        for &v in roots {
            for end in [(v, false), (v, true)] {
                let Some(group) = ends.get(&end) else { continue };
                // Only the lowest-ranked member verifies the entire clique. Recorded
                // joints can be far larger than the drawing's candidate limit.
                if group.len() >= 3 && group[0] == end && group.iter().all(|e| ends[e] == *group) {
                    let group = ends.remove(&end).unwrap();
                    for peer in &group[1..] {
                        ends.remove(peer);
                    }
                    insert_joint(graph.to_mut(), group.into_iter().map(|(x, _)| x).collect());
                    continue;
                }
                // A pair sharing two joints needs two distinct edges. Subdivide
                // each contact so it survives even if the other is a shared joint.
                for &(w, _) in group {
                    let (a, b) = (ix.owner(v), ix.owner(w));
                    if ix.rank[a] < ix.rank[b] && self.contacts_at(a, b).is_some_and(|c| c.both) {
                        insert_joint(graph.to_mut(), vec![v, w]);
                    }
                }
            }
        }
        graph
    }
}

fn insert_joint(graph: &mut Vec<Vec<usize>>, members: Vec<usize>) {
    let joint = graph.len();
    let large = (members.len() > crate::CANDIDATES).then(|| members.iter().copied().collect::<HashSet<_>>());
    for &x in &members {
        graph[x].retain(|y| !large.as_ref().map_or_else(|| members.contains(y), |set| set.contains(y)));
        graph[x].push(joint);
    }
    graph.push(members);
}

fn tree_path(mut a: usize, mut b: usize, parent: &[usize], depth: &[usize]) -> Vec<usize> {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    while a != b {
        if depth[a] >= depth[b] {
            left.push(a);
            a = parent[a];
        } else {
            right.push(b);
            b = parent[b];
        }
    }
    left.push(a);
    left.extend(right.into_iter().rev());
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Coord, Element, Reach};

    fn point(id: &str, x: f64) -> Element {
        Element::point(id, Role::Device, "joint", Coord::new(x, 0.0))
    }

    #[test]
    fn one_joint_is_not_a_ring_or_a_spare_leg_of_one() {
        let mut net = Network::new();
        let joint = Coord::new(0.0, 0.0);
        let b = Coord::new(10.0, 0.0);
        let c = Coord::new(0.0, 10.0);
        for (id, end) in [("A", Coord::new(-1.0, 0.0)), ("B", b), ("C", c)] {
            net.add(Element::line(id, "line", vec![joint, end])).unwrap();
        }
        assert_eq!(net.connection_count(), 3);
        assert!(net.loops().is_empty());
        net.add(Element::line("D", "line", vec![b, c])).unwrap();
        assert_eq!(net.loops(), [Loop { elements: vec!["B", "C", "D"] }]);
        net.set_open("D", true).unwrap();
        assert!(net.loops().is_empty());
        assert_eq!(net.bypassed_open_points(), ["D"]);
        net.set_open("B", true).unwrap();
        assert!(net.bypassed_open_points().is_empty());
    }

    #[test]
    fn a_loop_follows_the_pieces_of_a_line() {
        let mut net = Network::new();
        net.add(point("A", 0.0)).unwrap();
        net.add(point("B", 50.0)).unwrap();
        net.add(point("C", 100.0)).unwrap();
        net.add(Element::line("L", "line", vec![Coord::new(0.0, 0.0), Coord::new(100.0, 0.0)])).unwrap();
        net.link("A", "C").unwrap();
        net.set_reach(Reach::new().through("joint"));
        assert_eq!(net.loops(), [Loop { elements: vec!["A", "C", "L", "B", "L"] }]);
        net.set_open("A", true).unwrap();
        assert!(net.loops().is_empty());
        assert_eq!(net.bypassed_open_points(), ["A"]);
    }

    #[test]
    fn a_mesh_has_one_witness_per_non_tree_edge_regardless_of_import_order() {
        let build = |ids: [&str; 4]| {
            let mut net = Network::new();
            for id in ids {
                net.add(point(id, 0.0)).unwrap();
            }
            for (i, id) in ids.iter().enumerate() {
                for other in &ids[..i] {
                    net.link(id, other).unwrap();
                }
            }
            net
        };
        let mut net = build(["A", "B", "C", "D"]);
        assert_eq!(net.loops().len(), 3);
        assert_eq!(net.loops(), build(["D", "C", "B", "A"]).loops());
        net.set_open("A", true).unwrap();
        net.set_open("D", true).unwrap();
        assert_eq!(net.bypassed_open_points(), ["A", "D"]);
        net.separate("B", "C").unwrap();
        assert!(net.bypassed_open_points().is_empty());
    }

    #[test]
    fn every_four_point_graph_has_a_basis_of_its_even_edge_sets() {
        // Exhaust the cycle space directly, independent of any spanning tree.
        let ids = ["A", "B", "C", "D"];
        let edges = [("A", "B"), ("A", "C"), ("A", "D"), ("B", "C"), ("B", "D"), ("C", "D")];
        for mask in 0..64 {
            let mut net = Network::new();
            for id in ids {
                net.add(point(id, 0.0)).unwrap();
            }
            for (i, &(a, b)) in edges.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    net.link(a, b).unwrap();
                }
            }
            let mut sums = vec![0];
            for ring in net.loops() {
                let mut bits = 0;
                let mut prev = *ring.elements.last().unwrap();
                for id in ring.elements {
                    let edge = (prev.min(id), prev.max(id));
                    bits |= 1 << edges.iter().position(|&pair| pair == edge).unwrap();
                    prev = id;
                }
                for i in 0..sums.len() {
                    sums.push(sums[i] ^ bits);
                }
            }
            sums.sort_unstable();
            let even: Vec<_> = (0..64)
                .filter(|sub| sub & mask == *sub)
                .filter(|sub| {
                    ids.iter().all(|id| {
                        edges
                            .iter()
                            .enumerate()
                            .filter(|(i, (a, b))| sub & (1 << i) != 0 && (a == id || b == id))
                            .count()
                            % 2
                            == 0
                    })
                })
                .collect();
            assert_eq!(sums, even, "graph {mask:06b}");
        }
    }

    #[test]
    fn sources_at_one_site_count_as_one() {
        let mut net = Network::new();
        for id in ["A", "B", "C"] {
            net.add(Element::point(id, Role::Source, "station", Coord::new(0.0, 0.0))).unwrap();
        }
        for (a, b) in [("A", "B"), ("B", "C"), ("C", "A")] {
            net.link(a, b).unwrap();
        }
        assert_eq!(net.multi_source_loops().len(), 1);
        net.set_reach(Reach::new().sites(0.01));
        assert_eq!(net.loops().len(), 1);
        assert!(net.multi_source_loops().is_empty());
    }
}
