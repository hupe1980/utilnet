//! Shared black-box contract for stores. Use a fresh, isolated network per [Case].
//! Use [verify] for a report or [Case::run_async] to drive an asynchronous adapter.
//! Test physical range exclusion and concurrent writers separately in the database.

use crate::{
    Basis, Coord, Day,
    Edit::{self, *},
    Element, Error, Evidence, Network, Reach, Role, Store, StoreError, Version,
};

/// The first mismatch in one isolated case. Adapter error payloads stay private.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Failure {
    /// Stable scenario name.
    pub case: &'static str,
    /// One-based request number, including head checks.
    pub step: usize,
    /// One of `head`, `apply`, `at` or `complete` (an extra reply).
    pub operation: &'static str,
    /// Expected observation and mismatch category or differing fixture field.
    pub detail: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} step {} ({}): {}", self.case, self.step, self.operation, self.detail)
    }
}
impl std::error::Error for Failure {}

/// A step with store-local versions already resolved.
#[derive(Debug)]
pub enum Request<'a> {
    /// Read the latest published revision.
    Head,
    /// Apply these edits on the given day against the given base.
    Apply(&'a [Edit], Day, Version),
    /// Read this day at the given revision.
    At(Day, Version),
}

/// A successful reply. Return failures directly as `Err(StoreError)`.
pub enum Reply {
    /// Result of a head read or successful apply.
    Version(Version),
    /// A snapshot with default reach.
    Snapshot(Box<Network>),
}

// Version references are ordinals of successful writes, never assumed backend version numbers.
enum Step {
    Head,
    Apply(Day, usize, Vec<Edit>, Option<StoreError>),
    At(Day, usize, Box<Network>),
    FutureRead,
    FutureWrite(Vec<Edit>),
}

/// State of one independent scenario. Loop until [Case::request] returns None.
pub struct Case {
    name: &'static str,
    steps: Vec<Step>,
    cursor: usize,
    versions: Vec<Version>,
}

