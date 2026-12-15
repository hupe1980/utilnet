//! Two times for elements and recorded links. A day is a caller-defined ordinal in field time.
//! Versions order successful commits within one store. Version zero is the empty record.

use crate::{Element, Error, LineEnd, Network, Role, connect::valid_ends};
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
    Link(LinkRecord),
    /// Delete a recorded link. The drawing may still infer a connection.
    Unlink(String, String),
}

/// A recorded pair in its original direction. Only the end tuples depend on this order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
pub struct LinkRecord {
    /// First id.
    pub a: String,
    /// Second id.
    pub b: String,
    /// Recorder supplied by the caller, including an explicitly empty name.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub by: Option<String>,
    /// One or two one-to-one matches in (a, b) order, absent for an ordinary link.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "read_ends")
    )]
    pub ends: Option<Vec<(LineEnd, LineEnd)>>,
}

impl LinkRecord {
    /// Replay this record on an existing network, replacing any earlier pair details.
    pub fn replay(&self, net: &mut Network) -> Result<(), Error> {
        match (&self.ends, &self.by) {
            (None, None) => net.link(&self.a, &self.b),
            (None, Some(by)) => net.link_by(&self.a, &self.b, by),
            (Some(ends), None) => net.link_ends(&self.a, &self.b, ends),
            (Some(ends), Some(by)) => net.link_ends_by(&self.a, &self.b, ends, by),
        }
    }

    /// Check the end mapping against both roles before publishing a record.
    pub fn validate_ends(&self, a: Role, b: Role) -> Result<(), Error> {
        if let Some(ends) = &self.ends {
            if a != Role::Line || b != Role::Line || !valid_ends(ends) {
                return Err(Error::InvalidContacts(self.a.clone(), self.b.clone()));
            }
        }
        Ok(())
    }
}

#[cfg(feature = "serde")]
fn read_ends<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<(LineEnd, LineEnd)>>, D::Error> {
    // Do not reserve memory from an untrusted sequence length.
    struct Ends;
    impl<'de> serde::de::Visitor<'de> for Ends {
        type Value = Vec<(LineEnd, LineEnd)>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("one or two one-to-one end pairs")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut ends = Vec::with_capacity(2);
            while let Some(pair) = seq.next_element()? {
                if ends.len() == 2 {
                    return Err(serde::de::Error::invalid_length(3, &self));
                }
                ends.push(pair);
            }
            if !valid_ends(&ends) {
                return Err(serde::de::Error::custom("expected one or two one-to-one end pairs"));
            }
            Ok(ends)
        }
    }
    d.deserialize_seq(Ends).map(Some)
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
    /// Create an anonymous recorded pair.
    pub fn link(a: impl Into<String>, b: impl Into<String>) -> Self {
        Self::Link(LinkRecord { a: a.into(), b: b.into(), by: None, ends: None })
    }
    /// Create an attributed recorded pair.
    pub fn link_by(a: impl Into<String>, b: impl Into<String>, by: impl Into<String>) -> Self {
        Self::Link(LinkRecord { a: a.into(), b: b.into(), by: Some(by.into()), ends: None })
    }
    /// Create a pair with explicit end matches. The store validates the batch on apply.
    pub fn link_ends(
        a: impl Into<String>,
        b: impl Into<String>,
        ends: impl Into<Vec<(LineEnd, LineEnd)>>,
    ) -> Self {
        Self::Link(LinkRecord { a: a.into(), b: b.into(), by: None, ends: Some(ends.into()) })
    }
    /// Create an attributed pair with explicit end matches.
    pub fn link_ends_by(
        a: impl Into<String>,
        b: impl Into<String>,
        ends: impl Into<Vec<(LineEnd, LineEnd)>>,
        by: impl Into<String>,
    ) -> Self {
        Self::Link(LinkRecord { a: a.into(), b: b.into(), by: Some(by.into()), ends: Some(ends.into()) })
    }

    /// Explicitly touched ids in edit order. A removal also touches its recorded
    /// neighbours at the effective day, which the store resolves against its snapshot.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        let (a, b) = match self {
            Self::Put(e) => (&e.id, None),
            Self::Remove(id) => (id, None),
            Self::Link(LinkRecord { a, b, .. }) | Self::Unlink(a, b) => (a, Some(b.as_str())),
        };
        std::iter::once(a.as_str()).chain(b)
    }
}

