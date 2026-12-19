//! Native classes for the typed Python package.
use pyo3::{exceptions::PyValueError, prelude::*};
use std::collections::BTreeMap;
use utilnet::{Basis, Coord, Evidence, Language, QuestionKind, Reach, Role, Store, StoreError};

pyo3::create_exception!(utilnet, Error, PyValueError, "Invalid network or record operation.");
pyo3::create_exception!(
    utilnet,
    Conflict,
    Error,
    "Stale edit. The ids attribute lists conflicting elements."
);

fn error(e: impl std::fmt::Display) -> PyErr {
    Error::new_err(e.to_string())
}
fn parse_contacts(
    ends: &Bound<'_, pyo3::types::PySequence>,
) -> PyResult<Vec<(utilnet::LineEnd, utilnet::LineEnd)>> {
    let n = ends.len()?;
    if !(1..=2).contains(&n) {
        return Err(error("expected one or two end pairs"));
    }
    let mut pairs = Vec::with_capacity(n);
    for k in 0..n {
        let item = ends.get_item(k)?;
        let (left, right): (&str, &str) = item.extract()?;
        pairs.push((parse_end(left)?, parse_end(right)?));
    }
    Ok(pairs)
}
fn parse_end(end: &str) -> PyResult<utilnet::LineEnd> {
    match end {
        "start" => Ok(utilnet::LineEnd::Start),
        "end" => Ok(utilnet::LineEnd::End),
        _ => Err(error("expected start or end")),
    }
}

type Point = (f64, f64);
fn coord((x, y): Point) -> Coord {
    Coord::new(x, y)
}

#[pyclass(module = "utilnet", frozen)]
struct Element(utilnet::Element);

#[pymethods]
impl Element {
    #[staticmethod]
    #[pyo3(signature=(id,role,kind,at,*,open=false,weight=1))]
    fn point(id: &str, role: &str, kind: &str, at: Point, open: bool, weight: u32) -> PyResult<Self> {
        let r = match role {
            "container" => Role::Container,
            "source" => Role::Source,
            "device" => Role::Device,
            "consumer" => Role::Consumer,
            _ => return Err(error("expected source, device, consumer or container")),
        };
        Ok(Self(utilnet::Element::point(id, r, kind, coord(at)).with_open(open).with_weight(weight)))
    }
    #[staticmethod]
    #[pyo3(signature=(id,kind,points,*,length=None,open=false))]
    fn line(id: &str, kind: &str, points: Vec<Point>, length: Option<f64>, open: bool) -> Self {
        let mut e = utilnet::Element::line(id, kind, points.into_iter().map(coord).collect()).with_open(open);
        e.length = length;
        Self(e)
    }
    #[staticmethod]
    fn container(id: &str, kind: &str, points: Vec<Point>) -> Self {
        Self(utilnet::Element::container(id, kind, points.into_iter().map(coord).collect()))
    }
    #[getter]
    fn id(&self) -> &str {
        &self.0.id
    }
    #[getter]
    fn kind(&self) -> &str {
        &self.0.kind
    }
    #[getter]
    fn role(&self) -> &str {
        match self.0.role {
            Role::Source => "source",
            Role::Device => "device",
            Role::Consumer => "consumer",
            Role::Container => "container",
            Role::Line => "line",
        }
    }
    #[getter]
    fn open(&self) -> bool {
        self.0.open
    }
    #[getter]
    fn weight(&self) -> u32 {
        self.0.weight
    }
    #[getter]
    fn length(&self) -> Option<f64> {
        self.0.length
    }
    #[getter]
    fn feeder(&self) -> Option<&str> {
        self.0.feeder.as_deref()
    }
    fn recorded_only(&self) -> Self {
        Self(self.0.clone().recorded_only())
    }
    #[getter]
    fn is_recorded_only(&self) -> bool {
        self.0.recorded_only
    }
    fn with_feeder(&self, label: &str) -> Self {
        Self(self.0.clone().with_feeder(label))
    }
    #[getter]
    fn points(&self) -> Vec<Point> {
        match &self.0.shape {
            utilnet::Shape::Point(p) => vec![(p.x, p.y)],
            utilnet::Shape::Line(ps) => ps.iter().map(|p| (p.x, p.y)).collect(),
        }
    }
}

#[pyclass(module = "utilnet", frozen, get_all)]
struct Loop {
    elements: Vec<String>,
}