impl Case {
    /// Stable scenario name for a test filter or failure report.
    pub fn name(&self) -> &'static str {
        self.name
    }
    /// The next operation. A failed comparison leaves this operation pending.
    pub fn request(&self) -> Option<Request<'_>> {
        // Successful bindings leave room for one future revision, even with gaps.
        let future = || self.versions.last().unwrap() + 1;
        Some(match self.steps.get(self.cursor)? {
            Step::Head => Request::Head,
            Step::Apply(day, k, batch, _) => Request::Apply(batch, *day, self.versions[*k]),
            Step::At(day, k, _) => Request::At(*day, self.versions[*k]),
            Step::FutureRead => Request::At(0, future()),
            Step::FutureWrite(batch) => Request::Apply(batch, 0, future()),
        })
    }

    /// Run the remaining steps against a synchronous store.
    pub fn run(mut self, store: &mut (impl Store + ?Sized)) -> Result<(), Failure> {
        while let Some(request) = self.request() {
            let reply = match request {
                Request::Head => store.head().map(Reply::Version),
                Request::Apply(batch, day, base) => store.apply(batch, day, base).map(Reply::Version),
                Request::At(day, v) => store.at(day, v).map(|n| Reply::Snapshot(Box::new(n))),
            };
            self.check(reply)?;
        }
        Ok(())
    }

    /// Drive the remaining steps with a callback that can borrow a mutable connection
    /// across awaits. The caller provides the runtime and a fresh store per case.
    pub async fn run_async(
        mut self,
        mut dispatch: impl AsyncFnMut(Request<'_>) -> Result<Reply, StoreError>,
    ) -> Result<(), Failure> {
        while let Some(request) = self.request() {
            let reply = dispatch(request).await;
            self.check(reply)?;
        }
        Ok(())
    }

    /// Check the observation and advance on success. A mismatch names the case, step
    /// and first different field. Backend diagnostic text stays private.
    pub fn check(&mut self, reply: Result<Reply, StoreError>) -> Result<(), Failure> {
        let failure =
            |operation, detail| Failure { case: self.name, step: self.cursor + 1, operation, detail };
        let Some(step) = self.steps.get(self.cursor) else {
            return Err(failure("complete", "already complete".into()));
        };
        let last = *self.versions.last().unwrap();
        let problem = match (step, reply) {
            (Step::Head, Ok(Reply::Version(v))) if v == last => None,
            (Step::Apply(_, _, _, None), Ok(Reply::Version(v))) if v > last && v < Version::MAX => {
                self.versions.push(v);
                None
            }
            (Step::At(_, _, expected), Ok(Reply::Snapshot(actual))) => difference(expected, *actual),
            (Step::Apply(_, _, _, Some(expected)), Err(actual))
                if canonical(actual.clone()) == canonical(expected.clone()) =>
            {
                None
            }
            (Step::FutureRead | Step::FutureWrite(_), Err(StoreError::UnknownVersion(_))) => None,
            (step, actual) => {
                let expected = match step {
                    Step::Head => "unchanged head".to_owned(),
                    Step::At(..) => "snapshot".into(),
                    Step::Apply(_, _, _, None) => "increasing version".into(),
                    Step::Apply(_, _, _, Some(e)) => format!("{e:?}"),
                    Step::FutureWrite(_) | Step::FutureRead => "UnknownVersion".into(),
                };
                let got = match actual {
                    Ok(Reply::Version(v)) => format!("version {v}"),
                    Ok(Reply::Snapshot(_)) => "snapshot".into(),
                    Err(e) => match e {
                        StoreError::Backend(_) => "backend failure",
                        StoreError::Invalid(_) => "Invalid",
                        StoreError::Empty => "Empty",
                        StoreError::DuplicateLink(..) => "DuplicateLink",
                        StoreError::MissingLink(..) => "MissingLink",
                        StoreError::Conflict(_) => "Conflict",
                        StoreError::UnknownVersion(_) => "UnknownVersion",
                    }
                    .into(),
                };
                Some(format!("expected {expected}, got {got}"))
            }
        };
        if let Some(msg) = problem {
            let operation = match step {
                Step::Head => "head",
                Step::At(..) | Step::FutureRead => "at",
                Step::Apply(..) | Step::FutureWrite(_) => "apply",
            };
            return Err(failure(operation, msg));
        }
        self.cursor += 1;
        Ok(())
    }
}

fn canonical(mut error: StoreError) -> StoreError {
    match &mut error {
        StoreError::DuplicateLink(a, b) | StoreError::MissingLink(a, b) if a.as_str() > b.as_str() => {
            std::mem::swap(a, b)
        }
        _ => {}
    }
    error
}

fn difference(expected: &Network, mut actual: Network) -> Option<String> {
    if actual.reach() != &Reach::new() {
        return Some("snapshot reach".into());
    }
    if expected.elements().count() != actual.elements().count() {
        return Some("element count".into());
    }
    for e in expected.elements() {
        let Some(a) = actual.element(&e.id) else {
            return Some(format!("missing element {:?}", e.id));
        };
        let field = if e.role != a.role {
            "role"
        } else if e.kind != a.kind {
            "kind"
        } else if e.shape != a.shape {
            "shape"
        } else if e.recorded_only != a.recorded_only {
            "recorded_only"
        } else if e.open != a.open {
            "open"
        } else if e.weight != a.weight {
            "weight"
        } else if e.feeder != a.feeder {
            "feeder"
        } else if e.length != a.length {
            "length"
        } else {
            continue;
        };
        return Some(format!("element {:?} {field}", e.id));
    }
    actual.set_reach(expected.reach().clone());
    if expected.iter_connections().ne(actual.iter_connections()) {
        return Some("connection pair or basis".into());
    }
    if expected.iter_connections().any(|c| expected.end_contacts(c.a, c.b) != actual.end_contacts(c.a, c.b)) {
        return Some("end contacts".into());
    }
    for line in expected.elements().filter(|e| e.role == Role::Line) {
        for end in [crate::LineEnd::Start, crate::LineEnd::End] {
            if expected.named_targets(&line.id, end) != actual.named_targets(&line.id, end) {
                return Some(format!("named targets for {:?} {end:?}", line.id));
            }
        }
    }
    if !actual.accepted().is_empty() {
        return Some("unexpected acceptance".into());
    }
    if !actual.separations().is_empty() {
        return Some("unexpected separation".into());
    }
    if expected.check() != actual.check() {
        return Some("questions".into());
    }
    for e in expected.elements() {
        let id = &e.id;
        if expected.path_to_source_with_basis(id) != actual.path_to_source_with_basis(id) {
            return Some(format!("path evidence for {id:?}"));
        }
        if expected.elements_behind(id) != actual.elements_behind(id)
            || expected.count_behind(id) != actual.count_behind(id)
        {
            return Some(format!("outage for {id:?}"));
        }
    }
    None
}

