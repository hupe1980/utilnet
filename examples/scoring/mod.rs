//! In-memory scorecard shared by the example and its tests. The importer owns
//! projection, field permissions, group boundaries and private provenance.
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};
use utilnet::{Basis, Coord, Element, InferenceScore as Counts, LineEnd, Network, Reach, Role};

type Pair = (String, String);
fn pair((a, b): Pair) -> Pair {
    if a < b { (a, b) } else { (b, a) }
}

// Only these cohort names can reach a report. A private group id never leaves the scorer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Cohort {
    Street,
    Junction,
}
pub struct Group {
    pub id: String,
    pub cohort: Cohort,
    pub elements: Vec<Element>,
    pub recorded: Vec<Pair>,
    pub positive: Vec<Pair>,
    pub negative: Vec<Pair>,
    pub ends: BTreeSet<(String, LineEnd)>,
}
pub struct Study {
    pub crs: String,
    pub calibration: Vec<String>,
    pub groups: Vec<Group>,
    pub frozen: Reach,
}

fn add(total: &mut Counts, c: Counts) {
    total.tp += c.tp;
    total.fp += c.fp;
    total.missed += c.missed;
    total.unknown += c.unknown;
    total.negatives += c.negatives;
    total.loose += c.loose;
    total.ambiguous += c.ambiguous;
    total.ends += c.ends;
    total.recorded += c.recorded;
    total.excluded += c.excluded;
}
struct Row(Counts);
impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rate = |r: Option<f64>| r.map_or_else(|| "n/a".into(), |x| format!("{:.1}%", 100. * x));
        let scope = if self.0.negatives == 0 { " (positive-only)" } else { "" };
        write!(
            f,
            "TP {}  FP {}  missed {}  unknown {}  precision{} {}  recall {}  judged {}  loose {}/{}  ambiguous {}/{}  recorded verified {}  excluded {}",
            self.0.tp,
            self.0.fp,
            self.0.missed,
            self.0.unknown,
            scope,
            rate(self.0.precision()),
            rate(self.0.recall()),
            rate(self.0.judged()),
            self.0.loose,
            self.0.ends,
            self.0.ambiguous,
            self.0.ends,
            self.0.recorded,
            self.0.excluded
        )
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Report(BTreeMap<Cohort, [Counts; 2]>);
impl Report {
    pub fn total(&self) -> [Counts; 2] {
        let mut sum = [Counts::default(); 2];
        for row in self.0.values() {
            for (total, c) in sum.iter_mut().zip(row) {
                add(total, *c);
            }
        }
        sum
    }
}
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (cohort, [touch, reach]) in &self.0 {
            let (touch, reach) = (Row(*touch), Row(*reach));
            writeln!(f, "{cohort:?} touch   {touch}\n{cohort:?} reach   {reach}")?;
        }
        let [touch, reach] = self.total().map(Row);
        write!(f, "Pooled touch   {touch}\nPooled reach   {reach}")
    }
}

impl Study {
    pub fn score(&self) -> Result<Report, String> {
        if self.crs.trim().is_empty() {
            return Err("missing projected CRS".into());
        }
        let mut groups = BTreeSet::new();
        for id in self.calibration.iter().chain(self.groups.iter().map(|g| &g.id)) {
            if id.is_empty() || !groups.insert(id) {
                return Err("duplicate or overlapping group".into());
            }
        }
        let mut report = Report::default();
        for group in &self.groups {
            let row = report.0.entry(group.cohort).or_default();
            let mut net = Network::new();
            for element in &group.elements {
                net.add(element.clone()).map_err(|_| "invalid drawing")?;
            }
            let recorded: BTreeSet<_> = group.recorded.iter().cloned().map(pair).collect();
            for (a, b) in &recorded {
                net.link(a, b).map_err(|_| "unmapped recorded pair")?;
            }
            fn refs(pairs: &[Pair]) -> Vec<(&str, &str)> {
                pairs.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
            }
            let yes = refs(&group.positive);
            let no = refs(&group.negative);
            let ends: Vec<_> = group.ends.iter().map(|(id, end)| (id.as_str(), *end)).collect();
            for (sum, policy) in row.iter_mut().zip([Reach::new(), self.frozen.clone()]) {
                net.set_reach(policy);
                let score = net.score(&yes, &no, &ends).map_err(|e| e.to_string())?;
                if score.recorded != recorded.len()
                    || recorded
                        .iter()
                        .any(|(a, b)| !matches!(net.basis(a, b), Ok(Some(Basis::Recorded { .. }))))
                {
                    return Err("recorded pair lost".into());
                }
                add(sum, score);
            }
        }
        Ok(report)
    }
}

pub fn example() -> Study {
    let mut street = Group {
        id: "held-out".into(),
        cohort: Cohort::Street,
        elements: vec![],
        recorded: vec![],
        positive: vec![],
        negative: vec![],
        ends: BTreeSet::new(),
    };
    let at = |x| Coord::new(x, 123456.75);
    for (i, (id, d)) in
        [("a", 0.), ("b", 1.), ("c", 4.), ("d", 1.), ("e", 1.), ("r", 0.)].into_iter().enumerate()
    {
        let x = i as f64 * 100.;
        let target = format!("{id}-target");
        street.elements.push(Element::line(id, "line", vec![at(x), at(x + 10.)]));
        street.elements.push(Element::point(&target, Role::Device, "joint", at(x + 10. + d)));
        let edge = (id.to_owned(), target);
        match id {
            "a" | "b" | "c" => street.positive.push(edge),
            "d" => street.negative.push(edge),
            "r" => street.recorded.push(edge),
            _ => {}
        }
        if id != "r" {
            street.ends.insert((id.into(), LineEnd::End));
        }
    }
    let junction = Group {
        id: "other".into(),
        cohort: Cohort::Junction,
        elements: vec![
            Element::line("j", "line", vec![at(0.), at(10.)]),
            Element::point("u", Role::Device, "joint", at(10.)),
            Element::point("v", Role::Device, "joint", at(10.)),
        ],
        ends: BTreeSet::from([("j".into(), LineEnd::Start), ("j".into(), LineEnd::End)]),
        recorded: vec![],
        positive: vec![],
        negative: vec![],
    };
    Study {
        crs: "invented planar metres".into(),
        calibration: vec!["calibration".into()],
        groups: vec![street, junction],
        frozen: Reach::new().object("joint", 2.),
    }
}
