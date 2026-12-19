//! Build utility network topology from GIS geometry, inspect connection evidence and trace supply paths.
//!
//! Use projected coordinates in metres. A [survey](Network::survey) measures gaps at line ends.
//! Set a [reach](Reach) per kind of object and record known connections with [Network::link].
//! Recorded links take priority over [named references](Network::name_end), then geometry.
//! Page through ambiguous ends with [Network::check_window].
//!
//! Trace the result with [Network::path_to_source_with_basis], identify affected customers
//! with [Network::consumers_behind] or preview a joint cut with [Network::isolation].
//! Use [MemoryStore] to trace a historical snapshot.
//!
//! ```
//! use utilnet::{Coord, Element, Network, Reach, Role};
//!
//! let mut net = Network::new();
//! net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
//! net.add(Element::line("C1", "cable", vec![Coord::new(1.2, 0.0), Coord::new(80.0, 0.0)]))?;
//! net.add(Element::point("H1", Role::Consumer, "house", Coord::new(80.0, 0.0)))?;
//!
//! // A station is reached within 2 m of its point, a house only by touch.
//! net.set_reach(Reach::new().object("station", 2.0));
//! assert!(net.check().is_empty());
//! assert_eq!(net.consumers_behind("C1")?, ["H1"]);
//! assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
//! assert!(net.feeders()[0].is_complete());
//! # Ok::<(), utilnet::Error>(())
//! ```
//!
//! Answers are independent of insertion order. Inference cost depends on the density of nearby candidates.
//!
//! # The calls
//!
//! | Step | Call |
//! |---|---|
//! | Build | [`Network::add`] with [`Element::point`], [`Element::line`], [`Element::container`] |
//! | Measure | [`Network::survey`] measures gaps by object kind |
//! | Resolve | [`Network::name_end`] and [`Network::named_targets`] for field references, [`Element::recorded_only`] for isolated terminals |
//! | Inspect | [`Network::path`], [`Network::path_with_basis`], [`Network::loops`], [`Network::bypassed_open_points`] |
//! | Infer | [`Network::set_reach`]: a [`Reach`] per kind of object, [sites](Reach::sites) (listed by [`Network::sites`]), kinds lines pass [through](Reach::through) |
//! | Joints | [`Network::link_ends`], [`Network::link_ends_by`], [`Network::end_contacts`] |
//! | Record | [`Network::link`], [`Network::link_by`] for connections, [`Network::place`] for containment |
//! | Evaluate | [`Network::score`] compares inferred pairs with independent reference labels |
//! | Ask | [`Network::check`], [`Network::check_limit`], [`Network::check_window`] for pages in priority order |
//! | Answer | [`Network::accept`], [`Network::separate`], [`Network::set_open`]; saved with [`Network::accepted`] and [`Network::separations`] |
//! | Trace | [`Network::sources_of`], [`Network::path_to_source`], [`Network::consumers_behind`], [`Network::count_behind`] |
//! | Preview | [`Network::isolation`] for a boundary, joint loss or surviving supply route |
//! | Explain | [`Network::basis`], [`Network::path_to_source_with_basis`], [`Network::elements_behind`] |
//! | History | [`Network::record_edits`], [`Store`], [`MemoryStore`], [`conformance::run`], [`conformance::verify`] |
//! | Draw | [`Network::schematic`] |
//! | Hand on | [`Network::feeders`]: each [`Feeder`] with its sources, elements and open points |
//!
//! The [guide](https://hupe1980.github.io/utilnet/) explains the model, every question and the guarantees.
//!
//! # Coordinates and I/O
//!
//! Coordinates are metres in a projected system, such as ETRS89 / UTM. The core performs no I/O.
//!
//! # Feature flags
//!
//! - `serde`: `Serialize` and `Deserialize` for model data and edits. Roles use lowercase wire names.
//!   [Connection] and [Hop] serialize with flat `basis` and `evidence` tags. Optional fields such as
//!   `by` and `at` are omitted when absent. Borrowed hops are output only.

#![doc(
    html_logo_url = "https://hupe1980.github.io/utilnet/favicon.svg",
    html_favicon_url = "https://hupe1980.github.io/utilnet/favicon.svg"
)]