fn scenario(name: &'static str, steps: Vec<Step>) -> Case {
    let mut checked = vec![Step::Head];
    for step in steps {
        let write = matches!(step, Step::Apply(..) | Step::FutureWrite(_));
        checked.push(step);
        if write {
            checked.push(Step::Head);
        }
    }
    Case { name, steps: checked, cursor: 0, versions: vec![0] }
}

fn write(day: Day, base: usize, batch: Vec<Edit>) -> Step {
    Step::Apply(day, base, batch, None)
}
fn refuse(day: Day, base: usize, batch: Vec<Edit>, error: StoreError) -> Step {
    Step::Apply(day, base, batch, Some(error))
}
fn read(day: Day, version: usize, elements: &[&Element], links: &[(&str, &str)]) -> Step {
    let mut n = Network::new();
    for &e in elements {
        n.add(e.clone()).unwrap();
    }
    for &(a, b) in links {
        n.link(a, b).unwrap();
    }
    Step::At(day, version, Box::new(n))
}

/// Named portable cases. Every invocation starts with empty version bindings.
///
/// Future reads and writes probe one past the last returned version. The suite
/// checks the [StoreError::UnknownVersion] variant and ignores its payload.
pub fn cases() -> Vec<Case> {
    use crate::LineEnd::{End, Start};
    let point = |id: &str, kind: &str| Element::point(id, Role::Device, kind, Coord::new(0., 0.));
    let old = point("A", "old");
    let new = point("A", "new");
    let corrected = point("A", "corrected");
    let a = Element::point("A", Role::Source, "station", Coord::new(0., 0.));
    let b =
        Element::point("B", Role::Consumer, "house", Coord::new(10., 0.)).with_weight(3).with_feeder("west");
    let both = || write(0, 0, vec![Put(a.clone()), Put(b.clone())]);
    let link = || Edit::link("A", "B");
    let keys = ["a", "b|c", "a|b", "c"].map(|id| point(id, "joint"));
    let all = keys.iter().collect::<Vec<_>>();
    let cable = Element::line("L", "line", vec![Coord::new(1., 0.), Coord::new(10., 0.)]).with_length(9.);
    let mut inferred = Network::new();
    inferred.add(a.clone()).unwrap();
    inferred.add(cable.clone()).unwrap();
    inferred.set_reach(Reach::new().object("station", 2.));
    assert_eq!(
        inferred.basis("L", "A").unwrap(),
        Some(&Basis::Inferred(Evidence::NearObject { metres: 1. }))
    );
    let change_back = || vec![both(), write(1, 1, vec![Put(new.clone())]), write(1, 2, vec![Put(a.clone())])];
    let mut stale = change_back();
    stale.extend([
        refuse(2, 1, vec![link()], StoreError::Conflict(vec!["A".into()])),
        read(2, 3, &[&a, &b], &[]),
    ]);
    let mut independent = change_back();
    let changed = b.clone().with_open(true);
    independent.extend([write(2, 1, vec![Put(changed.clone())]), read(2, 4, &[&a, &changed], &[])]);
    let linked = &[("A", "B")];
    let line =
        |id: &str, y| Element::line(id, "strand", vec![Coord::new(0., y), Coord::new(5., y)]).recorded_only();
    let lines = [line("A", 0.), line("B", 10.)];
    let single = [(Start, End)];
    let both_ends = [(Start, End), (End, Start)];
    let snapshot = |version, ends: &[_]| {
        let mut net = Network::new();
        for e in &lines {
            net.add(e.clone()).unwrap();
        }
        net.link_ends_by("B", "A", ends, "survey").unwrap();
        Step::At(10, version, Box::new(net))
    };
    let ab = &[&a, &b];
    vec![
        scenario(
            "scheduled",
            vec![
                write(10, 0, vec![Put(old.clone())]),
                write(20, 1, vec![Put(new.clone())]),
                write(10, 2, vec![Put(corrected.clone())]),
                read(9, 3, &[], &[]),
                read(10, 2, &[&old], &[]),
                read(19, 3, &[&corrected], &[]),
                read(20, 3, &[&new], &[]),
                read(20, 1, &[&old], &[]),
                read(20, 0, &[], &[]),
            ],
        ),
        scenario(
            "link-life",
            vec![
                both(),
                write(5, 1, vec![link()]),
                refuse(3, 2, vec![Remove("A".into())], Error::UnknownId("A".into()).into()),
                read(3, 2, ab, &[]),
                read(5, 2, ab, linked),
                write(6, 2, vec![Remove("A".into())]),
                write(7, 3, vec![Put(a.clone())]),
                read(6, 2, ab, linked),
                read(6, 4, &[&b], &[]),
                read(7, 4, ab, &[]),
            ],
        ),
        scenario(
            "key",
            vec![
                write(0, 0, keys.iter().cloned().map(Put).collect()),
                write(1, 1, vec![Edit::link("a", "b|c"), Edit::link("a|b", "c")]),
                read(1, 2, &all, &[("a", "b|c"), ("a|b", "c")]),
                write(1, 2, vec![Unlink("b|c".into(), "a".into())]),
                read(1, 3, &all, &[("a|b", "c")]),
            ],
        ),
        scenario("stale", stale),
        scenario("disjoint", independent),
        scenario(
            "neighbour",
            vec![
                both(),
                write(1, 1, vec![link()]),
                write(2, 2, vec![Put(changed.clone())]),
                refuse(3, 2, vec![Remove("A".into())], StoreError::Conflict(vec!["B".into()])),
                read(3, 3, &[&a, &changed], linked),
                read(3, 2, ab, linked),
            ],
        ),
        scenario(
            "identity",
            vec![
                both(),
                write(0, 1, vec![Put(a.clone())]),
                write(0, 2, vec![Put(changed.clone())]),
                refuse(
                    0,
                    1,
                    vec![Put(b.clone()), link()],
                    StoreError::Conflict(vec!["A".into(), "B".into()]),
                ),
                read(0, 1, ab, &[]),
                read(0, 2, ab, &[]),
                read(0, 3, &[&a, &changed], &[]),
            ],
        ),
        scenario(
            "rejection",
            vec![
                both(),
                refuse(0, 1, vec![], StoreError::Empty),
                refuse(0, 1, vec![Edit::link("A", "C")], Error::UnknownId("C".into()).into()),
                refuse(
                    0,
                    1,
                    vec![Unlink("B".into(), "A".into())],
                    StoreError::MissingLink("A".into(), "B".into()),
                ),
                refuse(
                    0,
                    1,
                    vec![Put(new.clone()), Put(Element::line("bad", "l", vec![]))],
                    Error::Shape("bad".into()).into(),
                ),
                read(0, 1, ab, &[]),
                write(1, 1, vec![link()]),
                refuse(1, 2, vec![Edit::link("B", "A")], StoreError::DuplicateLink("A".into(), "B".into())),
                refuse(
                    1,
                    2,
                    vec![Put(Element::container("A", "duct", vec![Coord::new(0., 0.), Coord::new(1., 1.)]))],
                    Error::NotConnectable("A".into()).into(),
                ),
                Step::FutureRead,
                Step::FutureWrite(vec![Put(old.clone())]),
                read(1, 2, ab, linked),
                read(1, 1, ab, &[]),
            ],
        ),
        scenario(
            "unlink",
            vec![
                write(0, 0, vec![Put(a.clone()), Put(cable.clone()), Edit::link("L", "A")]),
                read(0, 1, &[&a, &cable], &[("A", "L")]),
                write(1, 1, vec![Unlink("A".into(), "L".into())]),
                Step::At(1, 2, Box::new(inferred)),
            ],
        ),
        scenario(
            "link-ended-by-later-removal",
            vec![
                both(),
                write(8, 1, vec![Remove("A".into())]),
                write(5, 2, vec![link()]),
                read(6, 2, ab, &[]),
                read(6, 3, ab, linked),
                read(8, 3, &[&b], &[]),
                read(9, 3, &[&b], &[]),
                // A join against visible elements can hide a link that never expired.
                write(10, 3, vec![Put(a.clone())]),
                read(10, 4, ab, &[]),
            ],
        ),
        scenario(
            "gap",
            vec![
                write(2, 0, vec![Put(old.clone())]),
                write(6, 1, vec![Remove("A".into())]),
                write(10, 2, vec![Put(new.clone())]),
                write(4, 3, vec![Put(corrected.clone())]),
                write(8, 4, vec![Put(a.clone())]),
                read(5, 5, &[&corrected], &[]),
                read(6, 5, &[], &[]),
                read(7, 5, &[], &[]),
                read(8, 4, &[], &[]),
                read(8, 5, &[&a], &[]),
                read(10, 5, &[&new], &[]),
            ],
        ),
        named_history(),
        record_export(),
        scenario(
            "link-details",
            vec![
                write(0, 0, lines.iter().cloned().map(Put).collect()),
                write(10, 1, vec![Edit::link_ends_by("B", "A", single, "survey")]),
                refuse(5, 2, vec![Put(old.clone())], Error::InvalidContacts("B".into(), "A".into()).into()),
                refuse(10, 2, vec![Edit::link("A", "B")], StoreError::DuplicateLink("A".into(), "B".into())),
                write(
                    10,
                    2,
                    vec![Unlink("A".into(), "B".into()), Edit::link_ends_by("B", "A", both_ends, "survey")],
                ),
                snapshot(2, &single),
                snapshot(3, &both_ends),
                refuse(11, 3, vec![Put(old.clone())], Error::InvalidContacts("A".into(), "B".into()).into()),
                write(12, 3, vec![Remove("A".into()), Put(lines[0].clone()), Edit::link("A", "B")]),
                read(12, 4, &[&lines[0], &lines[1]], &[("A", "B")]),
            ],
        ),
    ]
}

