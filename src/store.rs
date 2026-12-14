//! Two times for elements and recorded links. A day is a caller-defined ordinal in field time.
//! Versions order successful commits within one store. Version zero is the empty record.

use crate::{Element, Error, Network, Role};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// A field day, in the caller's calendar.
pub type Day = i32;
/// A store-local record revision. Zero precedes every edit.
pub type Version = u64;

/// One operation in an ordered, atomic batch.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "lowercase"))]
pub enum Edit {
    /// Insert or replace by id.
    Put(Element),
    /// Delete an element and every incident recorded link.
    Remove(String),
    /// Create an undirected recorded link.
    Link(String, String),
    /// Delete a recorded link. The drawing may still infer a connection.
    Unlink(String, String),
}

/// Refusal of a write or snapshot read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The edit violates a network invariant, possibly on a later scheduled day.
    Invalid(Error),
    /// These touched ids changed after the base, in id order.
    Conflict(Vec<String>),
    /// A base or read cutoff is beyond the latest revision.
    UnknownVersion(Version),
    /// No edits were supplied.
    Empty,
    /// The pair is already recorded.
    DuplicateLink(String, String),
    /// The pair has no recorded link.
    MissingLink(String, String),
    /// Storage failure from an adapter.
    Backend(String),
}
impl From<Error> for StoreError {
    fn from(e: Error) -> Self {
        Self::Invalid(e)
    }
}
impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(e) => e.fmt(f),
            Self::Conflict(ids) => write!(f, "changed since base: {ids:?}"),
            Self::UnknownVersion(v) => write!(f, "unknown version {v}"),
            Self::Empty => f.write_str("empty batch"),
            Self::DuplicateLink(a, b) => write!(f, "already linked: {a:?}, {b:?}"),
            Self::MissingLink(a, b) => write!(f, "no recorded link: {a:?}, {b:?}"),
            Self::Backend(s) => f.write_str(s),
        }
    }
}
impl std::error::Error for StoreError {}

/// One network's history. Implementations serialize conflict detection and publication together.
/// Both endpoints of a link edit count as touched, including links dropped on removal. A changed id conflicts even if
/// its value changed back. Disjoint edits can use an older base. Test with [crate::conformance].
pub trait Store {
    /// Latest committed revision.
    fn head(&self) -> Result<Version, StoreError>;
    /// Apply in order from this day until superseded. Reject the entire batch on any error.
    fn apply(&mut self, edits: &[Edit], effective_day: Day, base: Version) -> Result<Version, StoreError>;
    /// Read both cutoffs inclusively, with default reach. Set reach on the returned snapshot as needed.
    fn at(&self, day: Day, known: Version) -> Result<Network, StoreError>;
}

/// Append-only reference store. Reads replay visible batches in (day, version) order.
/// Chronological writes update only touched roles and links. Earlier corrections rebuild
/// that index. Memory scales with history and the current graph. Intended for local records.
#[derive(Clone, Debug, Default)]
pub struct MemoryStore {
    history: BTreeMap<(Day, Version), Vec<Edit>>,
    changed: BTreeMap<String, Version>,
    current: Projection,
    #[cfg(test)]
    work: Work,
}

impl Edit {
    /// Explicitly touched ids in edit order. A removal also touches its recorded
    /// neighbours at the effective day, which the store resolves against its snapshot.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        let (a, b) = match self {
            Self::Put(e) => (&e.id, None),
            Self::Remove(id) => (id, None),
            Self::Link(a, b) | Self::Unlink(a, b) => (a, Some(b.as_str())),
        };
        std::iter::once(a.as_str()).chain(b)
    }
}

// Validation needs roles and incident links only. Element bodies live exclusively in the log.
#[derive(Clone, Debug, Default)]
struct Projection {
    roles: BTreeMap<String, Role>,
    links: BTreeMap<String, BTreeSet<String>>,
}

