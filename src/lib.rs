//! MBOS Truth Engine.
//!
//! The `journal` table is the single authoritative record (ADR-0003). Every other table
//! (`revisions`, `refs`, `baselines`) is a projection derived from it by [`apply`] and can be
//! rebuilt from scratch with [`Store::replay`].

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Stored in `PRAGMA user_version`. Databases from other versions are refused, never migrated.
pub const SCHEMA: i64 = 3;

const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS journal(seq INTEGER PRIMARY KEY, record TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS revisions(id TEXT NOT NULL, rev INTEGER NOT NULL, kind TEXT NOT NULL,
        payload TEXT NOT NULL, actor TEXT NOT NULL, authority TEXT NOT NULL, seq INTEGER NOT NULL REFERENCES journal(seq),
        PRIMARY KEY(id, rev));
    CREATE TABLE IF NOT EXISTS refs(src TEXT NOT NULL, src_rev INTEGER NOT NULL, dst TEXT NOT NULL,
        field TEXT NOT NULL, pin INTEGER, FOREIGN KEY(src, src_rev) REFERENCES revisions(id, rev));
    CREATE INDEX IF NOT EXISTS refs_dst ON refs(dst);
    CREATE TABLE IF NOT EXISTS baselines(name TEXT PRIMARY KEY, manifest TEXT NOT NULL);";

/// Latest revision of every object.
const LATEST: &str = "SELECT id, MAX(rev) AS rev FROM revisions GROUP BY id";

pub struct Store(Connection);

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let tables: i64 = c.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table'", [], |r| r.get(0))?;
        if tables > 0 && version != SCHEMA {
            return Err(format!("unsupported database schema {version} (expected {SCHEMA}); create a new database").into());
        }
        c.execute_batch(&format!("BEGIN IMMEDIATE; {TABLES} PRAGMA user_version={SCHEMA}; COMMIT;"))?;
        Ok(Self(c))
    }

    /// Create or update an object. The creating actor becomes the object's authority;
    /// later revisions are accepted only from the current authority (ADR-0004).
    pub fn put(&mut self, id: &str, kind: &str, expected: i64, value: Value, actor: &str) -> Result<i64> {
        let authority = self.authority(id)?.unwrap_or_else(|| actor.to_owned());
        self.write("put", id, kind, expected, value, actor, &authority)
    }

    pub fn restore(&mut self, id: &str, rev: i64, expected: i64, actor: &str) -> Result<i64> {
        let (_, kind, payload) = self.get(id, Some(rev))?;
        let authority = self.authority(id)?.ok_or("unknown object")?;
        self.write("restore", id, &kind, expected, payload, actor, &authority)
    }

    /// Hand authority over `id` to another actor. Only the current authority may do this; the
    /// payload is carried over unchanged into a new revision.
    pub fn transfer(&mut self, id: &str, expected: i64, to: &str, actor: &str) -> Result<i64> {
        let (_, kind, payload) = self.get(id, None)?;
        self.write("transfer", id, &kind, expected, payload, actor, to)
    }

    /// Current authority of `id`, or `None` if the object does not exist.
    pub fn authority(&self, id: &str) -> Result<Option<String>> {
        Ok(self.0.query_row("SELECT authority FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1", [id], |r| r.get(0)).optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&mut self, op: &str, id: &str, kind: &str, expected: i64, payload: Value, actor: &str, authority: &str) -> Result<i64> {
        let rev = expected.checked_add(1).ok_or("revision overflow")?;
        let tx = self.0.transaction_with_behavior(TransactionBehavior::Immediate)?;
        apply(&tx, &json!({"op": op, "id": id, "rev": rev, "kind": kind, "payload": payload, "actor": actor, "authority": authority}))?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn baseline(&mut self, name: &str, actor: &str) -> Result<Value> {
        let tx = self.0.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let manifest: BTreeMap<String, i64> = {
            let mut q = tx.prepare(&format!("{LATEST} ORDER BY id"))?;
            let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        let manifest = serde_json::to_value(manifest)?;
        apply(&tx, &json!({"op": "baseline", "name": name, "manifest": manifest, "actor": actor}))?;
        tx.commit()?;
        Ok(manifest)
    }

    pub fn get(&self, id: &str, rev: Option<i64>) -> Result<(i64, String, Value)> {
        let (n, k, p): (i64, String, String) = self.0.query_row(
            "SELECT rev, kind, payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",
            params![id, rev],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        Ok((n, k, serde_json::from_str(&p)?))
    }

    /// The journal records that produced each revision of `id`, oldest first.
    pub fn history(&self, id: &str) -> Result<Vec<Value>> {
        let mut q = self.0.prepare("SELECT j.record FROM revisions r JOIN journal j ON j.seq=r.seq WHERE r.id=? ORDER BY r.rev")?;
        let rows = q.query_map([id], |r| r.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }

    pub fn resolve(&mut self, id: &str) -> Result<Value> {
        self.resolve_at(id, None)
    }

    /// Resolve a document's references. With a baseline, the document and its floating
    /// references use the baseline manifest; pinned references always use their own revision.
    pub fn resolve_at(&mut self, id: &str, baseline: Option<&str>) -> Result<Value> {
        let tx = self.0.transaction()?;
        let manifest: Option<BTreeMap<String, i64>> = match baseline {
            Some(name) => {
                let raw: String = tx.query_row("SELECT manifest FROM baselines WHERE name=?", [name], |r| r.get(0))
                    .optional()?.ok_or("unknown baseline")?;
                Some(serde_json::from_str(&raw)?)
            }
            None => None,
        };
        let doc_rev = match &manifest {
            Some(m) => Some(*m.get(id).ok_or("document absent from baseline")?),
            None => None,
        };
        let raw: String = tx.query_row(
            "SELECT payload FROM revisions WHERE id=?1 AND kind='document' AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",
            params![id, doc_rev],
            |r| r.get(0),
        )?;
        let doc: Value = serde_json::from_str(&raw)?;
        let mut values = Vec::new();
        for (target, field, pin) in doc_refs("document", &doc) {
            let wanted = match (pin, &manifest) {
                (Some(n), _) => Some(n),
                (None, Some(m)) => Some(*m.get(target).ok_or("target absent from baseline")?),
                (None, None) => None,
            };
            let (rev, raw): (i64, String) = tx.query_row(
                "SELECT rev, payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",
                params![target, wanted],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let p: Value = serde_json::from_str(&raw)?;
            values.push(json!({"id": target, "rev": rev, "value": p[field]}));
        }
        tx.commit()?;
        Ok(json!({"text": doc["text"], "resolved": values}))
    }

    /// Objects whose latest revision depends, directly or transitively, on `id` through a
    /// floating reference. Pinned references never propagate change.
    pub fn impact(&self, id: &str) -> Result<Vec<String>> {
        let mut q = self.0.prepare(&format!(
            "WITH RECURSIVE live(src, dst) AS (
                 SELECT r.src, r.dst FROM refs r JOIN ({LATEST}) l ON l.id=r.src AND l.rev=r.src_rev WHERE r.pin IS NULL),
             hit(id) AS (SELECT src FROM live WHERE dst=?1 UNION SELECT live.src FROM live JOIN hit ON live.dst=hit.id)
             SELECT id FROM hit WHERE id<>?1 ORDER BY id"
        ))?;
        let rows = q.query_map([id], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Rebuild every projection in an empty database by re-applying, and so re-validating,
    /// each journal record in order.
    pub fn replay(&self, destination: &mut Store) -> Result<usize> {
        let mut q = self.0.prepare("SELECT record FROM journal ORDER BY seq")?;
        let records = q.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
        let tx = destination.0.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let occupied: i64 = tx.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?;
        if occupied != 0 {
            return Err("replay destination must be empty".into());
        }
        for raw in &records {
            apply(&tx, &serde_json::from_str(raw)?)?;
        }
        tx.commit()?;
        Ok(records.len())
    }
}

/// Validate one journal record against current projections, append it to the journal and
/// update projections. Used both for new writes and for replay, so both enforce the same rules.
fn apply(tx: &Transaction, record: &Value) -> Result<()> {
    let s = |k: &str| record[k].as_str().ok_or_else(|| format!("journal record missing {k}"));
    match s("op")? {
        op @ ("put" | "restore" | "transfer") => {
            let (id, kind, actor, payload) = (s("id")?, s("kind")?, s("actor")?, &record["payload"]);
            let authority = s("authority")?;
            let rev = record["rev"].as_i64().ok_or("journal record missing rev")?;
            if id.trim().is_empty() || actor.trim().is_empty() || authority.trim().is_empty() {
                return Err("missing identity, actor or authority".into());
            }
            validate(kind, payload)?;
            let previous: Option<(i64, String, String, String)> = tx
                .query_row("SELECT rev, kind, authority, payload FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1", [id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .optional()?;
            if previous.as_ref().map_or(0, |p| p.0).checked_add(1) != Some(rev) {
                return Err("revision conflict".into());
            }
            // Authority rules (ADR-0004): the creator is the first authority; only the current
            // authority may write; only `transfer` may change authority, and not the payload.
            match &previous {
                None if op != "put" || authority != actor => return Err("a new object is created by put with the actor as authority".into()),
                None => {}
                Some((_, prev_kind, current, prev_payload)) => {
                    if prev_kind != kind {
                        return Err("type is immutable".into());
                    }
                    if actor != current {
                        return Err(format!("actor '{actor}' is not the authority for '{id}' (authority: '{current}')").into());
                    }
                    if op == "transfer" && serde_json::from_str::<Value>(prev_payload)? != *payload {
                        return Err("transfer must not change the payload".into());
                    }
                    if op != "transfer" && authority != current {
                        return Err("only transfer may change authority".into());
                    }
                }
            }
            for (target, field, pin) in doc_refs(kind, payload) {
                let raw: String = tx
                    .query_row(
                        "SELECT payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",
                        params![target, pin],
                        |r| r.get(0),
                    )
                    .optional()?
                    .ok_or("reference target not found")?;
                if serde_json::from_str::<Value>(&raw)?.get(field).is_none() {
                    return Err("missing target field".into());
                }
            }
            // A new revision must keep every field that live floating references point to.
            let mut q = tx.prepare(&format!(
                "SELECT r.field FROM refs r JOIN ({LATEST}) l ON l.id=r.src AND l.rev=r.src_rev WHERE r.dst=? AND r.pin IS NULL"
            ))?;
            for field in q.query_map([id], |r| r.get::<_, String>(0))? {
                if payload.get(field?).is_none() {
                    return Err("update breaks floating reference".into());
                }
            }
            tx.execute("INSERT INTO journal(record) VALUES (?)", [record.to_string()])?;
            let seq = tx.last_insert_rowid();
            tx.execute("INSERT INTO revisions VALUES (?1,?2,?3,?4,?5,?6,?7)", params![id, rev, kind, payload.to_string(), actor, authority, seq])?;
            for (target, field, pin) in doc_refs(kind, payload) {
                tx.execute("INSERT INTO refs VALUES (?1,?2,?3,?4,?5)", params![id, rev, target, field, pin])?;
            }
        }
        "baseline" => {
            let name = s("name")?;
            if s("actor")?.trim().is_empty() {
                return Err("missing actor".into());
            }
            let manifest: BTreeMap<String, i64> = serde_json::from_value(record["manifest"].clone())?;
            if tx.query_row("SELECT 1 FROM baselines WHERE name=?", [name], |_| Ok(())).optional()?.is_some() {
                return Err("baseline already exists".into());
            }
            for (id, rev) in &manifest {
                let exists: i64 = tx.query_row("SELECT COUNT(*) FROM revisions WHERE id=?1 AND rev=?2", params![id, rev], |r| r.get(0))?;
                if exists != 1 {
                    return Err("baseline references missing revision".into());
                }
            }
            tx.execute("INSERT INTO journal(record) VALUES (?)", [record.to_string()])?;
            tx.execute("INSERT INTO baselines VALUES (?1,?2)", params![name, record["manifest"].to_string()])?;
        }
        _ => return Err("unknown journal operation".into()),
    }
    Ok(())
}

fn validate(kind: &str, value: &Value) -> Result<()> {
    match kind {
        "data" if value.is_object() => Ok(()),
        "document" if value["text"].is_string() && value["refs"].is_array() => {
            for r in value["refs"].as_array().into_iter().flatten() {
                let pin_ok = r["rev"].is_null() || r["rev"].as_i64().is_some_and(|n| n > 0);
                if r["id"].as_str().is_none_or(str::is_empty) || !r["field"].is_string() || !pin_ok {
                    return Err("invalid reference".into());
                }
            }
            Ok(())
        }
        _ => Err("invalid object type or payload".into()),
    }
}

/// `(target, field, pinned revision)` for each reference of an already validated payload.
fn doc_refs<'a>(kind: &str, payload: &'a Value) -> Vec<(&'a str, &'a str, Option<i64>)> {
    if kind != "document" {
        return Vec::new();
    }
    payload["refs"].as_array().into_iter().flatten()
        .map(|r| (r["id"].as_str().unwrap_or_default(), r["field"].as_str().unwrap_or_default(), r["rev"].as_i64()))
        .collect()
}