mod answer;
mod check;
pub mod conformance;
mod connect;
mod feeder;
mod geom;
mod index;
mod isolation;
pub use isolation::Isolation;
mod layout;
mod rings;
pub use rings::Loop;
mod score;
pub use score::{InferenceScore, ScoreError};
mod store;
pub use store::{Day, Edit, LinkRecord, MemoryStore, Store, StoreError, Version};
pub use trace::Hop;
mod survey;
mod trace;

pub use check::{Ambiguity, Language, Question, QuestionKind, Review};
pub use connect::{Basis, CANDIDATES, Evidence, Reach, TOUCH};
pub use feeder::Feeder;
pub use survey::{EndSurvey, LineEnd, Near, Nearest, SURVEY_MAX};

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::OnceLock;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use connect::Inference;
use index::Index;

/// The README's and the site's examples, run as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../site/includes/snippet-connect.md")]
#[doc = include_str!("../site/includes/snippet-trace.md")]
#[doc = include_str!("../site/content/docs/getting-started.md")]
#[doc = include_str!("../site/content/docs/connections.md")]
#[doc = include_str!("../site/content/docs/questions.md")]
#[doc = include_str!("../site/content/docs/records.md")]
#[doc = include_str!("../site/content/docs/answers.md")]
#[doc = include_str!("../site/content/docs/tracing-and-feeders.md")]
#[doc = include_str!("../site/content/docs/guarantees.md")]
struct DocumentedExamples;

/// A position in metres, east and north, in a projected coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Coord {
    /// East.
    pub x: f64,
    /// North.
    pub y: f64,
}

impl Coord {
    /// A position from east and north in metres.
    pub const fn new(x: f64, y: f64) -> Coord {
        Coord { x, y }
    }

    /// The distance to another position in metres.
    pub fn distance(self, other: Coord) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// What an element does in the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum Role {
    /// Feeds the network: a substation, a fibre exchange or point of presence, a gas station.
    Source,
    /// Joins or switches lines: a cabinet, distributor, joint, splitter, valve.
    Device,
    /// Takes from the network: a house connection, a meter, an end user.
    Consumer,
    /// Carries between them: a cable, fibre, pipe or radio link.
    Line,
    /// Holds members without joining them, such as a duct or splice closure.
    Container,
}

/// The geometry of an element. With `serde`, the key is `point` or `line`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Shape {
    /// Sources, devices, consumers and point containers.
    Point(Coord),
    /// Lines and containers, from one end to the other.
    Line(Vec<Coord>),
}

/// An element of the network.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Element {
    /// The id from the source data, so that a question can be found again there.
    pub id: String,
    /// What the element does.
    pub role: Role,
    /// The kind in the source's own words, such as `station`, `GF-Vt` or `NAYY 4x150`. [`Reach`] is set per kind.
    pub kind: String,
    /// Where it is.
    pub shape: Shape,
    /// An open point: a switch, fuse or valve that is open. Tracing reaches it and stops there.
    pub open: bool,
    /// Only recorded links can join this element. Useful for independent terminals at the same place.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "std::ops::Not::not"))]
    pub recorded_only: bool,
    /// The recorded length in metres, if the source states one.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub length: Option<f64>,
    /// The feeder the source data say the element belongs to, such as `Nord/3`: a second opinion that
    /// [`check`](Network::check) compares with the trace. Ignored on sources, open elements and containers.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub feeder: Option<String>,
    /// How many end users a consumer stands for, such as the flats behind one house connection: what questions and
    /// [`count_behind`](Network::count_behind) count. 1 unless set; ignored on everything but consumers.
    #[cfg_attr(feature = "serde", serde(default = "one", skip_serializing_if = "is_one"))]
    pub weight: u32,
}

#[cfg(feature = "serde")]
fn one() -> u32 {
    1
}

#[cfg(feature = "serde")]
fn is_one(w: &u32) -> bool {
    *w == 1
}

impl Element {
    /// Check that the shape fits the role and all coordinates are in range.
    /// This performs the same geometry checks as [Network::add] without inserting anything.
    pub fn validate(&self) -> Result<(), Error> {
        let fits = match (&self.shape, self.role) {
            (Shape::Point(c), Role::Source | Role::Device | Role::Consumer | Role::Container) => finite(*c),
            (Shape::Line(points), Role::Line | Role::Container) => {
                points.len() >= 2 && points.iter().all(|c| finite(*c))
            }
            _ => false,
        };
        if !fits {
            return Err(Error::Shape(self.id.clone()));
        }
        Ok(())
    }

