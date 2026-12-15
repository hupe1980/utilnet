//! Disposable integration test. Small ordered replay intentionally independent of MemoryStore.
use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::{Client, Config, GenericClient, NoTls, types::Json};
use utilnet::{
    Coord, Day, Edit, Element, Error, LineEnd, LinkRecord, Network, Role, StoreError, Version,
    conformance::{Reply, Request, cases},
};

type Result<T> = std::result::Result<T, StoreError>;

async fn connect() -> Client {
    let (client, connection) = Config::new()
        .host("127.0.0.1")
        .port(std::env::var("UTILNET_PG_PORT").unwrap().parse().unwrap())
        .user("postgres")
        .password(std::env::var("UTILNET_PG_PASSWORD").unwrap())
        .options("-c statement_timeout=10000")
        .connect(NoTls)
        .await
        .expect("connect to disposable database");
    tokio::spawn(async move { connection.await.expect("database connection") });
    client
}

#[derive(Default)]
struct Snapshot {
    elements: BTreeMap<String, Element>,
    names: BTreeMap<(String, LineEnd, String), String>,
    links: BTreeMap<(String, String), LinkRecord>,
}

impl Snapshot {
    fn element(&self, id: &str) -> Result<&Element> {
        self.elements.get(id).ok_or_else(|| Error::UnknownId(id.into()).into())
    }

    fn peers(&self, id: &str) -> impl Iterator<Item = &str> {
        self.links.keys().filter_map(move |(a, b)| {
            if a == id {
                Some(b.as_str())
            } else if b == id {
                Some(a.as_str())
            } else {
                None
            }
        })
    }

    // Existing operations can become redundant after an earlier correction.
    fn apply(&mut self, edits: &[Edit], fresh: bool) -> Result<()> {
        for edit in edits {
            match edit {
                Edit::Put(e) => {
                    e.validate()?;
                    if e.role == Role::Container && self.peers(&e.id).next().is_some() {
                        return Err(Error::NotConnectable(e.id.clone()).into());
                    }
                    if e.role != Role::Line {
                        for ((a, b), link) in &self.links {
                            if link.ends.is_some() && (a == &e.id || b == &e.id) {
                                let other = if a == &e.id { b } else { a };
                                return Err(Error::InvalidContacts(e.id.clone(), other.clone()).into());
                            }
                        }
                    }
                    if self.names.keys().any(|(line, _, target)| {
                        (line == &e.id && (e.role != Role::Line || e.recorded_only))
                            || (target == &e.id
                                && (matches!(e.role, Role::Line | Role::Container) || e.recorded_only))
                    }) {
                        return Err(Error::InvalidReference(e.id.clone()).into());
                    }
                    self.elements.insert(e.id.clone(), e.clone());
                }
                Edit::Remove(id) => {
                    if self.elements.remove(id).is_none() && fresh {
                        return Err(Error::UnknownId(id.clone()).into());
                    }
                    self.names.retain(|(line, _, target), _| line != id && target != id);
                    self.links.retain(|(a, b), _| a != id && b != id);
                }
                Edit::Name { line, end, target, field } => {
                    let origin = self.element(line)?;
                    let point = self.element(target)?;
                    for e in [origin, point] {
                        if e.role == Role::Container {
                            return Err(Error::NotConnectable(e.id.clone()).into());
                        }
                    }
                    if line == target {
                        return Err(Error::ToItself(line.clone()).into());
                    }
                    if origin.role != Role::Line || origin.recorded_only || field.trim().is_empty() {
                        return Err(Error::InvalidReference(line.clone()).into());
                    }
                    if point.role == Role::Line || point.recorded_only {
                        return Err(Error::InvalidReference(target.clone()).into());
                    }
                    self.names
                        .entry((line.clone(), *end, target.clone()))
                        .and_modify(|prior| {
                            if field < prior {
                                prior.clone_from(field);
                            }
                        })
                        .or_insert_with(|| field.clone());
                }
                Edit::ClearNames { line, end } => {
                    let origin = self.element(line)?;
                    if origin.role != Role::Line || origin.recorded_only {
                        return Err(Error::InvalidReference(line.clone()).into());
                    }
                    self.names.retain(|(l, e, _), _| l != line || e != end);
                }
                Edit::Link(record) => {
                    let (a, b) = (&record.a, &record.b);
                    let pair = (a.min(b).clone(), a.max(b).clone());

                    if a == b {
                        return Err(Error::ToItself(a.clone()).into());
                    }
                    for id in [a, b] {
                        let e = self.elements.get(id).ok_or_else(|| Error::UnknownId(id.clone()))?;
                        if e.role == Role::Container {
                            return Err(Error::NotConnectable(id.clone()).into());
                        }
                    }
                    record.validate_ends(self.elements[a].role, self.elements[b].role)?;
                    if fresh && self.links.contains_key(&pair) {
                        return Err(StoreError::DuplicateLink(a.clone(), b.clone()));
                    }
                    self.links.insert(pair, record.clone());
                }
                Edit::Unlink(a, b) => {
                    let pair = (a.min(b).clone(), a.max(b).clone());
                    if self.links.remove(&pair).is_none() && fresh {
                        return Err(StoreError::MissingLink(a.clone(), b.clone()));
                    }
                }
            }
        }
        Ok(())
    }