enum Undo<'a> {
    Role(&'a str, Option<Role>),
    Edge(&'a str, &'a str, bool),
    Removed(&'a str, Role, BTreeSet<String>),
}

impl Projection {
    fn edge(&mut self, a: &str, b: &str, present: bool) {
        for (x, y) in [(a, b), (b, a)] {
            if present {
                self.links.entry(x.into()).or_default().insert(y.into());
            } else if let Some(set) = self.links.get_mut(x) {
                set.remove(y);
                if set.is_empty() {
                    self.links.remove(x);
                }
            }
        }
    }

    fn restore(&mut self, undo: Undo<'_>) {
        match undo {
            Undo::Role(id, Some(role)) => {
                self.roles.insert(id.into(), role);
            }
            Undo::Role(id, None) => {
                self.roles.remove(id);
            }
            Undo::Edge(a, b, present) => self.edge(a, b, present),
            Undo::Removed(id, role, peers) => {
                self.roles.insert(id.into(), role);
                for peer in peers {
                    self.edge(id, &peer, true);
                }
            }
        }
    }

    // Each operation validates before mutation. Failed appends unwind just this batch.
    fn apply(&mut self, edits: &[Edit], fresh: bool) -> Result<(), StoreError> {
        let mut journal = Vec::new();
        for (index, edit) in edits.iter().enumerate() {
            match self.step(edit, fresh) {
                // A successful last step has no later operation that can fail.
                Ok(Some(change)) if fresh && index + 1 < edits.len() => journal.push(change),
                Ok(_) => (),
                Err(error) => {
                    for change in journal.into_iter().rev() {
                        self.restore(change);
                    }
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    fn step<'a>(&mut self, edit: &'a Edit, fresh: bool) -> Result<Option<Undo<'a>>, StoreError> {
        Ok(match edit {
            Edit::Put(e) => {
                if fresh {
                    e.validate()?;
                }
                if e.role == Role::Container && self.links.contains_key(&e.id) {
                    return Err(Error::NotConnectable(e.id.clone()).into());
                }
                Some(Undo::Role(&e.id, self.roles.insert(e.id.clone(), e.role)))
            }
            Edit::Remove(id) => {
                let Some(role) = self.roles.remove(id) else {
                    if fresh {
                        return Err(Error::UnknownId(id.clone()).into());
                    }
                    return Ok(None);
                };
                let peers = self.links.remove(id).unwrap_or_default();
                for peer in &peers {
                    self.edge(id, peer, false);
                }
                Some(Undo::Removed(id, role, peers))
            }
            Edit::Link(a, b) | Edit::Unlink(a, b) => {
                let add = matches!(edit, Edit::Link(..));
                if add {
                    if a == b {
                        return Err(Error::ToItself(a.clone()).into());
                    }
                    for id in [a, b] {
                        match self.roles.get(id) {
                            None => return Err(Error::UnknownId(id.clone()).into()),
                            Some(Role::Container) => return Err(Error::NotConnectable(id.clone()).into()),
                            _ => (),
                        }
                    }
                }
                if self.links.get(a).is_some_and(|s| s.contains(b)) == add {
                    if !fresh {
                        return Ok(None);
                    }
                    return Err(if add {
                        StoreError::DuplicateLink(a.clone(), b.clone())
                    } else {
                        StoreError::MissingLink(a.clone(), b.clone())
                    });
                }
                self.edge(a, b, add);
                Some(Undo::Edge(a, b, !add))
            }
        })
    }
}

impl MemoryStore {
    /// Empty history.
    pub fn new() -> Self {
        Self::default()
    }
}
impl Store for MemoryStore {
    fn head(&self) -> Result<Version, StoreError> {
        Ok(self.history.len() as Version)
    }
    fn apply(&mut self, edits: &[Edit], day: Day, base: Version) -> Result<Version, StoreError> {
        if edits.is_empty() {
            return Err(StoreError::Empty);
        }
        let head = self.head()?;
        if base > head {
            return Err(StoreError::UnknownVersion(base));
        }
        let mut ids: BTreeSet<_> = edits.iter().flat_map(Edit::ids).collect();
        let version = head + 1;
        let correction = self.history.last_key_value().is_some_and(|(&(last, _), _)| day < last);
        let mut scratch = Projection::default();
        let state = if correction {
            for (_, batch) in self.history.range(..(day, version)) {
                #[cfg(test)]
                {
                    self.work.replayed += 1;
                }
                scratch.apply(batch, false)?;
            }
            &mut scratch
        } else {
            &mut self.current
        };
        for edit in edits {
            if let Edit::Remove(id) = edit {
                if let Some(peers) = state.links.get(id.as_str()) {
                    #[cfg(test)]
                    {
                        self.work.peers += peers.len();
                    }
                    ids.extend(peers.iter().map(String::as_str));
                }
            }
        }
        let conflicts: Vec<_> = ids
            .iter()
            .filter(|&&id| self.changed.get(id).is_some_and(|&v| v > base))
            .map(|&id| id.to_owned())
            .collect();
        if !conflicts.is_empty() {
            return Err(StoreError::Conflict(conflicts));
        }
        let touched: Vec<_> = ids.into_iter().map(str::to_owned).collect();
        state.apply(edits, true)?;
        if correction {
            for (_, batch) in self.history.range((day, version)..) {
                #[cfg(test)]
                {
                    self.work.replayed += 1;
                }
                state.apply(batch, false)?;
            }
            self.current = scratch;
        }
        #[cfg(test)]
        {
            self.work.copied += edits.iter().filter(|e| matches!(e, Edit::Put(_))).count();
        }
        for id in touched {
            self.changed.insert(id, version);
        }
        self.history.insert((day, version), edits.to_vec());
        Ok(version)
    }
    fn at(&self, day: Day, known: Version) -> Result<Network, StoreError> {
        if known > self.head()? {
            return Err(StoreError::UnknownVersion(known));
        }
        // Already validated at commit. Borrow values until the final visible snapshot.
        let mut elements = BTreeMap::new();
        let mut links: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for ((_, v), batch) in self.history.range(..=(day, known)) {
            if *v > known {
                continue;
            }
            for edit in batch {
                match edit {
                    Edit::Put(e) => {
                        elements.insert(e.id.as_str(), e);
                    }
                    Edit::Remove(id) => {
                        elements.remove(id.as_str());
                        for peer in links.remove(id.as_str()).unwrap_or_default() {
                            if let Some(set) = links.get_mut(peer) {
                                set.remove(id.as_str());
                            }
                        }
                    }
                    Edit::Link(a, b) => {
                        links.entry(a).or_default().insert(b);
                        links.entry(b).or_default().insert(a);
                    }
                    Edit::Unlink(a, b) => {
                        for (x, y) in [(a, b), (b, a)] {
                            if let Some(set) = links.get_mut(x.as_str()) {
                                set.remove(y.as_str());
                            }
                        }
                    }
                }
            }
        }
        let mut net = Network::new();
        for e in elements.values() {
            net.add((*e).clone())?;
        }
        for (a, peers) in links {
            for b in peers {
                if a < b {
                    net.link(a, b)?;
                }
            }
        }
        Ok(net)
    }
}

#[cfg(test)]
#[derive(Default, Debug, Clone)]
struct Work {
    replayed: usize,
    copied: usize,
    peers: usize,
}

#[test]
fn chronological_work_is_local() {
    let mut store = MemoryStore::new();
    for i in 0..1000 {
        let put = Edit::Put(Element::point(i.to_string(), Role::Device, "point", crate::Coord::new(0., 0.)));
        store.apply(&[put], 0, i).unwrap();
    }
    assert_eq!(store.work.copied, 1000);
    let links: Vec<_> = (1..100).map(|i| Edit::Link("0".into(), i.to_string())).collect();
    store.apply(&links, 1, 1000).unwrap();
    store.apply(&[Edit::Remove("0".into())], 1, 1001).unwrap();
    assert_eq!(store.work.peers, 99);
    assert_eq!(store.work.replayed, 0);
    assert_eq!(store.work.copied, 1000);
    assert!(store.current.links.is_empty());
    assert_eq!(store.current.roles.len(), 999);
}