    /// A source, device, consumer or container at a point.
    pub fn point(id: impl Into<String>, role: Role, kind: impl Into<String>, at: Coord) -> Element {
        Element {
            id: id.into(),
            role,
            kind: kind.into(),
            shape: Shape::Point(at),
            open: false,
            recorded_only: false,
            length: None,
            feeder: None,
            weight: 1,
        }
    }

    /// A line (cable, pipe, link) along these points.
    pub fn line(id: impl Into<String>, kind: impl Into<String>, points: Vec<Coord>) -> Element {
        Element {
            id: id.into(),
            role: Role::Line,
            kind: kind.into(),
            shape: Shape::Line(points),
            open: false,
            recorded_only: false,
            length: None,
            feeder: None,
            weight: 1,
        }
    }

    /// A container (duct, trench) along these points.
    pub fn container(id: impl Into<String>, kind: impl Into<String>, points: Vec<Coord>) -> Element {
        Element { role: Role::Container, ..Element::line(id, kind, points) }
    }

    /// Exclude this element from spatial and named inference, including the end survey.
    pub fn recorded_only(mut self) -> Self {
        self.recorded_only = true;
        self
    }

    /// Marks the element as an open point.
    pub fn with_open(mut self, open: bool) -> Element {
        self.open = open;
        self
    }

    /// Sets the recorded length in metres.
    pub fn with_length(mut self, metres: f64) -> Element {
        self.length = Some(metres);
        self
    }

    /// Sets how many end users a consumer stands for: six flats behind one house connection count six.
    pub fn with_weight(mut self, weight: u32) -> Element {
        self.weight = weight;
        self
    }

    /// Sets the feeder the source data state for this element, such as a station and feeder number.
    pub fn with_feeder(mut self, label: impl Into<String>) -> Element {
        self.feeder = Some(label.into());
        self
    }

    /// The two ends of a line-shaped element. Points return `None`.
    pub fn ends(&self) -> Option<[Coord; 2]> {
        match &self.shape {
            Shape::Line(points) => Some([*points.first()?, *points.last()?]),
            Shape::Point(_) => None,
        }
    }
}

/// A connection between two elements, and how it is known.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Connection {
    /// One element: the one whose id sorts first.
    pub a: String,
    /// The other.
    pub b: String,
    /// How the connection is known.
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub basis: Basis,
}

/// A borrowed [Connection] in the same id order and with the same serialized fields.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ConnectionRef<'a> {
    /// The smaller id.
    pub a: &'a str,
    /// The larger id.
    pub b: &'a str,
    /// Recorded attribution or inference evidence.
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub basis: &'a Basis,
}

/// What the network refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An element with this id is already there.
    DuplicateId(String),
    /// No element has this id.
    UnknownId(String),
    /// The shape does not fit the role: a point for a line, a line of fewer than two points, a coordinate that is not
    /// a plausible number of metres (finite, within 100,000 km).
    Shape(String),
    /// Containers hold members; they are not joined.
    NotConnectable(String),
    /// An isolation target must be a closed line.
    InvalidTarget(String),
    /// An isolation control must be a closed device that does not split a continuous line.
    InvalidControl(String),
    /// An invalid end, target or field for a named connection.
    InvalidReference(String),
    /// A recorded end mapping needs two lines and one or two one-to-one end pairs.
    InvalidContacts(String, String),
    /// An element cannot be joined to itself or placed in itself.
    ToItself(String),
    /// Placing it there would make an element lie in itself.
    PlacementCycle(String, String),
    /// The current [`check`](Network::check) asks no question with this id, accepted ones included: a typo, or one
    /// the data no longer raise.
    UnknownQuestion(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::DuplicateId(id) => write!(f, "{}: id given twice", Shown(id)),
            Error::UnknownId(id) => write!(f, "{}: no such element", Shown(id)),
            Error::Shape(id) => write!(f, "{}: shape does not fit the role", Shown(id)),
            Error::InvalidTarget(id) => write!(f, "{}: expected a closed line", Shown(id)),
            Error::InvalidControl(id) => {
                write!(f, "{}: expected a closed device outside a continuous line", Shown(id))
            }
            Error::NotConnectable(id) => {
                write!(f, "{}: a container holds members and is not joined", Shown(id))
            }
            Error::InvalidContacts(a, b) => write!(
                f,
                "{} and {}: expected two lines and one or two end pairs with no repeated side",
                Shown(a),
                Shown(b)
            ),
            Error::InvalidReference(id) => write!(f, "{}: invalid named reference", Shown(id)),
            Error::ToItself(id) => write!(f, "{}: refers to itself", Shown(id)),
            Error::PlacementCycle(inner, outer) => {
                write!(f, "{} in {}: an element would lie in itself", Shown(inner), Shown(outer))
            }
            Error::UnknownQuestion(id) => write!(f, "{}: no such question in the current check", Shown(id)),
        }
    }
}