fn record_export() -> Case {
    use crate::LineEnd::{End, Start};
    let mut net = Network::new();
    let line = |id: &str, y| Element::line(id, "line", vec![Coord::new(0., y), Coord::new(10., y)]);
    let a = Element::point("A", Role::Source, "station", Coord::new(0., 0.));
    let b = Element::point("B", Role::Device, "point", Coord::new(15., 0.));
    for element in
        [line("Z", 20.).recorded_only(), line("L", 0.), line("X", 10.).recorded_only(), b.clone(), a]
    {
        net.add(element).unwrap();
    }
    net.link_ends_by("Z", "X", &[(End, Start)], "survey").unwrap();
    net.name_end("L", End, "B", "to").unwrap();
    net.name_end("L", Start, "B", "from").unwrap();
    net.link_by("L", "B", "").unwrap();
    let clear = Edit::clear_names("L", End);
    let initial = net.record_edits();
    let mut steps = vec![
        write(0, 0, initial),
        Step::At(0, 1, Box::new(net.clone())),
        write(1, 1, vec![Put(b)]),
        refuse(2, 1, vec![clear.clone(), clear.clone()], StoreError::Conflict(vec!["B".into()])),
        write(2, 2, vec![clear.clone(), Edit::name_end("L", End, "A", "replacement"), clear]),
    ];
    net.clear_names("L", End).unwrap();
    steps.push(Step::At(2, 3, Box::new(net)));
    scenario("record-export", steps)
}