#[pyclass(module = "utilnet", frozen, get_all)]
#[derive(Clone)]
struct Hop {
    field: Option<String>,
    origin: String,
    target: String,
    basis: &'static str,
    evidence: Option<&'static str>,
    metres: Option<f64>,
    by: Option<String>,
}
#[pyclass(module = "utilnet", frozen, get_all)]
#[derive(Default)]
struct Isolation {
    outcome: &'static str,
    boundary: Vec<String>,
    consumers: Vec<String>,
    weight: Option<u64>,
    path: Vec<Hop>,
}
impl Hop {
    fn new(a: &str, b: &str, basis: &Basis) -> Self {
        let field = match basis {
            Basis::Inferred(Evidence::Named { field }) => Some(field.clone()),
            _ => None,
        };
        let (basis, evidence, metres, by) = match basis {
            Basis::Recorded { by } => ("recorded", None, None, by.clone()),
            Basis::Inferred(e) => {
                let (name, metres) = match e {
                    Evidence::Named { .. } => ("named", None),
                    Evidence::Touch => ("touch", None),
                    Evidence::OnLine => ("on-line", None),
                    Evidence::NearObject { metres } => ("near-object", Some(*metres)),
                    Evidence::NearLine { metres } => ("near-line", Some(*metres)),
                    _ => ("unknown", None),
                };
                ("inferred", Some(name), metres, None)
            }
            _ => ("unknown", None, None, None),
        };
        Self { field, origin: a.into(), target: b.into(), basis, evidence, metres, by }
    }
}
#[pyclass(module = "utilnet", frozen, get_all)]
struct Nearest {
    id: String,
    kind: String,
    near: &'static str,
    metres: f64,
}
#[pyclass(module = "utilnet", frozen, get_all)]
struct EndSurvey {
    line: String,
    end: &'static str,
    at: Point,
    nearest: Vec<Py<Nearest>>,
}
impl From<utilnet::Nearest> for Nearest {
    fn from(n: utilnet::Nearest) -> Self {
        Self {
            id: n.id,
            kind: n.kind,
            metres: n.metres,
            near: match n.near {
                utilnet::Near::Point => "point",
                utilnet::Near::Line => "line",
                utilnet::Near::LineEnd => "line-end",
            },
        }
    }
}

/// A review question. Machine fields are independent of the selected language.
#[pyclass(module = "utilnet", frozen)]
struct Question(utilnet::Question);

#[pymethods]
impl Question {
    #[getter]
    fn id(&self) -> &str {
        &self.0.id
    }
    #[getter]
    fn key(&self) -> &str {
        self.0.key()
    }
    #[getter]
    fn at(&self) -> Option<Point> {
        self.0.at.map(|c| (c.x, c.y))
    }
    #[getter]
    fn elements(&self) -> Vec<&str> {
        self.0.elements.iter().map(String::as_str).collect()
    }
    #[getter]
    fn consumers(&self) -> u64 {
        self.0.consumers
    }
    #[getter]
    fn impact_complete(&self) -> bool {
        self.0.impact_complete()
    }
    #[getter]
    fn end(&self) -> Option<&str> {
        self.0.end().map(utilnet::LineEnd::as_str)
    }
    #[getter]
    fn reason(&self) -> Option<&str> {
        match self.0.kind {
            QuestionKind::SeveralCandidates { reason, .. } => Some(reason.as_str()),
            _ => None,
        }
    }
    #[getter]
    fn total(&self) -> Option<usize> {
        match self.0.kind {
            QuestionKind::SeveralCandidates { total, .. } => Some(total),
            _ => None,
        }
    }
    #[getter]
    fn candidates(&self) -> Vec<Nearest> {
        match &self.0.kind {
            QuestionKind::SeveralCandidates { candidates, .. } => {
                candidates.iter().cloned().map(Nearest::from).collect()
            }
            _ => vec![],
        }
    }
    #[getter]
    fn labels(&self) -> Vec<(String, usize)> {
        match &self.0.kind {
            QuestionKind::MixedFeeders { labels } => labels.clone(),
            _ => vec![],
        }
    }
    #[getter]
    fn recorded(&self) -> Option<f64> {
        match self.0.kind {
            QuestionKind::ShorterThanEnds { recorded, .. } => Some(recorded),
            _ => None,
        }
    }
    #[getter]
    fn ends(&self) -> Option<f64> {
        match self.0.kind {
            QuestionKind::ShorterThanEnds { ends, .. } => Some(ends),
            _ => None,
        }
    }
    #[getter]
    fn message(&self) -> String {
        self.0.to_string()
    }
    /// Render this question in English or German.
    #[pyo3(signature=(language="en"))]
    fn render(&self, language: &str) -> PyResult<String> {
        Ok(self.0.message(match language {
            "en" => Language::English,
            "de" => Language::German,
            _ => return Err(error("expected en or de")),
        }))
    }
}
#[pyclass(module = "utilnet", frozen, get_all)]
struct Feeder {
    id: String,
    sources: Vec<String>,
    elements: Vec<String>,
    open_points: Vec<String>,
    questions: Vec<String>,
    complete: bool,
}

