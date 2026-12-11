//! A network model for utilities: what is joined to what, how we know it, and what hangs on what.
//!
//! Electricity, fibre, gas, water and heat networks share one shape. Sources feed devices and lines, lines end at
//! devices and consumers, and lines lie in ducts and trenches. `utilnet` holds that shape for any sector:
//!
//! - **Connection and place are separate.** Two cables in one trench lie next to each other; they are not joined.
//! - **Every connection says how it is known:** recorded in the source data, or inferred from the drawing with the
//!   evidence and the distance. What cannot be inferred safely becomes a [`Question`].
//! - **Tracing** answers which source feeds an element, by which path, and which consumers hang on it.
//! - **Checks** find parts without a source, parts with several, and recorded lengths that cannot be right.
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
//! let questions = net.connect(&Reach::new().object("station", 2.0));
//! assert!(questions.is_empty());
//! assert_eq!(net.consumers_behind("C1")?, ["H1"]);
//! assert_eq!(net.path_to_source("H1")?, Some(vec!["H1", "C1", "S1"]));
//! # Ok::<(), utilnet::Error>(())
//! ```
//!
//! Coordinates are in metres in a projected system, such as ETRS89 / UTM. The crate reads no files and does no I/O,
//! so it runs anywhere Rust runs, the browser included.

mod check;
mod connect;
mod geom;
mod trace;

pub use check::{Question, QuestionKind};
pub use connect::{Basis, Evidence, Reach, TOUCH};

use std::collections::HashMap;
use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A position in metres.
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
pub enum Role {
    /// Feeds the network: a substation, a fibre exchange or point of presence, a gas station.
    Source,
    /// Joins or switches lines: a cabinet, distributor, joint, splitter, valve.
    Device,
    /// Takes from the network: a house connection, a meter, an end user.
    Consumer,
    /// Carries between them: a cable, fibre, pipe or radio link.
    Line,
    /// Holds lines without joining them: a duct, a trench, a manhole route.
    Container,
}

/// The geometry of an element.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Shape {
    /// Sources, devices and consumers.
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
    /// The recorded length in metres, if the source states one.
    pub length: Option<f64>,
}

impl Element {
    /// A source, device or consumer at a point.
    pub fn point(id: impl Into<String>, role: Role, kind: impl Into<String>, at: Coord) -> Element {
        Element { id: id.into(), role, kind: kind.into(), shape: Shape::Point(at), open: false, length: None }
    }

    /// A line (cable, pipe, link) along these points.
    pub fn line(id: impl Into<String>, kind: impl Into<String>, points: Vec<Coord>) -> Element {
        Element {
            id: id.into(),
            role: Role::Line,
            kind: kind.into(),
            shape: Shape::Line(points),
            open: false,
            length: None,
        }
    }