impl std::error::Error for Error {}

/// Text from the source data, with control characters escaped so that it cannot rewrite a terminal or forge a log line.
pub(crate) struct Shown<'a>(pub(crate) &'a str);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.0.chars() {
            if c.is_control() {
                write!(f, "{}", c.escape_default())?;
            } else {
                fmt::Write::write_char(f, c)?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub(crate) a: usize,
    pub(crate) b: usize,
    pub(crate) basis: Basis,
}

/// The network: elements, their connections and where lines lie.
///
/// Inferred connections follow the elements, the recorded connections, the answers and the [`Reach`]: there is no
/// step to run, and every read reflects every change before it.
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub(crate) elements: Vec<Element>,
    pub(crate) by_id: HashMap<String, usize>,
    /// Recorded connections.
    pub(crate) links: Vec<Link>,
    /// (smaller index, larger index) → position in `links`.
    pub(crate) pairs: HashMap<(usize, usize), usize>,
    /// Recorded contact masks keyed by ascending element id, independent of insertion order.
    pub(crate) recorded_contacts: HashMap<(usize, usize), u8>,
    pub(crate) names: std::collections::BTreeMap<(usize, LineEnd), std::collections::BTreeMap<usize, String>>,
    parents: HashMap<usize, BTreeSet<usize>>,
    children: HashMap<usize, BTreeSet<usize>>,
    /// The ids of accepted questions.
    pub(crate) accepted: BTreeSet<String>,
    /// Pairs (smaller index, larger index) answered as not joined.
    pub(crate) apart: BTreeSet<(usize, usize)>,
    pub(crate) reach: Reach,
    /// What inference found in the current state, built on first use; open states do not change it.
    inference: OnceLock<Inference>,
    /// The trace index of the current state, built on first use and dropped on every change.
    cache: OnceLock<Index>,
}

impl Network {
    /// An empty network.
    pub fn new() -> Network {
        Network::default()
    }

    /// Adds an element.
    pub fn add(&mut self, element: Element) -> Result<(), Error> {
        if self.by_id.contains_key(&element.id) {
            return Err(Error::DuplicateId(element.id));
        }
        element.validate()?;
        self.changed();
        self.by_id.insert(element.id.clone(), self.elements.len());
        self.elements.push(element);
        Ok(())
    }

    /// The element with this id.
    pub fn element(&self, id: &str) -> Option<&Element> {
        self.by_id.get(id).map(|&i| &self.elements[i])
    }

