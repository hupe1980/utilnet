//! Generated networks: every answer of the crate against a plain search, in any order and after any change.
//!
//! `UTILNET_SEEDS=5000` runs more networks; `UTILNET_SEED=17` reruns one. A failure names its seed and property.

mod drawn;

use std::collections::BTreeMap;

use drawn::{Graph, Lcg, PASSES, PLANTS, Plant, answers, build, fresh, generate, seeds};
use utilnet::{Basis, Element, Network, QuestionKind, Role};

const DEFAULT_SEEDS: u64 = 600;

fn natural(g: &drawn::Generated) -> Network {
    build(g, &(0..g.elements.len()).collect::<Vec<_>>())
}

/// A seed draws the same network on every machine: integer arithmetic only, pinned by a summary of seed 1.
#[test]
fn every_seed_draws_the_same_network() {
    let g = generate(1);
    let summary = format!(
        "{} elements, {:?}, first {} {:?}",
        g.elements.len(),
        g.plants,
        g.elements[0].id,
        g.elements[0].shape
    );
    assert_eq!(summary, SEED_1, "the generator changed: update SEED_1 on purpose");
}

const SEED_1: &str =
    "24 elements, {Street, Ring, SwitchOnCable, Weights, Bridge}, first S1 Point(Coord { x: 0.0, y: 300.0 })";

/// P1–P3: consumers behind, their count, sources and the way to a source, against plain searches.
#[test]
fn tracing_equals_plain_searches() {
    for seed in seeds(DEFAULT_SEEDS) {
        let g = generate(seed);
        let net = natural(&g);
        let graph = Graph::of(&net, &PASSES);
        for e in net.elements() {
            let id = e.id.as_str();
            let at = format!("seed {seed}, element {id}, plants {:?}", g.plants);
            assert_eq!(net.elements_behind(id).unwrap(), graph.lost(id), "all behind {at}");
            let behind = graph.behind(id);
            assert_eq!(net.consumers_behind(id).unwrap(), behind, "P1 consumers behind, {at}");
            let count = behind.iter().map(|c| graph.weight_of(c)).fold(0u64, u64::saturating_add);
            assert_eq!(net.count_behind(id).unwrap(), count, "P1 count behind, {at}");
            assert_eq!(net.sources_of(id).unwrap(), graph.sources_of(id), "P2 sources, {at}");
            let path = net.path_to_source(id).unwrap();
            match graph.nearest(id) {
                None => assert_eq!(path, None, "P3 no way to a source, {at}"),
                Some((steps, nearest)) => {
                    let path = path.unwrap_or_else(|| panic!("P3 a way exists, {at}"));
                    assert_eq!(path[0], id, "P3 starts at the element, {at}");
                    assert_eq!(
                        path.last().unwrap(),
                        &nearest[0].as_str(),
                        "P3 first nearest source by id, {at}"
                    );
                    assert_eq!(path.len(), steps, "P3 shortest, {at}: {path:?}");
                    for w in path.windows(2) {
                        let joined = net.neighbours(w[0]).unwrap().iter().any(|(n, _)| *n == w[1]);
                        assert!(joined || w[0] == w[1], "P3 a chain of connections, {at}: {path:?}");
                    }
                }
            }
        }
    }
}

/// P4: feeders partition their members; complete means fed and nothing open.
#[test]
fn feeders_partition_their_members() {
    for seed in seeds(DEFAULT_SEEDS) {
        let g = generate(seed);
        let net = natural(&g);
        let asked: Vec<String> = net.check().into_iter().map(|q| q.id).collect();
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        let feeders = net.feeders();
        for f in &feeders {
            for id in &f.elements {
                assert!(seen.insert(id, &f.id).is_none(), "P4 {id} in two feeders, seed {seed}");
            }
            assert!(f.questions.iter().all(|q| asked.contains(q)), "P4 open questions only, seed {seed}");
            assert_eq!(
                f.is_complete(),
                !f.sources.is_empty() && f.questions.is_empty(),
                "P4 complete, seed {seed}"
            );
        }
        for e in net.elements() {
            let member = e.role != Role::Source && e.role != Role::Container && !e.open;
            assert_eq!(seen.contains_key(e.id.as_str()), member, "P4 {} in a feeder, seed {seed}", e.id);
        }
    }
}

/// P5: the same answers in shuffled orders.
#[test]
fn any_order_gives_the_same_answers() {
    for seed in seeds(DEFAULT_SEEDS / 3) {
        let g = generate(seed);
        let n = g.elements.len();
        let expected = answers(&natural(&g));
        let mut rng = Lcg::new(seed + 1);
        let mut orders = vec![(0..n).rev().collect::<Vec<_>>()];
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, rng.below(i + 1));
        }
        orders.push(order);
        for order in orders {
            assert_eq!(answers(&build(&g, &order)), expected, "P5 seed {seed}, order {order:?}");
        }
    }
}