// Validation needs roles and incident links only. Element bodies live exclusively in the log.
#[derive(Clone, Debug, Default)]
struct Projection {
    roles: BTreeMap<String, Role>,
    // A true value means the pair has end matches and both roles must remain lines.
    links: BTreeMap<String, BTreeMap<String, bool>>,
}

enum Undo<'a> {
    Role(&'a str, Option<Role>),
    Edge(&'a str, &'a str, Option<bool>),
    Removed(&'a str, Role, BTreeMap<String, bool>),
}

impl Projection {
    fn edge(&mut self, a: &str, b: &str, present: Option<bool>) {
        for (x, y) in [(a, b), (b, a)] {
            if let Some(requires_lines) = present {
                self.links.entry(x.into()).or_default().insert(y.into(), requires_lines);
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
                for (peer, requires_lines) in peers {
                    self.edge(id, &peer, Some(requires_lines));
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
                if e.role != Role::Line && self.roles.get(&e.id) == Some(&Role::Line) {
                    if let Some((peer, _)) =
                        self.links.get(&e.id).and_then(|peers| peers.iter().find(|(_, required)| **required))
                    {
                        return Err(Error::InvalidContacts(e.id.clone(), peer.clone()).into());
                    }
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
                for peer in peers.keys() {
                    self.edge(id, peer, None);
                }
                Some(Undo::Removed(id, role, peers))
            }
            Edit::Link(record) => {
                let (a, b) = (&record.a, &record.b);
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
                record.validate_ends(self.roles[a], self.roles[b])?;
                if fresh && self.links.get(a).is_some_and(|peers| peers.contains_key(b)) {
                    return Err(StoreError::DuplicateLink(a.clone(), b.clone()));
                }
                // A scheduled record supersedes a backdated addition, including its role constraint.
                self.edge(a, b, Some(record.ends.is_some()));
                Some(Undo::Edge(a, b, None))
            }
            Edit::Unlink(a, b) => {
                let Some(&prior) = self.links.get(a).and_then(|peers| peers.get(b)) else {
                    if fresh {
                        return Err(StoreError::MissingLink(a.clone(), b.clone()));
                    }
                    return Ok(None);
                };
                self.edge(a, b, None);
                Some(Undo::Edge(a, b, Some(prior)))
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
                    ids.extend(peers.keys().map(String::as_str));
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
        let mut links: BTreeMap<&str, BTreeMap<&str, &LinkRecord>> = BTreeMap::new();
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
                        for peer in links.remove(id.as_str()).unwrap_or_default().into_keys() {
                            if let Some(set) = links.get_mut(peer) {
                                set.remove(id.as_str());
                            }
                        }
                    }
                    Edit::Link(record) => {
                        links.entry(&record.a).or_default().insert(&record.b, record);
                        links.entry(&record.b).or_default().insert(&record.a, record);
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
            for (b, record) in peers {
                if a < b {
                    record.replay(&mut net)?;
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
    let links: Vec<_> = (1..100).map(|i| Edit::link("0", i.to_string())).collect();
    store.apply(&links, 1, 1000).unwrap();
    store.apply(&[Edit::Remove("0".into())], 1, 1001).unwrap();
    assert_eq!(store.work.peers, 99);
    assert_eq!(store.work.replayed, 0);
    assert_eq!(store.work.copied, 1000);
    assert!(store.current.links.is_empty());
    assert_eq!(store.current.roles.len(), 999);
}