    /// Every element, in the order added.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.elements.iter()
    }

    pub(crate) fn index_of(&self, id: &str) -> Result<usize, Error> {
        self.by_id.get(id).copied().ok_or_else(|| Error::UnknownId(id.to_string()))
    }

    /// The trace index of the current state.
    pub(crate) fn index(&self) -> &Index {
        self.cache.get_or_init(|| Index::build(self))
    }

    /// What inference finds in the current state.
    pub(crate) fn inference(&self) -> &Inference {
        self.inference.get_or_init(|| connect::infer(self))
    }

    /// Forgets everything derived from the current state.
    pub(crate) fn changed(&mut self) {
        self.inference.take();
        self.cache.take();
    }

    /// Forgets what depends on open states: everything but inference.
    pub(crate) fn switched(&mut self) {
        self.cache.take();
    }

    /// Sets how connections are inferred from the drawing; every later answer follows it.
    ///
    /// A new network infers by touch only, as [`Reach::new`]. Each end of each line is joined by the strongest
    /// evidence, in this order:
    ///
    /// 1. **Recorded:** a connection from [`link`](Network::link) at this end; the end is left alone.
    /// 2. **Named:** one target from [`Network::name_end`]. Competing targets raise a question.
    /// 3. **Touch:** exactly one point within [`TOUCH`], or points of one [site](Reach::sites) (then all of it); if
    ///    there is none, every end of another line within it (up to [`CANDIDATES`]).
    /// 4. **Near an object:** exactly one object of a kind with a reach within that reach, or objects of one site
    ///    (then all of it).
    /// 5. **Near another line:** exactly one other line within [`Reach::lines`], if set.
    /// 6. Otherwise a question: several candidates, or none. Read them with [`check`](Network::check).
    ///
    /// Points of a kind lines pass through ([`Reach::through`]) join every line they lie on, and tracing reads such a
    /// line as its pieces between them. Pairs answered as not
    /// joined with [`separate`](Network::separate) are no candidates anywhere. A line that merely crosses another
    /// is not joined to it.
    ///
    /// Inference runs on the first read after a change and is kept until the next one; the result does not depend
    /// on the order in which elements were added, and the work grows with the number of elements, not with the
    /// length of the lines.
    pub fn set_reach(&mut self, reach: Reach) {
        self.changed();
        self.reach = reach;
    }

    /// How connections are inferred.
    pub fn reach(&self) -> &Reach {
        &self.reach
    }

    /// Records a connection the source data state, such as an explicit terminal pair or an answer to
    /// a [`Question`].
    ///
    /// Recorded links take priority over names and geometry at the covered end.
    /// Linking lifts a [separation](Network::separate) and clears earlier attribution
    /// and end matches for the pair. Use [Self::link_by] to include the recorder.
    pub fn link(&mut self, a: &str, b: &str) -> Result<(), Error> {
        self.record(a, b, None)
    }

    /// Records a connection, as [`link`](Network::link), with who or what recorded it, such as `export` or
    /// `answer:ana`: [`Basis::Recorded`] carries it. The later link of a pair sets it.
    ///
    /// ```
    /// use utilnet::{Basis, Coord, Element, Network, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(50.0, 0.0)]))?;
    /// net.add(Element::point("K1", Role::Device, "cabinet", Coord::new(52.0, 0.0)))?;
    /// net.link_by("C1", "K1", "answer:ana")?;
    /// assert_eq!(net.connections()[0].basis, Basis::Recorded { by: Some("answer:ana".into()) });
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn link_by(&mut self, a: &str, b: &str, by: impl Into<String>) -> Result<(), Error> {
        self.record(a, b, Some(by.into()))
    }

    fn record(&mut self, a: &str, b: &str, by: Option<String>) -> Result<(), Error> {
        let (i, j) = self.pair(a, b)?;
        self.record_pair(i, j, by, None);
        Ok(())
    }

    fn record_pair(&mut self, i: usize, j: usize, by: Option<String>, contacts: Option<u8>) {
        self.changed();
        let key = (i.min(j), i.max(j));
        self.apart.remove(&key);
        if let Some(mask) = contacts {
            self.recorded_contacts.insert(self.contact_key(i, j), mask);
        } else if !self.recorded_contacts.is_empty() {
            self.recorded_contacts.remove(&self.contact_key(i, j));
        }
        let basis = Basis::Recorded { by };
        match self.pairs.get(&key) {
            Some(&k) => self.links[k].basis = basis,
            None => {
                self.pairs.insert(key, self.links.len());
                self.links.push(Link { a: i, b: j, basis });
            }
        }
    }

    /// Recorded connections, then inferred ones.
    pub(crate) fn all_links(&self) -> impl Iterator<Item = &Link> {
        self.links.iter().chain(&self.inference().links)
    }

    /// Two different elements that can be joined.
    pub(crate) fn pair(&self, a: &str, b: &str) -> Result<(usize, usize), Error> {
        let (i, j) = (self.index_of(a)?, self.index_of(b)?);
        for k in [i, j] {
            if self.elements[k].role == Role::Container {
                return Err(Error::NotConnectable(self.elements[k].id.clone()));
            }
        }
        if i == j {
            return Err(Error::ToItself(a.to_string()));
        }
        Ok((i, j))
    }

    /// Removes the connection between a pair, if there is one.
    pub(crate) fn unjoin(&mut self, a: usize, b: usize) {
        let Some(k) = self.pairs.remove(&(a.min(b), a.max(b))) else { return };
        self.recorded_contacts.remove(&self.contact_key(a, b));
        self.links.swap_remove(k);
        if let Some(moved) = self.links.get(k) {
            self.pairs.insert((moved.a.min(moved.b), moved.a.max(moved.b)), k);
        }
    }

    /// Number of recorded and inferred connections. Constant time after inference, without sorting.
    pub fn connection_count(&self) -> usize {
        self.links.len() + self.inference().links.len()
    }

    /// Borrow connections in endpoint id order. The first traversal sorts one index per
    /// connection. Later traversals reuse that order until the topology changes.
    /// For direct access to a page, use [Self::connection_window].
    pub fn iter_connections(&self) -> impl ExactSizeIterator<Item = ConnectionRef<'_>> + DoubleEndedIterator {
        self.connection_window(0, usize::MAX)
    }

    /// Borrow up to `limit` connections starting at zero-based `offset`.
    /// An empty window skips sorting. Once ordered, seeking to any offset is constant time.
    pub fn connection_window(
        &self,
        offset: usize,
        limit: usize,
    ) -> impl ExactSizeIterator<Item = ConnectionRef<'_>> + DoubleEndedIterator {
        let count = if limit == 0 { 0 } else { self.connection_count() };
        let window = if offset >= count {
            &[][..]
        } else {
            &self.connection_order()[offset..offset.saturating_add(limit).min(count)]
        };
        window.iter().map(|&i| {
            let (a, b, basis) = self.ordered_link(self.inference(), i);
            ConnectionRef { a: &self.elements[a].id, b: &self.elements[b].id, basis }
        })
    }

    fn ordered_link<'a>(&'a self, inferred: &'a Inference, i: usize) -> (usize, usize, &'a Basis) {
        let link = if i < self.links.len() { &self.links[i] } else { &inferred.links[i - self.links.len()] };
        if inferred.rank[link.a] < inferred.rank[link.b] {
            (link.a, link.b, &link.basis)
        } else {
            (link.b, link.a, &link.basis)
        }
    }

    fn connection_order(&self) -> &[usize] {
        let inferred = self.inference();
        let rank = &inferred.rank;
        inferred.connection_order.get_or_init(|| {
            let mut offsets: Vec<_> = (0..self.connection_count()).collect();
            offsets.sort_unstable_by_key(|&i| {
                let (a, b, _) = self.ordered_link(inferred, i);
                (rank[a], rank[b])
            });
            offsets
        })
    }

    /// Every connection, recorded and inferred, sorted by the ids of its two elements.
    /// Use [Self::iter_connections] to borrow the same rows.
    pub fn connections(&self) -> Vec<Connection> {
        self.iter_connections()
            .map(|c| Connection { a: c.a.to_owned(), b: c.b.to_owned(), basis: c.basis.clone() })
            .collect()
    }

    /// The sites: points within the [site distance](Reach::sites) of each other, two to [`CANDIDATES`] each, members
    /// by id, ordered by their first member. Empty unless sites are set.
    ///
    /// ```
    /// use utilnet::{Coord, Element, Network, Reach, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::point("PoP", Role::Source, "pop", Coord::new(0.0, 0.0)))?;
    /// net.add(Element::point("OLT", Role::Device, "olt", Coord::new(0.002, 0.0)))?;
    /// net.set_reach(Reach::new().sites(0.01));
    /// assert_eq!(net.sites(), [["OLT", "PoP"]]);
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn sites(&self) -> Vec<Vec<&str>> {
        let sites = &self.inference().sites;
        sites.iter().map(|s| s.iter().map(|&i| self.elements[i].id.as_str()).collect()).collect()
    }

    /// Direct neighbours, shared by review, tracing and layout across switch changes.
    pub(crate) fn adjacency(&self) -> &[Vec<usize>] {
        let inferred = self.inference();
        inferred.adjacency.get_or_init(|| {
            let n = self.elements.len();
            let rank = &inferred.rank;
            let mut adjacent = vec![Vec::new(); n];
            for l in self.all_links() {
                adjacent[l.a].push(l.b);
                adjacent[l.b].push(l.a);
            }
            for list in &mut adjacent {
                list.sort_unstable_by_key(|&j| rank[j]);
                list.dedup();
            }
            adjacent
        })
    }

    /// The elements joined to this one, by id, with how each connection is known.
    /// After the first lookup, work is proportional to the number of neighbours.
    pub fn neighbours(&self, id: &str) -> Result<Vec<(&str, &Basis)>, Error> {
        let i = self.index_of(id)?;
        Ok(self.adjacency()[i]
            .iter()
            .map(|&j| {
                let basis = self.basis_at(i, j).expect("adjacency comes from connections");
                (self.elements[j].id.as_str(), basis)
            })
            .collect())
    }

    /// Records that `inner` lies in `outer`: a cable in a duct, a duct in a trench or in a larger duct.
    ///
    /// Any element can hold members. Placing a terminal in a device or a strand in a line
    /// leaves all connections unchanged. Multiple parents are allowed.
    pub fn place(&mut self, inner: &str, outer: &str) -> Result<(), Error> {
        let (i, o) = (self.index_of(inner)?, self.index_of(outer)?);
        if i == o {
            return Err(Error::ToItself(inner.to_string()));
        }
        if self.within_indices(o).contains(&i) {
            return Err(Error::PlacementCycle(inner.to_string(), outer.to_string()));
        }
        self.parents.entry(i).or_default().insert(o);
        self.children.entry(o).or_default().insert(i);
        Ok(())
    }

    /// What lies directly in an element, by id.
    pub fn contents(&self, outer: &str) -> Result<Vec<&str>, Error> {
        let o = self.index_of(outer)?;
        let mut out: Vec<&str> =
            self.children.get(&o).into_iter().flatten().map(|&k| self.elements[k].id.as_str()).collect();
        out.sort_unstable();
        Ok(out)
    }

    /// Every element it lies in, directly or through others, nearest first: the duct, then the trench around
    /// it.
    pub fn within(&self, inner: &str) -> Result<Vec<&str>, Error> {
        let i = self.index_of(inner)?;
        Ok(self.within_indices(i).into_iter().map(|k| self.elements[k].id.as_str()).collect())
    }

    /// Breadth first outwards, each ring sorted by id.
    fn within_indices(&self, i: usize) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        if !self.parents.contains_key(&i) {
            return out;
        }
        let mut seen = std::collections::HashSet::new();
        let mut ring = vec![i];
        while !ring.is_empty() {
            let mut next: Vec<usize> = Vec::new();
            for k in ring {
                for &outer in self.parents.get(&k).into_iter().flatten() {
                    if seen.insert(outer) {
                        next.push(outer);
                    }
                }
            }
            next.sort_by(|a, b| self.elements[*a].id.cmp(&self.elements[*b].id));
            out.extend_from_slice(&next);
            ring = next;
        }
        out
    }
}