/// P6, P7: after each change of a generated sequence, the answers of a fresh build; the same reach again changes
/// nothing.
#[test]
fn every_change_equals_a_fresh_build() {
    for seed in seeds(DEFAULT_SEEDS / 3) {
        let g = generate(seed);
        let mut net = natural(&g);
        let mut rng = Lcg::new(seed + 2);
        for step in 0..8 {
            let ids: Vec<String> =
                net.elements().filter(|e| e.role != Role::Container).map(|e| e.id.clone()).collect();
            let (a, b) = (rng.pick(&ids).clone(), rng.pick(&ids).clone());
            let change = rng.below(8);
            let what = match change {
                0 => {
                    let at = match &net.element(&a).unwrap().shape {
                        utilnet::Shape::Point(p) => *p,
                        utilnet::Shape::Line(l) => l[l.len() - 1],
                    };
                    let id = format!("N{step}");
                    let _ = net.add(Element::point(id.clone(), Role::Consumer, "house", at));
                    format!("add {id} at {a}")
                }
                1 => format!("link {a} {b}: {:?}", net.link(&a, &b)),
                2 => format!("link_by {a} {b}: {:?}", net.link_by(&a, &b, "answer")),
                3 => format!("separate {a} {b}: {:?}", net.separate(&a, &b)),
                4 => {
                    let open = !net.element(&a).unwrap().open;
                    format!("set_open {a} {open}: {:?}", net.set_open(&a, open))
                }
                5 => {
                    let reach = rng.pick(&g.reaches).clone();
                    net.set_reach(reach);
                    "set_reach".into()
                }
                6 => match net.check().first().map(|q| q.id.clone()) {
                    Some(q) => format!("accept {q}: {:?}", net.accept(&q)),
                    None => "nothing to accept".into(),
                },
                _ => match net.accepted().first().map(|q| q.to_string()) {
                    Some(q) => format!("reopen {q}: {}", net.reopen(&q)),
                    None => "nothing to reopen".into(),
                },
            };
            let again = fresh(&net);
            let mut rows = again.check();
            rows.sort_unstable_by(|a, b| b.consumers.cmp(&a.consumers).then(a.id.cmp(&b.id)));
            let size = 1 + step % 5;
            let pages =
                (0..=rows.len()).step_by(size).flat_map(|i| net.check_window(i, size)).collect::<Vec<_>>();
            assert_eq!(pages, rows, "seed {seed}, step {step}");
            let (x, y) = (answers(&again), answers(&net));
            if x != y {
                let diff: Vec<String> = x
                    .lines()
                    .zip(y.lines())
                    .filter(|(a, b)| a != b)
                    .map(|(a, b)| format!("fresh: {a}\nchanged: {b}"))
                    .collect();
                panic!("P6 seed {seed}, step {step}: {what}\n{}", diff.join("\n"));
            }
        }
        let before = answers(&net);
        net.set_reach(net.reach().clone());
        assert_eq!(answers(&net), before, "P7 seed {seed}");
    }
}

/// P8, P9: recorded links survive every reach; question ids are unique, and accepting and reopening all gives the
/// check back; an accepted mesh leaves no one in doubt.
#[test]
fn records_and_questions_keep_their_promises() {
    for seed in seeds(DEFAULT_SEEDS) {
        let g = generate(seed);
        let mut net = natural(&g);
        for reach in g.reaches.iter().chain([&g.reach]) {
            net.set_reach(reach.clone());
            for (a, b, by) in &g.links {
                let found = net
                    .connections()
                    .into_iter()
                    .find(|c| (c.a == *a && c.b == *b) || (c.a == *b && c.b == *a));
                let found = found.unwrap_or_else(|| panic!("P8 {a}-{b} lost, seed {seed}"));
                assert_eq!(found.basis, Basis::Recorded { by: by.clone() }, "P8 seed {seed}");
            }
            let check = net.check();
            let mut ids: Vec<&str> = check.iter().map(|q| q.id.as_str()).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), check.len(), "P9 unique ids, seed {seed}");
        }
        let before = net.check();
        for q in &before {
            net.accept(&q.id).unwrap();
        }
        assert!(net.check().is_empty(), "P9 all accepted, seed {seed}");
        for q in &before {
            assert!(net.reopen(&q.id));
        }
        assert_eq!(net.check(), before, "P9 reopened, seed {seed}");

        // A question all of whose elements are closed and fed only from an accepted mesh leaves no one in doubt.
        for q in before.iter().filter(|q| q.kind == QuestionKind::SeveralSources) {
            net.accept(&q.id).unwrap();
            for other in net.check() {
                let in_mesh = other.elements.iter().all(|e| {
                    let sources = net.sources_of(e).unwrap();
                    !net.element(e).unwrap().open
                        && !sources.is_empty()
                        && sources.iter().all(|s| q.elements.iter().any(|t| t == s))
                });
                if in_mesh && !matches!(other.kind, QuestionKind::ShorterThanEnds { .. }) {
                    assert_eq!(other.consumers, 0, "P9 accepted mesh, {} in doubt, seed {seed}", other.id);
                }
            }
            net.reopen(&q.id);
        }
    }
}