    fn network(self) -> Result<Network> {
        let mut n = Network::new();
        for e in self.elements.into_values() {
            n.add(e)?;
        }
        for ((line, end, target), field) in self.names {
            n.name_end(&line, end, &target, field)?;
        }
        for link in self.links.into_values() {
            link.replay(&mut n)?;
        }
        Ok(n)
    }
}

async fn snapshot(db: &impl GenericClient, id: &str, day: Day, known: i64) -> Result<Snapshot> {
    let mut state = Snapshot::default();
    for row in db
        .query(
            "SELECT edits FROM journal WHERE id=$1 AND day <= $2 AND version <= $3 ORDER BY day,version",
            &[&id, &day, &known],
        )
        .await
        .unwrap()
    {
        state.apply(&row.get::<_, Json<Vec<Edit>>>(0).0, false)?;
    }
    Ok(state)
}

async fn head(db: &Client, id: &str) -> Version {
    db.query_one("SELECT version FROM heads WHERE id=$1", &[&id]).await.unwrap().get::<_, i64>(0) as Version
}

async fn write(db: &mut Client, id: &str, edits: &[Edit], day: Day, base: Version) -> Result<Version> {
    if edits.is_empty() {
        return Err(StoreError::Empty);
    }
    let tx = db.transaction().await.unwrap();
    // UPDATE waits for this network's preceding writer. A refusal drops the transaction,
    // rolling back the tentative revision. Subsequent statements see the winner's rows.
    let v: i64 = tx
        .query_one("UPDATE heads SET version=version+1 WHERE id=$1 RETURNING version", &[&id])
        .await
        .unwrap()
        .get(0);
    if base >= v as Version {
        return Err(StoreError::UnknownVersion(base));
    }
    let mut state = snapshot(&tx, id, day, v - 1).await?;
    let mut touched: BTreeSet<_> = edits.iter().flat_map(Edit::ids).collect();
    let mut removed = BTreeSet::new();
    let mut cleared = BTreeSet::new();
    for edit in edits {
        match edit {
            Edit::Remove(id) => {
                removed.insert(id);
            }
            Edit::ClearNames { line, end } => {
                cleared.insert((line, *end));
            }
            _ => {}
        }
    }
    if !removed.is_empty() {
        for (a, b) in state.links.keys() {
            if removed.contains(a) || removed.contains(b) {
                touched.extend([a.as_str(), b.as_str()]);
            }
        }
    }
    if !removed.is_empty() || !cleared.is_empty() {
        for (line, end, target) in state.names.keys() {
            if removed.contains(line) || removed.contains(target) || cleared.contains(&(line, *end)) {
                touched.extend([line.as_str(), target.as_str()]);
            }
        }
    }
    let ids: Vec<_> = touched.into_iter().map(str::to_owned).collect();
    let conflicts: Vec<String> = tx
        .query(
            r#"SELECT DISTINCT key COLLATE "C" FROM journal, unnest(touched) AS key
           WHERE id=$1 AND version>$2 AND key=ANY($3) ORDER BY 1"#,
            &[&id, &(base as i64), &ids],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    if !conflicts.is_empty() {
        return Err(StoreError::Conflict(conflicts));
    }
    state.apply(edits, true)?;
    for row in tx
        .query("SELECT edits FROM journal WHERE id=$1 AND day>$2 ORDER BY day,version", &[&id, &day])
        .await
        .unwrap()
    {
        state.apply(&row.get::<_, Json<Vec<Edit>>>(0).0, false)?;
    }
    tx.execute(
        "INSERT INTO journal (id,version,day,edits,touched) VALUES ($1,$2,$3,$4,$5)",
        &[&id, &v, &day, &Json(edits), &ids],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    Ok(v as Version)
}

async fn dispatch(db: &mut Client, id: &str, req: Request<'_>) -> Result<Reply> {
    match req {
        Request::Head => Ok(Reply::Version(head(db, id).await)),
        Request::Apply(batch, day, base) => write(db, id, batch, day, base).await.map(Reply::Version),
        Request::At(day, known) => {
            if known > head(db, id).await {
                return Err(StoreError::UnknownVersion(known));
            }
            Ok(Reply::Snapshot(Box::new(snapshot(db, id, day, known as i64).await?.network()?)))
        }
    }
}

async fn competing_writers(mut first: Client) {
    let mut second = connect().await;
    let id = "race";
    first.execute("INSERT INTO heads VALUES ($1,0)", &[&id]).await.unwrap();
    let put =
        |name: &str, kind: &str| [Edit::Put(Element::point(name, Role::Device, kind, Coord::new(0., 0.)))];
    let (a, b) = (put("A", "one"), put("A", "two"));
    let (x, y) = tokio::join!(write(&mut first, id, &a, 0, 0), write(&mut second, id, &b, 0, 0));
    let (won, lost, kind) = if x.is_ok() { (x, y, "one") } else { (y, x, "two") };
    assert_eq!(won, Ok(1));
    assert_eq!(lost, Err(StoreError::Conflict(vec!["A".into()])));
    let (b, c) = (put("B", "left"), put("C", "right"));
    let (x, y) = tokio::join!(write(&mut first, id, &b, 0, 1), write(&mut second, id, &c, 0, 1));
    let mut versions = [x.unwrap(), y.unwrap()];
    versions.sort();
    assert_eq!(versions, [2, 3]);
    drop((first, second));
    let reader = connect().await;
    assert_eq!(head(&reader, id).await, 3);
    let old = snapshot(&reader, id, 0, 1).await.unwrap();
    assert_eq!(old.elements.len(), 1);
    assert_eq!(old.elements["A"].kind, kind);
    assert_eq!(snapshot(&reader, id, 0, 3).await.unwrap().elements.len(), 3);
    println!("competing writers, rollback and reconnect passed");
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut db = connect().await;
    db.batch_execute(
        "CREATE TABLE heads (id text PRIMARY KEY, version bigint NOT NULL);
        CREATE TABLE journal (id text REFERENCES heads, version bigint, day integer NOT NULL,
            edits jsonb NOT NULL, touched text[] NOT NULL, PRIMARY KEY(id, version));",
    )
    .await
    .unwrap();
    let mut failures = Vec::new();
    for case in cases() {
        let id = case.name();
        db.execute("INSERT INTO heads VALUES ($1,0)", &[&id]).await.unwrap();
        match case.run_async(async |req| dispatch(&mut db, id, req).await).await {
            Ok(()) => println!("{id} passed"),
            Err(e) => failures.push(e),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    competing_writers(db).await;
}