/// Coordinates beyond 100,000 km are not metres of any projected system on Earth.
pub(crate) const LIMIT: f64 = 1e8;

fn finite(c: Coord) -> bool {
    c.x.abs() <= LIMIT && c.y.abs() <= LIMIT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_order_follows_swaps_and_clones() {
        let mut n = Network::new();
        for (i, id) in ["Z", "C", "A", "B"].iter().enumerate() {
            n.add(Element::point(*id, Role::Device, "joint", Coord::new(i as f64, 0.))).unwrap();
        }
        n.link("Z", "C").unwrap();
        n.link("B", "Z").unwrap();
        n.link("A", "Z").unwrap();
        n.add(Element::line("L", "line", vec![Coord::new(0., 0.), Coord::new(0., 10.)])).unwrap();
        assert_eq!(n.connection_window(0, 0).len(), 0);
        assert!(n.inference.get().is_none());
        assert_eq!(n.connection_count(), 4);
        assert_eq!(n.connection_window(usize::MAX, usize::MAX).len(), 0);
        assert!(n.inference().connection_order.get().is_none());
        let keys = |net: &Network| {
            net.iter_connections().map(|c| (c.a.to_owned(), c.b.to_owned())).collect::<Vec<_>>()
        };
        let original = keys(&n);
        assert_eq!(original, ["A", "B", "C", "L"].map(|a| (a.to_string(), "Z".to_string())));
        assert_eq!(n.iter_connections().rev().map(|c| c.a).collect::<Vec<_>>(), ["L", "C", "B", "A"]);
        for offset in 0..=5 {
            for limit in [0, 1, 2, 4, usize::MAX] {
                let rows = n.connection_window(offset, limit);
                let expected = original.iter().skip(offset).take(limit);
                assert_eq!(rows.len(), expected.len());
                assert!(rows.map(|c| (c.a, c.b)).eq(expected.map(|(a, b)| (a.as_str(), b.as_str()))));
            }
        }
        let saved = n.clone();
        n.set_open("B", true).unwrap();
        assert!(n.inference().connection_order.get().is_some());
        n.separate("Z", "C").unwrap();
        assert_eq!(n.iter_connections().map(|c| c.a).collect::<Vec<_>>(), ["A", "B", "L"]);
        n.link_by("Z", "L", "survey").unwrap();
        assert_eq!(
            n.iter_connections().next_back().unwrap().basis,
            &Basis::Recorded { by: Some("survey".into()) }
        );
        assert_eq!(keys(&saved), original);
        assert_eq!(saved.iter_connections().next_back().unwrap().basis, &Basis::Inferred(Evidence::Touch));
        assert!(n.cache.get().is_none() && n.inference().adjacency.get().is_none());
    }

    #[test]
    fn local_evidence_follows_edits_without_building_traces() {
        let mut n = Network::new();
        assert!(n.check_window(usize::MAX, 0).is_empty());
        assert!(n.check_limit(0).is_empty());
        assert!(n.inference.get().is_none() && n.cache.get().is_none());
        n.add(Element::line("L", "line", vec![Coord::new(0., 0.), Coord::new(10., 0.)])).unwrap();
        for (id, x) in [("Z", 0.), ("A", 10.)] {
            n.add(Element::point(id, Role::Device, "p", Coord::new(x, 0.))).unwrap();
        }
        assert!(n.bypassed_open_points().is_empty());
        assert!(n.inference.get().is_none());
        assert_eq!(n.path("L", "A").unwrap().unwrap(), ["L", "A"]);
        assert_eq!(n.path_with_basis("L", "Z").unwrap().unwrap().len(), 1);
        assert!(n.cache.get().is_none());
        let verify = |n: &Network| {
            let links = n.connections();
            for e in n.elements() {
                let mut expected: Vec<_> = links
                    .iter()
                    .filter_map(|l| {
                        let peer = if l.a == e.id {
                            &l.b
                        } else if l.b == e.id {
                            &l.a
                        } else {
                            return None;
                        };
                        Some((peer.as_str(), &l.basis))
                    })
                    .collect();
                expected.sort_by_key(|pair| pair.0);
                assert_eq!(n.neighbours(&e.id).unwrap(), expected);
            }
            assert!(n.cache.get().is_none());
        };
        verify(&n);
        n.set_open("L", true).unwrap();
        assert!(n.inference().adjacency.get().is_some());
        verify(&n);
        n.link_by("L", "Z", "survey").unwrap();
        verify(&n);
        assert_eq!(n.neighbours("Z").unwrap()[0].1, &Basis::Recorded { by: Some("survey".into()) });
        n.separate("Z", "L").unwrap();
        verify(&n);
        assert!(n.neighbours("Z").unwrap().is_empty());
    }

    #[test]
    fn open_states_and_acceptances_keep_inference() {
        let mut net = Network::new();
        net.add(Element::point("S", Role::Source, "station", Coord::new(0.0, 0.0))).unwrap();
        net.add(Element::line("C", "cable", vec![Coord::new(0.0, 0.0), Coord::new(9.0, 0.0)])).unwrap();
        net.check();
        net.set_open("S", true).unwrap();
        assert!(net.inference.get().is_some() && net.cache.get().is_none());
        net.check();
        net.accept("loose-end:C:end").unwrap();
        assert!(net.inference.get().is_some() && net.cache.get().is_some());
        for change in [
            |n: &mut Network| n.link("S", "C").unwrap(),
            |n: &mut Network| n.separate("S", "C").unwrap(),
            |n: &mut Network| n.set_reach(Reach::new()),
            |n: &mut Network| {
                n.add(Element::point("H", Role::Consumer, "house", Coord::new(9.0, 0.0))).unwrap()
            },
        ] {
            net.check();
            change(&mut net);
            assert!(net.inference.get().is_none() && net.cache.get().is_none());
        }
    }
}