    /// A container (duct, trench) along these points.
    pub fn container(id: impl Into<String>, kind: impl Into<String>, points: Vec<Coord>) -> Element {
        Element { role: Role::Container, ..Element::line(id, kind, points) }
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

    /// The two ends of a line or container; `None` for a point.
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
    /// One element.
    pub a: String,
    /// The other.
    pub b: String,
    /// How the connection is known.
    pub basis: Basis,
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
    /// Containers hold lines; they are not joined.
    NotConnectable(String),
    /// An element cannot be joined to itself or placed in itself.
    ToItself(String),
    /// Placing it there would make a container lie in itself.
    PlacementCycle(String, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::DuplicateId(id) => write!(f, "{id}: id given twice"),
            Error::UnknownId(id) => write!(f, "{id}: no such element"),
            Error::Shape(id) => write!(f, "{id}: shape does not fit the role"),
            Error::NotConnectable(id) => write!(f, "{id}: a container holds lines and is not joined"),
            Error::ToItself(id) => write!(f, "{id}: refers to itself"),
            Error::PlacementCycle(inner, outer) => {
                write!(f, "{inner} in {outer}: a container would lie in itself")
            }
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub(crate) a: usize,
    pub(crate) b: usize,
    pub(crate) basis: Basis,
}

/// The network: elements, their connections and where lines lie.
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub(crate) elements: Vec<Element>,
    pub(crate) by_id: HashMap<String, usize>,
    pub(crate) links: Vec<Link>,
    /// (smaller index, larger index) → position in `links`.
    pub(crate) pairs: HashMap<(usize, usize), usize>,
    /// (inner, outer)
    pub(crate) placements: Vec<(usize, usize)>,
    pub(crate) questions: Vec<Question>,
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
        let fits = match (&element.shape, element.role) {
            (Shape::Point(c), Role::Source | Role::Device | Role::Consumer) => finite(*c),
            (Shape::Line(points), Role::Line | Role::Container) => {
                points.len() >= 2 && points.iter().all(|c| finite(*c))
            }
            _ => false,
        };
        if !fits {
            return Err(Error::Shape(element.id));
        }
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

    pub(crate) fn index(&self, id: &str) -> Result<usize, Error> {
        self.by_id.get(id).copied().ok_or_else(|| Error::UnknownId(id.to_string()))
    }

    /// Records a connection the source data state, such as a cable that names the cabinet it ends in.
    ///
    /// A recorded connection is never replaced by an inferred one: [`connect`](Network::connect) leaves the end of a
    /// line alone where a recorded connection already is.
    pub fn link(&mut self, a: &str, b: &str) -> Result<(), Error> {
        let (i, j) = (self.index(a)?, self.index(b)?);
        for k in [i, j] {
            if self.elements[k].role == Role::Container {
                return Err(Error::NotConnectable(self.elements[k].id.clone()));
            }
        }
        if i == j {
            return Err(Error::ToItself(a.to_string()));
        }
        self.join(i, j, Basis::Recorded);
        Ok(())
    }

    /// Adds a connection, or makes an existing one recorded when this one is.
    pub(crate) fn join(&mut self, a: usize, b: usize, basis: Basis) {
        let key = (a.min(b), a.max(b));
        match self.pairs.get(&key) {
            Some(&k) if basis == Basis::Recorded => self.links[k].basis = basis,
            Some(_) => {}
            None => {
                self.pairs.insert(key, self.links.len());
                self.links.push(Link { a, b, basis });
            }
        }
    }

    /// Every connection, recorded and inferred.
    pub fn connections(&self) -> impl Iterator<Item = Connection> + '_ {
        self.links.iter().map(|l| Connection {
            a: self.elements[l.a].id.clone(),
            b: self.elements[l.b].id.clone(),
            basis: l.basis.clone(),
        })
    }

    /// The elements joined to this one, with how each connection is known.
    pub fn neighbours(&self, id: &str) -> Result<Vec<(&str, &Basis)>, Error> {
        let i = self.index(id)?;
        Ok(self
            .links
            .iter()
            .filter_map(|l| match (l.a == i, l.b == i) {
                (true, _) => Some((self.elements[l.b].id.as_str(), &l.basis)),
                (_, true) => Some((self.elements[l.a].id.as_str(), &l.basis)),
                _ => None,
            })
            .collect())
    }

    /// Records that `inner` lies in `outer`: a cable in a duct, a duct in a trench or in a larger duct.
    ///
    /// A line may lie in several containers one after the other along its way.
    pub fn place(&mut self, inner: &str, outer: &str) -> Result<(), Error> {
        let (i, o) = (self.index(inner)?, self.index(outer)?);
        if i == o {
            return Err(Error::ToItself(inner.to_string()));
        }
        if self.elements[o].role != Role::Container {
            return Err(Error::Shape(outer.to_string()));
        }
        if self.within_indices(o).contains(&i) {
            return Err(Error::PlacementCycle(inner.to_string(), outer.to_string()));
        }
        if !self.placements.contains(&(i, o)) {
            self.placements.push((i, o));
        }
        Ok(())
    }

    /// What lies directly in a container.
    pub fn contents(&self, outer: &str) -> Result<Vec<&str>, Error> {
        let o = self.index(outer)?;
        Ok(self.placements.iter().filter(|p| p.1 == o).map(|p| self.elements[p.0].id.as_str()).collect())
    }

    /// Every container an element lies in, directly or through others: the duct, then the trench around it.
    pub fn within(&self, inner: &str) -> Result<Vec<&str>, Error> {
        let i = self.index(inner)?;
        Ok(self.within_indices(i).into_iter().map(|k| self.elements[k].id.as_str()).collect())
    }

    fn within_indices(&self, i: usize) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let mut todo = vec![i];
        while let Some(k) = todo.pop() {
            for &(inner, outer) in &self.placements {
                if inner == k && !out.contains(&outer) {
                    out.push(outer);
                    todo.push(outer);
                }
            }
        }
        out
    }
}

/// Coordinates beyond 100,000 km are not metres of any projected system on Earth.
const LIMIT: f64 = 1e8;

fn finite(c: Coord) -> bool {
    c.x.abs() <= LIMIT && c.y.abs() <= LIMIT
}