/// P10: every plant appears often enough for the run to mean something.
#[test]
fn every_plant_is_drawn_often() {
    let runs = DEFAULT_SEEDS;
    let mut counts: BTreeMap<Plant, u64> = BTreeMap::new();
    for seed in 0..runs {
        for p in generate(seed).plants {
            *counts.entry(p).or_default() += 1;
        }
    }
    for p in PLANTS {
        let n = counts.get(&p).copied().unwrap_or(0);
        assert!(n * 10 >= runs, "P10 {p:?} in {n} of {runs} networks: {counts:?}");
    }
}

/// The survey against measuring every element: per line end, the nearest of each kind, ties by id (spec 006).
#[test]
fn the_survey_equals_measuring_everything() {
    use utilnet::{Coord, LineEnd, Near, Shape};
    fn to_line(p: Coord, line: &[Coord]) -> f64 {
        line.windows(2)
            .map(|w| {
                let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
                let len2 = dx * dx + dy * dy;
                let t = if len2 == 0.0 {
                    0.0
                } else {
                    (((p.x - w[0].x) * dx + (p.y - w[0].y) * dy) / len2).clamp(0.0, 1.0)
                };
                p.distance(Coord::new(w[0].x + t * dx, w[0].y + t * dy))
            })
            .fold(f64::INFINITY, f64::min)
    }
    for seed in seeds(DEFAULT_SEEDS) {
        let net = natural(&generate(seed));
        let r = [0.5, 1.0, 2.0, 30.0][seed as usize % 4];
        for end in net.survey(r) {
            let own = net.element(&end.line).unwrap();
            let Shape::Line(line) = &own.shape else { unreachable!() };
            let at = if end.end == LineEnd::Start { line[0] } else { line[line.len() - 1] };
            assert_eq!(end.at, at);
            // Every candidate, measured.
            let mut best: BTreeMap<(Near, String), (f64, String)> = BTreeMap::new();
            let mut offer = |near: Near, kind: &str, d: f64, id: &str| {
                if d > r {
                    return;
                }
                let key = (near, if near == Near::Point { kind.to_string() } else { String::new() });
                let entry = best.entry(key).or_insert((d, id.to_string()));
                if (d, id) < (entry.0, entry.1.as_str()) {
                    *entry = (d, id.to_string());
                }
            };
            for e in net.elements().filter(|e| e.id != own.id) {
                match (&e.shape, e.role) {
                    (Shape::Point(p), role) if role != Role::Container => {
                        offer(Near::Point, &e.kind, at.distance(*p), &e.id)
                    }
                    (Shape::Line(l), Role::Line) => {
                        offer(
                            Near::LineEnd,
                            &e.kind,
                            at.distance(l[0]).min(at.distance(l[l.len() - 1])),
                            &e.id,
                        );
                        offer(Near::Line, &e.kind, to_line(at, l), &e.id);
                    }
                    _ => {}
                }
            }
            let mut expected: Vec<(Near, String, f64)> =
                best.into_iter().map(|((near, _), (d, id))| (near, id, d)).collect();
            expected.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
            let mut got: Vec<(Near, String, f64)> =
                end.nearest.iter().map(|n| (n.near, n.id.clone(), n.metres)).collect();
            got.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
            assert_eq!(got, expected, "survey, seed {seed}, {} {:?} within {r}", end.line, end.end);
        }
    }
}