fn named_history() -> Case {
    use crate::LineEnd::End;
    let line = Element::line("L", "line", vec![Coord::new(0., 0.), Coord::new(10., 0.)]);
    let a = Element::point("A", Role::Consumer, "house", Coord::new(10., 0.));
    let b = Element::point("B", Role::Source, "station", Coord::new(15., 0.));
    let name = || Edit::name_end("L", End, "B", "to");
    let clear = || Edit::clear_names("L", End);
    let at = |v, targets: &[&str], linked| {
        let mut net = Network::new();
        for e in [&line, &b, &a] {
            net.add(e.clone()).unwrap();
        }
        for target in targets {
            net.name_end("L", End, target, "to").unwrap();
        }
        if linked {
            net.link("L", "A").unwrap();
        }
        Step::At(10, v, Box::new(net))
    };
    let invalid = |id: &str| StoreError::Invalid(Error::InvalidReference(id.into()));
    scenario(
        "named-ends",
        vec![
            write(0, 0, vec![Put(line.clone()), Put(a.clone()), Put(b.clone())]),
            refuse(1, 1, vec![Edit::name_end("L", End, "?", "to")], Error::UnknownId("?".into()).into()),
            refuse(1, 1, vec![Put(line.clone().recorded_only()), name()], invalid("L")),
            refuse(1, 1, vec![Put(b.clone().recorded_only()), name()], invalid("B")),
            write(10, 1, vec![Edit::name_end("L", End, "B", "z"), name()]),
            refuse(5, 2, vec![Put(b.clone().recorded_only())], invalid("B")),
            refuse(10, 2, vec![Put(line.clone().recorded_only())], invalid("L")),
            read(9, 2, &[&line, &a, &b], &[]),
            at(2, &["B"], false),
            write(10, 2, vec![Edit::link("L", "A")]),
            at(3, &["B"], true),
            write(10, 3, vec![Unlink("L".into(), "A".into())]),
            at(4, &["B"], false),
            write(10, 4, vec![Edit::name_end("L", End, "A", "to")]),
            at(5, &["B", "A"], false),
            write(10, 5, vec![Put(b.clone())]),
            refuse(10, 5, vec![clear()], StoreError::Conflict(vec!["B".into()])),
            write(10, 6, vec![clear(), name()]),
            refuse(10, 6, vec![Put(a.clone())], StoreError::Conflict(vec!["A".into()])),
            at(7, &["B"], false),
            write(10, 7, vec![Remove("B".into()), Put(b.clone())]),
            refuse(10, 7, vec![Put(line.clone())], StoreError::Conflict(vec!["L".into()])),
            at(8, &[], false),
            at(2, &["B"], false),
        ],
    )
}

/// Run every case in order. Collect the first mismatch per failing case.
/// The factory must return a fresh isolated store for every invocation.
pub fn verify<S: Store>(mut fresh: impl FnMut() -> S) -> Result<(), Vec<Failure>> {
    let failures: Vec<_> = cases().into_iter().filter_map(|case| case.run(&mut fresh()).err()).collect();
    if failures.is_empty() { Ok(()) } else { Err(failures) }
}

/// Exercise a factory. Panics on a contract violation, for use from a test.
///
/// ```
/// utilnet::conformance::run(utilnet::MemoryStore::new);
/// ```
pub fn run<S: Store>(fresh: impl FnMut() -> S) {
    if let Err(failures) = verify(fresh) {
        panic!("{}", failures.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"));
    }
}
