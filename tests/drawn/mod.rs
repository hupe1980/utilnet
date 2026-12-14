//! Invented networks from a seed, and plain searches to check the crate's answers against.
//!
//! The oracle reads only the public API and follows the guide's words: open points are reached and not passed, an
//! open element is fed from both sides, a closed point of a kind lines pass through cuts the line it lies on, the
//! sources of one site are one feed. It shares no code with the crate.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use utilnet::{Basis, Coord, Element, Network, Reach, Role, Shape};

/// A 64-bit linear congruential generator, as `tests/order.rs` shuffles.
pub struct Lcg(u64);

impl Lcg {
    pub fn new(seed: u64) -> Lcg {
        Lcg(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// What a generated network plants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Plant {
    Street,
    Ring,
    OpenPoint,
    Site,
    Crowd,
    Closure,
    SwitchOnCable,
    Stacked,
    NearMiss,
    Recorded,
    Separation,
    Weights,
    Container,
    OpenSource,
    Separators,
    Bridge,
}

pub const PLANTS: [Plant; 16] = [
    Plant::Street,
    Plant::Ring,
    Plant::OpenPoint,
    Plant::Site,
    Plant::Crowd,
    Plant::Closure,
    Plant::SwitchOnCable,
    Plant::Stacked,
    Plant::NearMiss,
    Plant::Recorded,
    Plant::Separation,
    Plant::Weights,
    Plant::Container,
    Plant::OpenSource,
    Plant::Separators,
    Plant::Bridge,
];

/// An invented network as data, so that it can be built in any order.
#[derive(Clone, Debug)]
pub struct Generated {
    pub elements: Vec<Element>,
    /// Recorded links, with who recorded them.
    pub links: Vec<(String, String, Option<String>)>,
    pub apart: Vec<(String, String)>,
    pub places: Vec<(String, String)>,
    pub reach: Reach,
    /// Other reaches, for what must hold under any.
    pub reaches: Vec<Reach>,
    pub plants: BTreeSet<Plant>,
}

/// The kinds lines pass through under [`reach`].
pub const PASSES: [&str; 2] = ["closure", "switch"];

/// The reach every generated network is checked under.
pub fn reach() -> Reach {
    Reach::new()
        .object("station", 2.0)
        .object("cabinet", 1.0)
        .sites(0.01)
        .through("closure")
        .through("switch")
}

struct Draw {
    rng: Lcg,
    g: Generated,
    next: usize,
    /// Closed cabinets other plants may bridge to.
    anchors: Vec<(String, Coord)>,
    weights: bool,
    separators: bool,
}

fn c(x: f64, y: f64) -> Coord {
    Coord::new(x, y)
}

impl Draw {
    fn id(&mut self, prefix: &str) -> String {
        self.next += 1;
        if self.separators { format!("{prefix}:{}+x", self.next) } else { format!("{prefix}{}", self.next) }
    }
    fn point(&mut self, prefix: &str, role: Role, kind: &str, at: Coord) -> String {
        let id = self.id(prefix);
        let mut e = Element::point(id.clone(), role, kind, at);
        if role == Role::Consumer && self.weights {
            e = e.with_weight(*self.rng.pick(&[0, 1, 7, u32::MAX]));
        }
        self.g.elements.push(e);
        id
    }
    fn line(&mut self, kind: &str, points: Vec<Coord>) -> String {
        let id = self.id("L");
        self.g.elements.push(Element::line(id.clone(), kind, points));
        id
    }
    fn houses(&mut self, from: Coord, k: usize) {
        for h in 0..k {
            let at = c(from.x + 5.0 * h as f64, from.y + 15.0);
            self.line("service", vec![from, at]);
            self.point("H", Role::Consumer, "house", at);
        }
    }

    fn plant(&mut self, plant: Plant, o: Coord) {
        self.g.plants.insert(plant);
        match plant {
            Plant::Street => {
                let gap = *self.rng.pick(&[0.0, 1.5, 2.0]);
                self.point("S", Role::Source, "station", o);
                let k = c(o.x + 50.0, o.y);
                self.line("cable", vec![c(o.x + gap, o.y), k]);
                let id = self.point("K", Role::Device, "cabinet", k);
                self.anchors.push((id, k));
                let n = 1 + self.rng.below(3);
                self.houses(k, n);
            }
            Plant::Ring | Plant::OpenPoint => {
                let (a, b, x) = (c(o.x + 30.0, o.y), c(o.x + 70.0, o.y), c(o.x + 50.0, o.y - 20.0));
                self.point("S", Role::Source, "station", o);
                self.line("cable", vec![o, a]);
                let ida = self.point("K", Role::Device, "cabinet", a);
                let idb = self.point("K", Role::Device, "cabinet", b);
                self.line("cable", vec![a, c(o.x + 50.0, o.y + 20.0), b]);
                self.line("cable", vec![a, x]);
                self.line("cable", vec![x, b]);
                let sw = self.point("X", Role::Device, "fuse", x);
                if plant == Plant::OpenPoint {
                    let i = self.g.elements.iter().position(|e| e.id == sw).unwrap();
                    self.g.elements[i] = self.g.elements[i].clone().with_open(true);
                }
                self.anchors.push((ida, a));
                self.anchors.push((idb, b));
                self.houses(b, 2);
            }
            Plant::Site | Plant::Crowd => {
                let n = if plant == Plant::Crowd { 9 } else { 2 + self.rng.below(7) };
                for k in 0..n {
                    self.point("S", Role::Source, "transfer", c(o.x + 0.001 * k as f64, o.y));
                }
                self.line("cable", vec![o, c(o.x + 30.0, o.y)]);
                self.point("H", Role::Consumer, "house", c(o.x + 30.0, o.y));
            }
            Plant::Closure | Plant::SwitchOnCable => {
                let kind = if plant == Plant::Closure { "closure" } else { "switch" };
                self.point("S", Role::Source, "station", o);
                let end = c(o.x + 100.0, o.y);
                self.line("cable", vec![o, end]);
                self.point("H", Role::Consumer, "house", end);
                for at in [40.0, 70.0].into_iter().take(1 + self.rng.below(2)) {
                    let p = c(o.x + at, o.y);
                    let j = self.point("J", Role::Device, kind, p);
                    if plant == Plant::SwitchOnCable && self.rng.chance(50) {
                        let i = self.g.elements.iter().position(|e| e.id == j).unwrap();
                        self.g.elements[i] = self.g.elements[i].clone().with_open(true);
                    }
                    self.houses(p, 1);
                }
            }
            Plant::Stacked => {
                self.point("S", Role::Source, "station", o);
                let k = c(o.x + 40.0, o.y);
                self.line("cable", vec![o, k]);
                self.point("K", Role::Device, "cabinet", k);
                self.point("K", Role::Device, "cabinet", k);
                self.houses(k, 1);
            }
            Plant::NearMiss => {
                let gap = *self.rng.pick(&[1.0, 1.0005]);
                self.point("S", Role::Source, "station", o);
                let k = c(o.x + 40.0, o.y);
                self.line("cable", vec![o, c(k.x - gap, k.y)]);
                self.point("K", Role::Device, "cabinet", k);
                self.houses(k, 1);
            }
            Plant::Recorded => {
                self.point("S", Role::Source, "station", o);
                let l = self.line("cable", vec![o, c(o.x + 30.0, o.y)]);
                let d = c(o.x + 40.0, o.y);
                let k = self.point("K", Role::Device, "cabinet", d);
                let by = self.rng.chance(50).then(|| "export".to_string());
                self.g.links.push((l, k, by));
                self.houses(d, 1);
            }
            Plant::Separation => {
                self.point("S", Role::Source, "station", o);
                let a = self.line("cable", vec![o, c(o.x + 30.0, o.y)]);
                let b = self.line("cable", vec![c(o.x + 30.0, o.y), c(o.x + 60.0, o.y)]);
                self.point("H", Role::Consumer, "house", c(o.x + 60.0, o.y));
                self.g.apart.push((a, b));
            }
            Plant::Container => {
                self.point("S", Role::Source, "station", o);
                let l = self.line("cable", vec![o, c(o.x + 30.0, o.y)]);
                self.point("H", Role::Consumer, "house", c(o.x + 30.0, o.y));
                let t = self.id("T");
                let trench =
                    vec![c(o.x - 1.0, o.y - 1.0), c(o.x + 31.0, o.y - 1.0), c(o.x + 31.0, o.y + 1.0)];
                self.g.elements.push(Element::container(t.clone(), "trench", trench));
                self.g.places.push((l, t));
            }
            Plant::OpenSource => {
                let s = self.point("S", Role::Source, "transfer", o);
                let i = self.g.elements.iter().position(|e| e.id == s).unwrap();
                self.g.elements[i] = self.g.elements[i].clone().with_open(true);
                let k = c(o.x + 30.0, o.y);
                self.line("cable", vec![o, k]);
                let id = self.point("K", Role::Device, "cabinet", k);
                self.anchors.push((id, k));
                self.houses(k, 1);
            }
            Plant::Weights | Plant::Separators | Plant::Bridge => {}
        }
    }
}

/// The network of one seed: the same on every machine.
pub fn generate(seed: u64) -> Generated {
    let mut rng = Lcg::new(seed);
    let weights = rng.chance(30);
    let separators = rng.chance(15);
    let g = Generated {
        elements: Vec::new(),
        links: Vec::new(),
        apart: Vec::new(),
        places: Vec::new(),
        reach: reach(),
        reaches: vec![
            Reach::new(),
            reach().lines(0.5),
            Reach::new().object("cabinet", 5.0).object("house", 1.0).object("transfer", 2.0).sites(0.5),
        ],
        plants: BTreeSet::new(),
    };
    let mut d = Draw { rng, g, next: 0, anchors: Vec::new(), weights, separators };
    if weights {
        d.g.plants.insert(Plant::Weights);
    }
    if separators {
        d.g.plants.insert(Plant::Separators);
    }
    let shapes = [
        Plant::Street,
        Plant::Ring,
        Plant::OpenPoint,
        Plant::Site,
        Plant::Crowd,
        Plant::Closure,
        Plant::SwitchOnCable,
        Plant::Stacked,
        Plant::NearMiss,
        Plant::Recorded,
        Plant::Separation,
        Plant::Container,
        Plant::OpenSource,
    ];
    let count = 2 + d.rng.below(4);
    for slot in 0..count {
        let plant = *d.rng.pick(&shapes);
        // Plants sit in rows 200 m apart; a bridge may join two of them.
        let o = c(200.0 * slot as f64, 300.0 * d.rng.below(2) as f64);
        d.plant(plant, o);
    }
    if d.anchors.len() >= 2 && d.rng.chance(50) {
        let a = d.rng.below(d.anchors.len());
        let b = (a + 1 + d.rng.below(d.anchors.len() - 1)) % d.anchors.len();
        let (pa, pb) = (d.anchors[a].1, d.anchors[b].1);
        d.line("cable", vec![pa, c(pa.x, pa.y - 60.0), pb]);
        d.g.plants.insert(Plant::Bridge);
    }
    d.g
}

/// Builds a generated network, its elements in the given order, the answers in reverse when the order is reversed.
pub fn build(g: &Generated, order: &[usize]) -> Network {
    let mut net = Network::new();
    let reach_first = order.first().is_some_and(|k| k % 2 == 0);
    if reach_first {
        net.set_reach(g.reach.clone());
    }
    for &k in order {
        net.add(g.elements[k].clone()).unwrap();
    }
    let flip = order.first() > order.last();
    let mut links = g.links.clone();
    let mut apart = g.apart.clone();
    let mut places = g.places.clone();
    if flip {
        links.reverse();
        apart.reverse();
        places.reverse();
    }
    for (a, b, by) in links {
        match by {
            Some(by) => net.link_by(&b, &a, by).unwrap(),
            None => net.link(&a, &b).unwrap(),
        }
    }
    for (a, b) in apart {
        net.separate(&b, &a).unwrap();
    }
    for (inner, outer) in places {
        net.place(&inner, &outer).unwrap();
    }
    if !reach_first {
        net.set_reach(g.reach.clone());
    }
    net
}

/// Everything a caller can read, as text: equal text, equal answers.
pub fn answers(net: &Network) -> String {
    let mut out = format!(
        "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n",
        net.connections(),
        net.check(),
        net.feeders(),
        net.sites(),
        net.separations(),
        net.survey(3.0)
    );
    let mut ids: Vec<&str> = net.elements().map(|e| e.id.as_str()).collect();
    ids.sort();
    for id in ids {
        out += &format!(
            "{id}: {:?} {:?} {:?} {:?} {:?} {}\n",
            net.neighbours(id).unwrap(),
            net.sources_of(id).unwrap(),
            net.path_to_source(id).unwrap(),
            net.consumers_behind(id).unwrap(),
            net.within(id).unwrap(),
            net.count_behind(id).unwrap(),
        );
    }
    out
}

/// The same state built afresh, elements in reverse: data, reach, recorded links, separations, placements, accepted
/// questions.
pub fn fresh(net: &Network) -> Network {
    let mut again = Network::new();
    let mut elements: Vec<Element> = net.elements().cloned().collect();
    elements.reverse();
    for e in elements {
        again.add(e).unwrap();
    }
    again.set_reach(net.reach().clone());
    for link in net.connections() {
        if let Basis::Recorded { by } = link.basis {
            match by {
                Some(by) => again.link_by(&link.b, &link.a, by).unwrap(),
                None => again.link(&link.b, &link.a).unwrap(),
            }
        }
    }
    for (a, b) in net.separations() {
        again.separate(a, b).unwrap();
    }
    for e in net.elements() {
        for outer in net.within(&e.id).unwrap() {
            again.place(&e.id, outer).unwrap();
        }
    }
    for id in net.accepted() {
        // An acceptance whose question is gone cannot be replayed, and changes no answer.
        let _ = again.accept(id);
    }
    again
}

// The oracle.

fn along(p: Coord, line: &[Coord]) -> f64 {
    let (mut best, mut at, mut walked) = (f64::INFINITY, 0.0, 0.0);
    for w in line.windows(2) {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0.0 {
            0.0
        } else {
            (((p.x - w[0].x) * dx + (p.y - w[0].y) * dy) / len2).clamp(0.0, 1.0)
        };
        let q = Coord::new(w[0].x + t * dx, w[0].y + t * dy);
        if p.distance(q) < best {
            best = p.distance(q);
            at = walked + t * len2.sqrt();
        }
        walked += len2.sqrt();
    }
    at
}

/// The network as a plain graph: one node per element, a line cut at its closed points of a passed-through kind into
/// one node per piece.
pub struct Graph {
    pub ids: Vec<String>,
    /// The element of each node.
    pub owner: Vec<usize>,
    pub nodes_of: Vec<Vec<usize>>,
    pub edges: Vec<BTreeSet<usize>>,
    pub open: Vec<bool>,
    pub role: Vec<Role>,
    pub weight: Vec<u64>,
    /// Per element, the other sources of its site when it is a source at a site of several sources.
    pub site: Vec<Vec<usize>>,
}

impl Graph {
    /// The graph of a network whose reach lets lines pass through the kinds `passes`.
    pub fn of(net: &Network, passes: &[&str]) -> Graph {
        let mut els: Vec<&Element> = net.elements().collect();
        els.sort_by(|a, b| a.id.cmp(&b.id));
        let n = els.len();
        let index: BTreeMap<&str, usize> = els.iter().enumerate().map(|(i, e)| (e.id.as_str(), i)).collect();
        let connections = net.connections();

        // Cuts per line: closed points of a passed-through kind joined to it, away from its ends.
        let mut cuts: BTreeMap<usize, Vec<(f64, usize)>> = BTreeMap::new();
        for conn in &connections {
            for (l, x) in [(&conn.a, &conn.b), (&conn.b, &conn.a)] {
                let (l, x) = (index[l.as_str()], index[x.as_str()]);
                let (Shape::Line(line), Shape::Point(p)) = (&els[l].shape, &els[x].shape) else { continue };
                if els[l].role != Role::Line || els[x].open || !passes.contains(&els[x].kind.as_str()) {
                    continue;
                }
                let (s, t) = (line[0], line[line.len() - 1]);
                if p.distance(s) > 0.001 && p.distance(t) > 0.001 {
                    cuts.entry(l).or_default().push((along(*p, line), x));
                }
            }
        }
        let mut owner: Vec<usize> = (0..n).collect();
        let mut nodes_of: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
        for (&l, list) in &mut cuts {
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for _ in 0..list.len() {
                nodes_of[l].push(owner.len());
                owner.push(l);
            }
        }
        // The nodes of `l` that `x` meets.
        let attach = |l: usize, x: usize| -> Vec<usize> {
            let Some(list) = cuts.get(&l) else { return vec![l] };
            if let Some(k) = list.iter().position(|&(_, y)| y == x) {
                return vec![nodes_of[l][k], nodes_of[l][k + 1]];
            }
            let Shape::Line(line) = &els[l].shape else { unreachable!() };
            let m = match &els[x].shape {
                Shape::Point(p) => along(*p, line),
                Shape::Line(other) => {
                    let (a, b) = (other[0], other[other.len() - 1]);
                    let (da, db) = (along(a, line), along(b, line));
                    let near = |q: Coord, m: f64| {
                        let mut walked = 0.0;
                        for w in line.windows(2) {
                            let len = w[0].distance(w[1]);
                            if walked + len >= m {
                                let t = if len == 0.0 { 0.0 } else { (m - walked) / len };
                                let at = Coord::new(
                                    w[0].x + t * (w[1].x - w[0].x),
                                    w[0].y + t * (w[1].y - w[0].y),
                                );
                                return q.distance(at);
                            }
                            walked += len;
                        }
                        q.distance(line[line.len() - 1])
                    };
                    if near(a, da) <= near(b, db) { da } else { db }
                }
            };
            vec![nodes_of[l][list.iter().take_while(|&&(c, _)| c < m).count()]]
        };
        let mut edges = vec![BTreeSet::new(); owner.len()];
        for conn in &connections {
            let (a, b) = (index[conn.a.as_str()], index[conn.b.as_str()]);
            for u in attach(a, b) {
                for v in attach(b, a) {
                    edges[u].insert(v);
                    edges[v].insert(u);
                }
            }
        }
        let mut site = vec![Vec::new(); n];
        for members in net.sites() {
            let sources: Vec<usize> =
                members.iter().map(|m| index[*m]).filter(|&i| els[i].role == Role::Source).collect();
            if sources.len() > 1 {
                for &s in &sources {
                    site[s] = sources.clone();
                }
            }
        }
        Graph {
            ids: els.iter().map(|e| e.id.clone()).collect(),
            owner,
            nodes_of,
            edges,
            open: els.iter().map(|e| e.open).collect(),
            role: els.iter().map(|e| e.role).collect(),
            weight: els.iter().map(|e| u64::from(e.weight)).collect(),
            site,
        }
    }

    fn element(&self, id: &str) -> usize {
        self.ids.iter().position(|x| x == id).unwrap()
    }

    /// The nodes a source reaches without the elements `removed`: an open element is entered and not left.
    fn reach(&self, source: usize, removed: &[usize]) -> Vec<bool> {
        let mut seen = vec![false; self.owner.len()];
        if removed.contains(&source) {
            return seen;
        }
        let mut queue: VecDeque<usize> = self.nodes_of[source].iter().copied().collect();
        for &v in &queue {
            seen[v] = true;
        }
        while let Some(v) = queue.pop_front() {
            let o = self.owner[v];
            if o != source && self.open[o] {
                continue;
            }
            for &w in &self.edges[v] {
                if !seen[w] && !removed.contains(&self.owner[w]) {
                    seen[w] = true;
                    queue.push_back(w);
                }
            }
        }
        seen
    }

    fn sources(&self) -> Vec<usize> {
        (0..self.ids.len()).filter(|&i| self.role[i] == Role::Source).collect()
    }

    /// Per element, whether any source reaches one of its nodes, without `removed`.
    fn fed(&self, removed: &[usize]) -> Vec<bool> {
        let mut fed = vec![false; self.ids.len()];
        for s in self.sources() {
            for (v, seen) in self.reach(s, removed).into_iter().enumerate() {
                if seen {
                    fed[self.owner[v]] = true;
                }
            }
        }
        fed
    }

    /// The sources that reach an element, by id.
    pub fn sources_of(&self, id: &str) -> Vec<String> {
        let i = self.element(id);
        self.sources()
            .into_iter()
            .filter(|&s| self.reach(s, &[]).iter().enumerate().any(|(v, &seen)| seen && self.owner[v] == i))
            .map(|s| self.ids[s].clone())
            .collect()
    }

    /// The consumers fed now and not without the element: a source at a site of several stands for its site.
    pub fn behind(&self, id: &str) -> Vec<String> {
        self.lost(id).into_iter().filter(|x| self.role[self.element(x)] == Role::Consumer).collect()
    }
    pub fn lost(&self, id: &str) -> Vec<String> {
        let i = self.element(id);
        let removed = if self.site[i].is_empty() { vec![i] } else { self.site[i].clone() };
        let (before, after) = (self.fed(&[]), self.fed(&removed));
        (0..self.ids.len()).filter(|&c| before[c] && !after[c]).map(|c| self.ids[c].clone()).collect()
    }

    pub fn weight_of(&self, id: &str) -> u64 {
        self.weight[self.element(id)]
    }

    /// Steps from the element to the nearest source, counted in nodes, and the sources that near: a breadth-first
    /// search out of the element, left from the element even when open, never through another open element.
    pub fn nearest(&self, id: &str) -> Option<(usize, Vec<String>)> {
        let i = self.element(id);
        let mut dist = vec![usize::MAX; self.owner.len()];
        let mut queue = VecDeque::new();
        for &v in &self.nodes_of[i] {
            dist[v] = 1;
            queue.push_back(v);
        }
        let mut found: Option<usize> = None;
        let mut hits = BTreeSet::new();
        while let Some(v) = queue.pop_front() {
            let o = self.owner[v];
            if found.is_some_and(|d| dist[v] > d) {
                break;
            }
            if self.role[o] == Role::Source {
                found = Some(dist[v]);
                hits.insert(self.ids[o].clone());
                continue;
            }
            if o != i && self.open[o] {
                continue;
            }
            for &w in &self.edges[v] {
                if dist[w] == usize::MAX {
                    dist[w] = dist[v] + 1;
                    queue.push_back(w);
                }
            }
        }
        found.map(|d| (d, hits.into_iter().collect()))
    }
}

/// How many seeds a run takes, and from where: `UTILNET_SEED` reruns one, `UTILNET_SEEDS` sets the count.
pub fn seeds(default: u64) -> Vec<u64> {
    if let Some(one) = std::env::var("UTILNET_SEED").ok().and_then(|s| s.parse().ok()) {
        return vec![one];
    }
    let n = std::env::var("UTILNET_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(default);
    (0..n).collect()
}