/// P11: the parts no source feeds and those fed from several places, against a plain search: parts over closed
/// elements, their sources (inside, and open ones beside), one feed per site.
#[test]
fn part_questions_equal_plain_searches() {
    use std::collections::BTreeSet;
    for seed in seeds(DEFAULT_SEEDS) {
        let net = natural(&generate(seed));
        let els: Vec<&Element> = net.elements().collect();
        let closed = |id: &str| {
            let e = net.element(id).unwrap();
            !e.open && e.role != Role::Container
        };
        let site_of: BTreeMap<&str, usize> =
            net.sites().iter().enumerate().flat_map(|(k, m)| m.iter().map(move |id| (*id, k))).collect();
        // Parts: components over connections between closed elements.
        let mut part: BTreeMap<&str, usize> = BTreeMap::new();
        let mut parts: Vec<Vec<&str>> = Vec::new();
        for e in els.iter().filter(|e| closed(&e.id)) {
            if part.contains_key(e.id.as_str()) {
                continue;
            }
            let k = parts.len();
            let mut members = vec![e.id.as_str()];
            part.insert(&e.id, k);
            let mut at = 0;
            while at < members.len() {
                for (n, _) in net.neighbours(members[at]).unwrap() {
                    if closed(n) && !part.contains_key(n) {
                        part.insert(n, k);
                        members.push(n);
                    }
                }
                at += 1;
            }
            members.sort();
            parts.push(members);
        }
        let mut no_source: BTreeSet<Vec<String>> = BTreeSet::new();
        let mut several: BTreeSet<Vec<String>> = BTreeSet::new();
        for members in &parts {
            let mut sources: BTreeSet<&str> = BTreeSet::new();
            for m in members {
                if net.element(m).unwrap().role == Role::Source {
                    sources.insert(m);
                }
                for (n, _) in net.neighbours(m).unwrap() {
                    let e = net.element(n).unwrap();
                    if e.role == Role::Source && e.open {
                        sources.insert(n);
                    }
                }
            }
            let feeds: BTreeSet<String> = sources
                .iter()
                .map(|s| site_of.get(s).map_or(format!("source {s}"), |k| format!("site {k}")))
                .collect();
            let list = |v: Vec<&str>| v.into_iter().map(String::from).collect::<Vec<_>>();
            match feeds.len() {
                0 => {
                    no_source.insert(list(members.clone()));
                }
                1 => {}
                _ => {
                    several.insert(list(sources.into_iter().collect()));
                }
            }
        }
        let asked = |kind: QuestionKind| -> BTreeSet<Vec<String>> {
            net.check().into_iter().filter(|q| q.kind == kind).map(|q| q.elements).collect()
        };
        assert_eq!(asked(QuestionKind::NoSource), no_source, "P11 no-source, seed {seed}");
        assert_eq!(asked(QuestionKind::SeveralSources), several, "P11 several-sources, seed {seed}");
    }
}

#[test]
fn scores_match_enumerated_connections_and_questions() {
    use utilnet::LineEnd::{End, Start};
    for seed in seeds(DEFAULT_SEEDS / 3) {
        let mut g = generate(seed);
        g.apart.clear();
        let mut net = natural(&g);
        let mut yes = Vec::new();
        let mut no = Vec::new();
        let mut ends = Vec::new();
        for (i, e) in g.elements.iter().enumerate() {
            if e.role == Role::Line {
                ends.extend([(e.id.as_str(), Start), (e.id.as_str(), End)]);
            }
            if e.role == Role::Container {
                continue;
            }
            for other in g.elements.iter().skip(i + 1).take(2).filter(|e| e.role != Role::Container) {
                let (a, b) = (e.id.as_str(), other.id.as_str());
                let pair = (a.min(b), a.max(b));
                if i % 2 == 0 { yes.push(pair) } else { no.push(pair) }
            }
        }
        for policy in [&utilnet::Reach::new(), &g.reach] {
            net.set_reach(policy.clone());
            let actual = net.score(&yes, &no, &ends).unwrap();
            let links = net.connections();
            let mut expected = utilnet::InferenceScore {
                ends: ends.len(),
                missed: yes.len(),
                negatives: no.len(),
                ..Default::default()
            };
            for c in links {
                let pair = (c.a.as_str(), c.b.as_str());
                if matches!(c.basis, Basis::Recorded { .. }) {
                    expected.recorded += 1;
                    expected.missed -= usize::from(yes.contains(&pair));
                    expected.negatives -= usize::from(no.contains(&pair));
                } else if yes.contains(&pair) {
                    expected.tp += 1;
                    expected.missed -= 1;
                } else if no.contains(&pair) {
                    expected.fp += 1;
                } else {
                    expected.unknown += 1;
                }
            }
            for q in net.check() {
                match q.kind {
                    QuestionKind::LooseEnd { .. } => expected.loose += 1,
                    QuestionKind::SeveralCandidates { .. } => expected.ambiguous += 1,
                    _ => {}
                }
            }
            assert_eq!(actual, expected, "seed {seed}");
        }
    }
}