/// Aggregate counts and optional rates for one held-out group.
#[pyclass(module = "utilnet", frozen, get_all)]
struct InferenceScore {
    tp: usize,
    fp: usize,
    missed: usize,
    unknown: usize,
    negatives: usize,
    loose: usize,
    ambiguous: usize,
    ends: usize,
    recorded: usize,
    excluded: usize,
    precision: Option<f64>,
    recall: Option<f64>,
    judged: Option<f64>,
}

#[pyclass(module = "utilnet")]
struct Network(utilnet::Network);

#[pymethods]
impl Network {
    #[new]
    fn new() -> Self {
        Self(utilnet::Network::new())
    }
    fn __len__(&self) -> usize {
        self.0.elements().count()
    }
    fn add(&mut self, element: &Element) -> PyResult<()> {
        self.0.add(element.0.clone()).map_err(error)
    }
    fn element(&self, id: &str) -> Option<Element> {
        self.0.element(id).cloned().map(Element)
    }
    #[pyo3(signature=(a,b,*,by=None))]
    fn link(&mut self, a: &str, b: &str, by: Option<&str>) -> PyResult<()> {
        match by {
            Some(s) => self.0.link_by(a, b, s),
            None => self.0.link(a, b),
        }
        .map_err(error)
    }
    #[pyo3(signature=(a,b,ends,*,by=None))]
    fn link_ends(
        &mut self,
        a: &str,
        b: &str,
        ends: &Bound<'_, pyo3::types::PySequence>,
        by: Option<&str>,
    ) -> PyResult<()> {
        let pairs = parse_contacts(ends)?;
        match by {
            Some(by) => self.0.link_ends_by(a, b, &pairs, by),
            None => self.0.link_ends(a, b, &pairs),
        }
        .map_err(error)
    }
    fn end_contacts(&self, py: Python<'_>, a: &str, b: &str) -> PyResult<Vec<(&'static str, &'static str)>> {
        let ends = py.detach(|| self.0.end_contacts(a, b)).map_err(error)?;
        Ok(ends.into_iter().map(|(x, y)| (x.as_str(), y.as_str())).collect())
    }
    fn named_targets(&self, line: &str, end: &str) -> PyResult<Vec<(&str, &str)>> {
        self.0.named_targets(line, parse_end(end)?).map_err(error)
    }
    fn clear_names(&mut self, line: &str, end: &str) -> PyResult<usize> {
        self.0.clear_names(line, parse_end(end)?).map_err(error)
    }
    fn name_end(&mut self, line: &str, end: &str, target: &str, field: &str) -> PyResult<()> {
        self.0.name_end(line, parse_end(end)?, target, field).map_err(error)
    }
    fn place(&mut self, inner: &str, outer: &str) -> PyResult<()> {
        self.0.place(inner, outer).map_err(error)
    }
    fn separate(&mut self, a: &str, b: &str) -> PyResult<()> {
        self.0.separate(a, b).map_err(error)
    }
    fn accept(&mut self, question: &str) -> PyResult<()> {
        self.0.accept(question).map_err(error)
    }
    fn reopen(&mut self, question: &str) -> bool {
        self.0.reopen(question)
    }
    fn set_open(&mut self, id: &str, open: bool) -> PyResult<()> {
        self.0.set_open(id, open).map_err(error)
    }
    #[pyo3(signature=(objects=None,*,lines=None,sites=None,through=None))]
    fn set_reach(
        &mut self,
        objects: Option<BTreeMap<String, f64>>,
        lines: Option<f64>,
        sites: Option<f64>,
        through: Option<Vec<String>>,
    ) {
        let mut r = Reach::new();
        for (k, v) in objects.unwrap_or_default() {
            r = r.object(k, v);
        }
        if let Some(v) = lines {
            r = r.lines(v);
        }
        if let Some(v) = sites {
            r = r.sites(v);
        }
        for k in through.unwrap_or_default() {
            r = r.through(k);
        }
        self.0.set_reach(r);
    }
    /// Score inferred pairs against independent references before review.
    #[pyo3(signature=(positive, negative, *, ends=None))]
    fn score(
        &self,
        py: Python<'_>,
        positive: Vec<(String, String)>,
        negative: Vec<(String, String)>,
        ends: Option<Vec<(String, String)>>,
    ) -> PyResult<InferenceScore> {
        fn refs(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
            pairs.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
        }
        let ends = ends.unwrap_or_default();
        let ends =
            ends.iter().map(|(id, end)| Ok((id.as_str(), parse_end(end)?))).collect::<PyResult<Vec<_>>>()?;
        let score = py.detach(|| self.0.score(&refs(&positive), &refs(&negative), &ends)).map_err(error)?;
        Ok(InferenceScore {
            tp: score.tp,
            fp: score.fp,
            missed: score.missed,
            unknown: score.unknown,
            negatives: score.negatives,
            loose: score.loose,
            ambiguous: score.ambiguous,
            ends: score.ends,
            recorded: score.recorded,
            excluded: score.excluded,
            precision: score.precision(),
            recall: score.recall(),
            judged: score.judged(),
        })
    }
    /// Measure line ends without changing the network.
    fn survey(&self, py: Python<'_>, metres: f64) -> PyResult<Vec<EndSurvey>> {
        py.detach(|| self.0.survey(metres))
            .into_iter()
            .map(|s| {
                let nearest =
                    s.nearest.into_iter().map(|n| Py::new(py, Nearest::from(n))).collect::<PyResult<_>>()?;
                Ok(EndSurvey { line: s.line, end: s.end.as_str(), at: (s.at.x, s.at.y), nearest })
            })
            .collect()
    }
    fn ids(&self) -> Vec<&str> {
        let mut ids: Vec<_> = self.0.elements().map(|e| e.id.as_str()).collect();
        ids.sort_unstable();
        ids
    }
    fn sites(&self) -> Vec<Vec<&str>> {
        self.0.sites()
    }
    fn contents(&self, outer: &str) -> PyResult<Vec<&str>> {
        self.0.contents(outer).map_err(error)
    }
    fn within(&self, inner: &str) -> PyResult<Vec<&str>> {
        self.0.within(inner).map_err(error)
    }
    fn accepted(&self) -> Vec<&str> {
        self.0.accepted()
    }
    fn separations(&self) -> Vec<(&str, &str)> {
        self.0.separations()
    }
    /// Direct hops from this id, ordered by target id.
    fn neighbours(&self, py: Python<'_>, id: &str) -> PyResult<Vec<Hop>> {
        py.detach(|| {
            self.0
                .neighbours(id)
                .map(|pairs| pairs.into_iter().map(|(target, basis)| Hop::new(id, target, basis)).collect())
        })
        .map_err(error)
    }
    /// Compare saved evidence without accepting or reopening anything.
    fn review(&self, py: Python<'_>, saved: &Question) -> &'static str {
        use utilnet::Review;
        match py.detach(|| self.0.review(&saved.0)) {
            Review::Unchanged => "unchanged",
            Review::Changed => "changed",
            Review::Incomplete => "incomplete",
            Review::Absent => "absent",
        }
    }
    /// Current elements, named candidates and recorded links for an empty store.
    fn record_edits(&self, py: Python<'_>) -> Vec<Edit> {
        py.detach(|| self.0.record_edits().into_iter().map(Edit).collect())
    }
    /// Count all connections without constructing hops.
    fn connection_count(&self, py: Python<'_>) -> usize {
        py.detach(|| self.0.connection_count())
    }
    /// Return a window in endpoint id order. Restart paging after editing the network.
    #[pyo3(signature = (*, offset=0, limit=None))]
    fn connections(&self, py: Python<'_>, offset: usize, limit: Option<usize>) -> Vec<Hop> {
        py.detach(|| {
            self.0
                .connection_window(offset, limit.unwrap_or(usize::MAX))
                .map(|c| Hop::new(c.a, c.b, c.basis))
                .collect()
        })
    }
    fn basis(&self, a: &str, b: &str) -> PyResult<Option<Hop>> {
        Ok(self.0.basis(a, b).map_err(error)?.map(|e| Hop::new(a, b, e)))
    }
    fn path(&self, py: Python<'_>, a: &str, b: &str) -> PyResult<Option<Vec<&str>>> {
        py.detach(|| self.0.path(a, b)).map_err(error)
    }
    fn path_with_basis(&self, py: Python<'_>, a: &str, b: &str) -> PyResult<Option<Vec<Hop>>> {
        py.detach(|| self.0.path_with_basis(a, b))
            .map(|opt| opt.map(|path| path.into_iter().map(|h| Hop::new(h.from, h.to, h.basis)).collect()))
            .map_err(error)
    }
    /// Preview a closed line with caller-selected closed controls, without switching them.
    fn isolation(&self, py: Python<'_>, target: &str, controls: Vec<String>) -> PyResult<Isolation> {
        py.detach(|| {
            let ids = controls.iter().map(String::as_str).collect::<Vec<_>>();
            Ok(match self.0.isolation(target, &ids).map_err(error)? {
                utilnet::Isolation::AlreadyUnfed => {
                    Isolation { outcome: "already-unfed", ..Default::default() }
                }
                utilnet::Isolation::Unblocked { path } => Isolation {
                    outcome: "unblocked",
                    path: path.into_iter().map(|h| Hop::new(h.from, h.to, h.basis)).collect(),
                    ..Default::default()
                },
                utilnet::Isolation::Isolated { boundary, consumers, weight } => Isolation {
                    outcome: "isolated",
                    boundary: boundary.into_iter().map(str::to_owned).collect(),
                    consumers: consumers.into_iter().map(str::to_owned).collect(),
                    weight: Some(weight),
                    ..Default::default()
                },
            })
        })
    }
    fn loops(&self, py: Python<'_>) -> Vec<Loop> {
        py.detach(|| {
            self.0
                .loops()
                .into_iter()
                .map(|ring| Loop { elements: ring.elements.into_iter().map(str::to_owned).collect() })
                .collect()
        })
    }
    fn bypassed_open_points(&self, py: Python<'_>) -> Vec<&str> {
        py.detach(|| self.0.bypassed_open_points())
    }
    fn path_to_source_with_basis(&self, py: Python<'_>, id: &str) -> PyResult<Option<Vec<Hop>>> {
        py.detach(|| self.0.path_to_source_with_basis(id))
            .map(|opt| opt.map(|path| path.into_iter().map(|h| Hop::new(h.from, h.to, h.basis)).collect()))
            .map_err(error)
    }
    fn path_to_source(&self, py: Python<'_>, id: &str) -> PyResult<Option<Vec<&str>>> {
        py.detach(|| self.0.path_to_source(id)).map_err(error)
    }
    fn sources_of(&self, py: Python<'_>, id: &str) -> PyResult<Vec<&str>> {
        py.detach(|| self.0.sources_of(id)).map_err(error)
    }
    fn elements_behind(&self, py: Python<'_>, id: &str) -> PyResult<Vec<&str>> {
        py.detach(|| self.0.elements_behind(id)).map_err(error)
    }
    fn consumers_behind(&self, py: Python<'_>, id: &str) -> PyResult<Vec<&str>> {
        py.detach(|| self.0.consumers_behind(id)).map_err(error)
    }
    fn count_behind(&self, py: Python<'_>, id: &str) -> PyResult<u64> {
        py.detach(|| self.0.count_behind(id)).map_err(error)
    }
    /// Page through visible questions. Restart at offset zero after edits or answers.
    #[pyo3(signature=(limit=None, *, offset=0))]
    fn check(&self, py: Python<'_>, limit: Option<usize>, offset: usize) -> Vec<Question> {
        py.detach(|| {
            self.0.check_window(offset, limit.unwrap_or(usize::MAX)).into_iter().map(Question).collect()
        })
    }
    fn feeders(&self, py: Python<'_>) -> Vec<Feeder> {
        py.detach(|| {
            self.0
                .feeders()
                .into_iter()
                .map(|f| Feeder {
                    complete: f.is_complete(),
                    id: f.id,
                    elements: f.elements,
                    sources: f.sources,
                    open_points: f.open_points,
                    questions: f.questions,
                })
                .collect()
        })
    }
    fn schematic(&self, py: Python<'_>, movable: Vec<String>) -> PyResult<BTreeMap<&str, Point>> {
        py.detach(|| self.0.schematic(&movable.iter().map(String::as_str).collect::<Vec<_>>()))
            .map(|map| map.into_iter().map(|(k, p)| (k, (p.x, p.y))).collect())
            .map_err(error)
    }
}

#[pyclass(module = "utilnet", frozen)]
struct Edit(utilnet::Edit);
#[pymethods]
impl Edit {
    #[staticmethod]
    fn put(element: &Element) -> Self {
        Self(utilnet::Edit::Put(element.0.clone()))
    }
    #[staticmethod]
    fn name_end(line: String, end: &str, target: String, field: String) -> PyResult<Self> {
        Ok(Self(utilnet::Edit::name_end(line, parse_end(end)?, target, field)))
    }
    #[staticmethod]
    fn clear_names(line: String, end: &str) -> PyResult<Self> {
        Ok(Self(utilnet::Edit::clear_names(line, parse_end(end)?)))
    }
    #[staticmethod]
    fn remove(id: String) -> Self {
        Self(utilnet::Edit::Remove(id))
    }
    #[staticmethod]
    #[pyo3(signature=(a,b,*,by=None))]
    fn link(a: String, b: String, by: Option<String>) -> Self {
        Self(match by {
            Some(by) => utilnet::Edit::link_by(a, b, by),
            None => utilnet::Edit::link(a, b),
        })
    }
    #[staticmethod]
    #[pyo3(signature=(a,b,ends,*,by=None))]
    fn link_ends(
        a: String,
        b: String,
        ends: &Bound<'_, pyo3::types::PySequence>,
        by: Option<String>,
    ) -> PyResult<Self> {
        let pairs = parse_contacts(ends)?;
        Ok(Self(match by {
            Some(by) => utilnet::Edit::link_ends_by(a, b, pairs, by),
            None => utilnet::Edit::link_ends(a, b, pairs),
        }))
    }
    #[staticmethod]
    fn unlink(a: String, b: String) -> Self {
        Self(utilnet::Edit::Unlink(a, b))
    }
}
#[pyclass(module = "utilnet")]
struct MemoryStore(utilnet::MemoryStore);
#[pymethods]
impl MemoryStore {
    #[new]
    fn new() -> Self {
        Self(utilnet::MemoryStore::new())
    }
    #[getter]
    fn head(&self) -> PyResult<u64> {
        self.0.head().map_err(error)
    }
    fn apply(
        &mut self,
        py: Python<'_>,
        edits: Vec<PyRef<'_, Edit>>,
        effective_day: i32,
        base: u64,
    ) -> PyResult<u64> {
        let batch: Vec<_> = edits.iter().map(|e| e.0.clone()).collect();
        match py.detach(|| self.0.apply(&batch, effective_day, base)) {
            Ok(v) => Ok(v),
            Err(e @ StoreError::Conflict(_)) => {
                let err = Conflict::new_err(e.to_string());
                if let StoreError::Conflict(ids) = e {
                    err.value(py).setattr("ids", ids)?;
                }
                Err(err)
            }
            Err(e) => Err(error(e)),
        }
    }
    #[pyo3(signature=(day,known=None))]
    fn at(&self, py: Python<'_>, day: i32, known: Option<u64>) -> PyResult<Network> {
        let v = known.unwrap_or(self.head()?);
        py.detach(|| self.0.at(day, v)).map(Network).map_err(error)
    }
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("Error", m.py().get_type::<Error>())?;
    m.add("Conflict", m.py().get_type::<Conflict>())?;
    m.add_class::<Element>()?;
    m.add_class::<Network>()?;
    m.add_class::<InferenceScore>()?;
    m.add_class::<Nearest>()?;
    m.add_class::<EndSurvey>()?;
    m.add_class::<Edit>()?;
    m.add_class::<MemoryStore>()?;
    m.add_class::<Question>()?;
    m.add_class::<Feeder>()?;
    m.add_class::<Loop>()?;
    m.add_class::<Isolation>()?;
    m.add_class::<Hop>()
}
