//! MBOS Truth Engine.
//!
//! The `journal` table is the single authoritative record (ADR-0003). Every other table
//! (`revisions`, `refs`, `baselines`) is a projection derived from it by [`apply`] and can be
//! rebuilt from scratch with [`Store::replay`].

pub mod analysis;
pub mod capability;
pub mod extract;
pub mod model_api;
pub mod native_app;
pub mod ontology;
pub mod semantic;

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Stored in `PRAGMA user_version`. Databases from other versions are refused, never migrated.
pub const SCHEMA: i64 = 4;

/// Principal that owns runtime objects; root maps to it (ADR-0018).
pub const ADMIN: &str = "runtime-admin";
/// Policy object whose grants let other principals write objects they do not own (ADR-0018).
pub const POLICY: &str = "runtime-policy";

/// Journal actor for an authenticated Linux UID: root is the administrator, others `uid:N`.
pub fn principal(uid: u32) -> String {
    if uid == 0 {
        ADMIN.to_owned()
    } else {
        format!("uid:{uid}")
    }
}

/// `prev` of the first journal record.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS journal(seq INTEGER PRIMARY KEY, digest TEXT NOT NULL UNIQUE, record TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS revisions(id TEXT NOT NULL, rev INTEGER NOT NULL, kind TEXT NOT NULL,
        payload TEXT NOT NULL, actor TEXT NOT NULL, authority TEXT NOT NULL, seq INTEGER NOT NULL REFERENCES journal(seq),
        PRIMARY KEY(id, rev));
    CREATE TABLE IF NOT EXISTS refs(src TEXT NOT NULL, src_rev INTEGER NOT NULL, dst TEXT NOT NULL,
        field TEXT NOT NULL, pin INTEGER, FOREIGN KEY(src, src_rev) REFERENCES revisions(id, rev));
    CREATE INDEX IF NOT EXISTS refs_dst ON refs(dst);
    CREATE TABLE IF NOT EXISTS semantic_edges(src TEXT NOT NULL, src_rev INTEGER NOT NULL, dst TEXT NOT NULL, relation TEXT NOT NULL, pin INTEGER, FOREIGN KEY(src,src_rev) REFERENCES revisions(id,rev));
    CREATE INDEX IF NOT EXISTS semantic_dst ON semantic_edges(dst);
    CREATE TABLE IF NOT EXISTS baselines(name TEXT PRIMARY KEY, manifest TEXT NOT NULL);";

/// Latest revision of every object.
const LATEST: &str = "SELECT id, MAX(rev) AS rev FROM revisions GROUP BY id";

pub struct Store(Connection);

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
        )?;
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let tables: i64 = c.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table'",
            [],
            |r| r.get(0),
        )?;
        if tables > 0 && version != SCHEMA {
            return Err(format!(
                "unsupported database schema {version} (expected {SCHEMA}); create a new database"
            )
            .into());
        }
        c.execute_batch(&format!(
            "BEGIN IMMEDIATE; {TABLES} PRAGMA user_version={SCHEMA}; COMMIT;"
        ))?;
        Ok(Self(c))
    }

    /// Create or update an object. The creating actor becomes the object's authority;
    /// later revisions are accepted only from the current authority (ADR-0004).
    pub fn put(
        &mut self,
        id: &str,
        kind: &str,
        expected: i64,
        value: Value,
        actor: &str,
    ) -> Result<i64> {
        if matches!(kind, "artifact" | "import_receipt") {
            return Err("import records require semantic import".into());
        }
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

    /// Latest object metadata in deterministic order.
    pub fn list(&self) -> Result<Value> {
        let mut q = self.0.prepare(&format!("SELECT r.id,r.rev,r.kind,r.authority FROM revisions r JOIN ({LATEST}) l ON l.id=r.id AND l.rev=r.rev ORDER BY r.id"))?;
        let rows = q.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"rev":r.get::<_,i64>(1)?,"kind":r.get::<_,String>(2)?,"authority":r.get::<_,String>(3)?})))?;
        Ok(json!(rows.collect::<std::result::Result<Vec<_>, _>>()?))
    }

    /// A flat, live file namespace. Each file read uses one database snapshot.
    pub fn model_files(&self) -> Result<Vec<String>> {
        let mut q=self.0.prepare(&format!("SELECT r.id,r.kind FROM revisions r JOIN ({LATEST}) l ON r.id=l.id AND r.rev=l.rev ORDER BY r.id"))?;
        let rows = q.query_map([], |r| {
            let id: String = r.get(0)?;
            let kind: String = r.get(1)?;
            Ok(format!(
                "{id}.{}",
                if kind == "document" { "md" } else { "json" }
            ))
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn model_file(&mut self, name: &str) -> Result<String> {
        let (id, ext) = name.rsplit_once('.').ok_or("invalid model filename")?;
        check_id(id)?;
        let tx = self.0.transaction()?;
        let (kind, raw): (String, String) = tx.query_row(
            "SELECT kind,payload FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let body = match (kind.as_str(), ext) {
            ("data" | "ontology" | "instance" | "artifact" | "import_receipt", "json") => {
                serde_json::to_string_pretty(&serde_json::from_str::<Value>(&raw)?)? + "\n"
            }
            ("document", "md") => {
                let doc = resolve_in(&tx, id, None)?;
                let mut text = doc["rendered"]
                    .as_str()
                    .or_else(|| doc["text"].as_str())
                    .ok_or("missing document text")?
                    .to_owned();
                text.push_str("\n\n");
                for r in doc["resolved"].as_array().into_iter().flatten() {
                    text += &format!(
                        "- `{}.{}` = {} (revision {})\n",
                        r["id"].as_str().unwrap_or_default(),
                        r["field"].as_str().unwrap_or_default(),
                        r["value"],
                        r["rev"]
                    );
                }
                text
            }
            _ => return Err("file type mismatch".into()),
        };
        tx.commit()?;
        Ok(body)
    }

    pub fn classify(&self, id: &str, baseline: Option<&str>) -> Result<Value> {
        analysis::classify(&self.0, id, baseline)
    }
    pub fn what_if(&mut self, id: &str, expected: i64, value: Value, actor: &str) -> Result<Value> {
        analysis::what_if(&mut self.0, id, expected, value, actor)
    }
    pub fn coverage(&self, rule: &Value, baseline: Option<&str>) -> Result<Value> {
        analysis::coverage(&self.0, rule, baseline)
    }
    pub fn reconcile(&self, plan: &Value) -> Result<Value> {
        analysis::reconcile(&self.0, plan)
    }
    pub fn semantic_context(&self) -> Result<Value> {
        semantic::context(&self.0)
    }
    pub fn trace(&self, id: &str, baseline: Option<&str>, limit: usize) -> Result<Value> {
        semantic::trace(&self.0, id, baseline, limit)
    }
    pub fn semantic_import(
        &mut self,
        plan: &Value,
        actor: &str,
        approve: Option<&str>,
    ) -> Result<Value> {
        semantic::import(&mut self.0, plan, actor, approve)
    }
    pub fn ontologies(&self) -> Result<Value> {
        ontology::catalog(&self.0)
    }

    pub fn list_baselines(&self) -> Result<Value> {
        let mut q = self.0.prepare("SELECT name FROM baselines ORDER BY name")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        Ok(json!(rows.collect::<std::result::Result<Vec<_>, _>>()?))
    }

    /// Ids of existing objects starting with `prefix`, in order; uses the primary-key index.
    pub fn ids(&self, prefix: &str) -> Result<Vec<String>> {
        let mut q = self.0.prepare("SELECT DISTINCT id FROM revisions WHERE id >= ?1 AND substr(id,1,length(?1)) = ?1 ORDER BY id")?;
        let rows = q.query_map([prefix], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }
    /// Latest revision number of `id`, without reading its payload.
    pub fn rev(&self, id: &str) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row("SELECT MAX(rev) FROM revisions WHERE id=?", [id], |r| {
                r.get(0)
            })?)
    }

    /// Current authority of `id`, or `None` if the object does not exist.
    pub fn authority(&self, id: &str) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT authority FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    fn write(
        &mut self,
        op: &str,
        id: &str,
        kind: &str,
        expected: i64,
        payload: Value,
        actor: &str,
        authority: &str,
    ) -> Result<i64> {
        let rev = expected.checked_add(1).ok_or("revision overflow")?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let record = seal(
            &tx,
            json!({"op": op, "id": id, "rev": rev, "kind": kind, "payload": payload, "actor": actor, "authority": authority}),
        )?;
        apply(&tx, &record)?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn baseline(&mut self, name: &str, actor: &str) -> Result<Value> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let manifest: BTreeMap<String, i64> = {
            let mut q = tx.prepare(&format!("{LATEST} ORDER BY id"))?;
            let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        let manifest = serde_json::to_value(manifest)?;
        let record = seal(
            &tx,
            json!({"op": "baseline", "name": name, "manifest": manifest, "actor": actor}),
        )?;
        apply(&tx, &record)?;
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
        let result = resolve_in(&tx, id, baseline)?;
        tx.commit()?;
        Ok(result)
    }

    /// Objects whose latest revision depends, directly or transitively, on `id` through a
    /// floating reference. Pinned references never propagate change.
    pub fn impact(&self, id: &str) -> Result<Vec<String>> {
        let mut q = self.0.prepare(&format!(
            "WITH RECURSIVE live(src, dst) AS (
                 SELECT r.src, r.dst FROM refs r JOIN ({LATEST}) l ON l.id=r.src AND l.rev=r.src_rev WHERE r.pin IS NULL
                 UNION SELECT r.src,r.dst FROM semantic_edges r JOIN ({LATEST}) l ON l.id=r.src AND l.rev=r.src_rev WHERE r.pin IS NULL),
             hit(id) AS (SELECT src FROM live WHERE dst=?1 UNION SELECT live.src FROM live JOIN hit ON live.dst=hit.id)
             SELECT id FROM hit WHERE id<>?1 ORDER BY id"
        ))?;
        let rows = q.query_map([id], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Digest of the last journal record: a commitment to the whole history.
    pub fn head(&self) -> Result<String> {
        head(&self.0)
    }

    /// Check the hash chain and every invariant by replaying the journal into memory, then
    /// check that this database's projections equal the rebuilt ones.
    pub fn verify(&self) -> Result<Value> {
        let snapshot = self.0.unchecked_transaction()?;
        let mut fresh = Store::open(":memory:")?;
        let records = replay_from(&snapshot, &mut fresh)?;
        let dump = |c: &Connection| -> Result<Vec<String>> {
            let mut q = c.prepare(
                "SELECT 'r'||json_array(id,rev,kind,payload,actor,authority,seq) FROM revisions
                 UNION ALL SELECT 'f'||json_array(src,src_rev,dst,field,pin) FROM refs
                 UNION ALL SELECT 's'||json_array(src,src_rev,dst,relation,pin) FROM semantic_edges
                 UNION ALL SELECT 'b'||json_array(name,manifest) FROM baselines ORDER BY 1",
            )?;
            let rows = q.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<std::result::Result<_, _>>()?)
        };
        if dump(&snapshot)? != dump(&fresh.0)? {
            return Err("projections differ from journal".into());
        }
        let digest = head(&snapshot)?;
        if digest != fresh.head()? {
            return Err("journal head differs from replay".into());
        }
        snapshot.commit()?;
        Ok(json!({"records": records, "head": digest}))
    }

    /// Write a read-only file view of the model into `dir`, which must not exist (ADR-0006):
    /// `<id>.json` for data, `<id>.md` for documents with references resolved, and
    /// `.mbos-manifest.json` with revision, authority and digest of every file plus the head.
    /// With a baseline, the exact revisions of that baseline are rendered.
    pub fn render(&mut self, dir: &Path, baseline: Option<&str>) -> Result<Value> {
        let tx = self.0.transaction()?;
        let snapshot_head = head(&tx)?;
        let objects: Vec<(String, i64)> = match baseline {
            Some(name) => {
                let raw: String = tx
                    .query_row("SELECT manifest FROM baselines WHERE name=?", [name], |r| {
                        r.get(0)
                    })
                    .optional()?
                    .ok_or("unknown baseline")?;
                serde_json::from_str::<BTreeMap<String, i64>>(&raw)?
                    .into_iter()
                    .collect()
            }
            None => {
                let mut q = tx.prepare(&format!("{LATEST} ORDER BY id"))?;
                let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                rows.collect::<std::result::Result<_, _>>()?
            }
        };
        // Build in a sibling directory and rename at the end, so a failure leaves no partial view.
        let partial = dir.with_file_name(format!(
            ".{}.partial-{}",
            dir.file_name()
                .ok_or("invalid directory")?
                .to_string_lossy(),
            std::process::id()
        ));
        if dir.exists() {
            return Err("render destination must not exist".into());
        }
        std::fs::create_dir(&partial)?;
        let written = Self::render_into(&tx, &partial, &objects, baseline, &snapshot_head);
        match written.and_then(|()| {
            tx.commit()?;
            Ok(std::fs::rename(&partial, dir)?)
        }) {
            Ok(()) => Ok(json!({"dir": dir, "files": objects.len(), "head": snapshot_head})),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&partial);
                Err(e)
            }
        }
    }

    fn render_into(
        tx: &Connection,
        partial: &Path,
        objects: &[(String, i64)],
        baseline: Option<&str>,
        snapshot_head: &str,
    ) -> Result<()> {
        let mut manifest = BTreeMap::new();
        for (id, rev) in objects {
            check_id(id)?;
            let (kind, authority, digest): (String, String, String) = tx.query_row(
                "SELECT r.kind, r.authority, j.digest FROM revisions r JOIN journal j ON j.seq=r.seq WHERE r.id=?1 AND r.rev=?2",
                params![id, rev],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let (file, body) = if kind == "document" {
                let doc = resolve_in(tx, id, baseline)?;
                let mut md = format!(
                    "{}\n\n",
                    doc["rendered"]
                        .as_str()
                        .or_else(|| doc["text"].as_str())
                        .unwrap_or_default()
                );
                for r in doc["resolved"].as_array().into_iter().flatten() {
                    md += &format!(
                        "- `{}.{}` = {} (revision {})\n",
                        r["id"].as_str().unwrap_or_default(),
                        r["field"].as_str().unwrap_or_default(),
                        r["value"],
                        r["rev"]
                    );
                }
                (format!("{id}.md"), md)
            } else {
                (
                    format!("{id}.json"),
                    serde_json::to_string_pretty(&serde_json::from_str::<Value>(&tx.query_row(
                        "SELECT payload FROM revisions WHERE id=?1 AND rev=?2",
                        params![id, rev],
                        |r| r.get::<_, String>(0),
                    )?)?)?
                        + "\n",
                )
            };
            use std::io::Write;
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(partial.join(&file))?
                .write_all(body.as_bytes())?;
            manifest.insert(file, json!({"id": id, "rev": rev, "kind": kind, "authority": authority, "digest": digest}));
        }
        let summary = json!({"head": snapshot_head, "baseline": baseline, "files": manifest});
        std::fs::write(
            partial.join(".mbos-manifest.json"),
            serde_json::to_string_pretty(&summary)? + "\n",
        )?;
        Ok(())
    }

    /// Rebuild every projection in an empty database by re-applying, and so re-validating,
    /// each journal record in order.
    pub fn replay(&self, destination: &mut Store) -> Result<usize> {
        replay_from(&self.0, destination)
    }
}

fn replay_from(source: &Connection, destination: &mut Store) -> Result<usize> {
    let mut q = source.prepare("SELECT digest,record FROM journal ORDER BY seq")?;
    let records = q
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let tx = destination
        .0
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    let occupied: i64 = tx.query_row("SELECT (SELECT COUNT(*) FROM journal)+(SELECT COUNT(*) FROM revisions)+(SELECT COUNT(*) FROM refs)+(SELECT COUNT(*) FROM semantic_edges)+(SELECT COUNT(*) FROM baselines)", [], |r| r.get(0))?;
    if occupied != 0 {
        return Err("replay destination must be empty".into());
    }
    for (digest, raw) in &records {
        let record: Value = serde_json::from_str(raw)?;
        if record["digest"].as_str() != Some(digest.as_str()) {
            return Err("journal digest column mismatch".into());
        }
        apply(&tx, &record)?;
    }
    tx.commit()?;
    Ok(records.len())
}

fn resolve_in(tx: &Connection, id: &str, baseline: Option<&str>) -> Result<Value> {
    let manifest: Option<BTreeMap<String, i64>> = match baseline {
        Some(name) => {
            let raw: String = tx
                .query_row("SELECT manifest FROM baselines WHERE name=?", [name], |r| {
                    r.get(0)
                })
                .optional()?
                .ok_or("unknown baseline")?;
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
        values.push(json!({"id": target, "field": field, "rev": rev, "value": field_value(&p,field).ok_or("missing resolved field")?}));
    }
    let mut result = json!({"text": doc["text"], "resolved": values});
    if doc["template"] == json!(true) {
        result["rendered"] = json!(interpolate(
            doc["text"].as_str().ok_or("invalid template text")?,
            &doc,
            &values
        )?);
    }
    Ok(result)
}

/// Validate one journal record against current projections, append it to the journal and
/// update projections. Used both for new writes and for replay, so both enforce the same rules.
fn apply(tx: &Transaction, record: &Value) -> Result<()> {
    let s = |k: &str| {
        record[k]
            .as_str()
            .ok_or_else(|| format!("journal record missing {k}"))
    };
    // Integrity (ADR-0005): each record names its predecessor's digest and carries its own.
    let digest = s("digest")?;
    if record["ts"].as_u64().is_none() {
        return Err("journal record missing ts".into());
    }
    if s("prev")? != head(tx)? {
        return Err("journal chain broken: prev does not match head".into());
    }
    if digest_of(record) != digest {
        return Err("journal record digest mismatch".into());
    }
    match s("op")? {
        op @ ("put" | "restore" | "transfer") => {
            let (id, kind, actor, payload) =
                (s("id")?, s("kind")?, s("actor")?, &record["payload"]);
            let authority = s("authority")?;
            let rev = record["rev"].as_i64().ok_or("journal record missing rev")?;
            check_id(id)?;
            if actor.trim().is_empty() || authority.trim().is_empty() {
                return Err("missing actor or authority".into());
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
                None if op != "put" || authority != actor => {
                    return Err("a new object is created by put with the actor as authority".into())
                }
                None => {}
                Some((_, prev_kind, current, prev_payload)) => {
                    if prev_kind != kind {
                        return Err("type is immutable".into());
                    }
                    // ADR-0018: a non-authority may write (not restore or transfer) only with a
                    // write grant in the administrator's policy, as it stands at this point.
                    if actor != current
                        && !(op == "put" && current == ADMIN && granted(tx, actor, id, "write")?)
                    {
                        return Err(format!("actor '{actor}' is not the authority for '{id}' (authority: '{current}')").into());
                    }
                    if op == "transfer" && serde_json::from_str::<Value>(prev_payload)? != *payload
                    {
                        return Err("transfer must not change the payload".into());
                    }
                    if op != "transfer" && authority != current {
                        return Err("only transfer may change authority".into());
                    }
                }
            }
            if kind == "ontology" {
                if let Some(p) = &previous {
                    ontology::evolution(&serde_json::from_str::<Value>(&p.3)?, payload)?;
                }
            }
            if matches!(kind, "artifact" | "import_receipt") && previous.is_some() {
                return Err("immutable import record".into());
            }
            if kind == "instance" {
                let old = previous
                    .as_ref()
                    .map(|p| serde_json::from_str::<Value>(&p.3))
                    .transpose()?;
                ontology::validate_instance(tx, id, payload, old.as_ref())?;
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
                if field_value(&serde_json::from_str::<Value>(&raw)?, field).is_none() {
                    return Err("missing target field".into());
                }
            }
            // A new revision must keep every field that live floating references point to.
            let mut q = tx.prepare(&format!(
                "SELECT r.field FROM refs r JOIN ({LATEST}) l ON l.id=r.src AND l.rev=r.src_rev WHERE r.dst=? AND r.pin IS NULL"
            ))?;
            for field in q.query_map([id], |r| r.get::<_, String>(0))? {
                if field_value(payload, &field?).is_none() {
                    return Err("update breaks floating reference".into());
                }
            }
            tx.execute(
                "INSERT INTO journal(digest, record) VALUES (?1,?2)",
                [digest, &record.to_string()],
            )?;
            let seq = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO revisions VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![id, rev, kind, payload.to_string(), actor, authority, seq],
            )?;
            for (target, field, pin) in doc_refs(kind, payload) {
                tx.execute(
                    "INSERT INTO refs VALUES (?1,?2,?3,?4,?5)",
                    params![id, rev, target, field, pin],
                )?;
            }
            for (target, relation, pin) in ontology::edges(kind, payload) {
                tx.execute(
                    "INSERT INTO semantic_edges VALUES (?1,?2,?3,?4,?5)",
                    params![id, rev, target, relation, pin],
                )?;
            }
        }
        "baseline" => {
            let name = s("name")?;
            if s("actor")?.trim().is_empty() {
                return Err("missing actor".into());
            }
            let manifest: BTreeMap<String, i64> =
                serde_json::from_value(record["manifest"].clone())?;
            if tx
                .query_row("SELECT 1 FROM baselines WHERE name=?", [name], |_| Ok(()))
                .optional()?
                .is_some()
            {
                return Err("baseline already exists".into());
            }
            for (id, rev) in &manifest {
                let exists: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM revisions WHERE id=?1 AND rev=?2",
                    params![id, rev],
                    |r| r.get(0),
                )?;
                if exists != 1 {
                    return Err("baseline references missing revision".into());
                }
            }
            tx.execute(
                "INSERT INTO journal(digest, record) VALUES (?1,?2)",
                [digest, &record.to_string()],
            )?;
            tx.execute(
                "INSERT INTO baselines VALUES (?1,?2)",
                params![name, record["manifest"].to_string()],
            )?;
        }
        _ => return Err("unknown journal operation".into()),
    }
    Ok(())
}

/// IDs become file names in rendered views, so they are restricted to a portable, safe set:
/// 1-128 characters from `A-Z a-z 0-9 . _ -`, not starting with `.`.
fn check_id(id: &str) -> Result<()> {
    let ok = (1..=128).contains(&id.len())
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err(format!("invalid object id '{id}'").into())
    }
}

/// Does the latest administrator-owned policy grant `op` on `id` to `actor` (`uid:N`)?
fn granted(c: &Connection, actor: &str, id: &str, op: &str) -> Result<bool> {
    let Some(uid) = actor
        .strip_prefix("uid:")
        .and_then(|n| n.parse::<u64>().ok())
    else {
        return Ok(false);
    };
    let policy: Option<(String, String)> = c
        .query_row(
            "SELECT authority, payload FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1",
            [POLICY],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((authority, raw)) = policy else {
        return Ok(false);
    };
    if authority != ADMIN {
        return Ok(false);
    }
    let p: Value = serde_json::from_str(&raw)?;
    Ok(p["grants"].as_array().is_some_and(|g| {
        g.iter()
            .any(|g| g["uid"].as_u64() == Some(uid) && g["id"] == id && g["op"] == op)
    }))
}

fn head(c: &Connection) -> Result<String> {
    let last = c
        .query_row(
            "SELECT digest FROM journal ORDER BY seq DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(last.unwrap_or_else(|| GENESIS.to_owned()))
}

/// Add timestamp, predecessor digest and own digest to a new record.
fn seal(c: &Connection, mut record: Value) -> Result<Value> {
    // ponytail: wall-clock ms, recorded not trusted; not monotonic across clock changes.
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64;
    record["ts"] = json!(ts);
    record["prev"] = json!(head(c)?);
    record["digest"] = json!(digest_of(&record));
    Ok(record)
}

/// SHA-256 of the record without its `digest` field. serde_json objects keep keys sorted, so
/// the serialization is canonical for records produced by this engine.
pub fn digest_of(record: &Value) -> String {
    let mut r = record.clone();
    if let Some(o) = r.as_object_mut() {
        o.remove("digest");
    }
    Sha256::digest(r.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Parse explicit {{object:field}} or {{object:field@revision}} tokens.
pub fn template_payload(text: &str) -> Result<Value> {
    let mut refs = Vec::new();
    for (_, token) in template_tokens(text)? {
        let (target, field) = token
            .split_once(':')
            .ok_or("template token requires object:field")?;
        check_id(target)?;
        let (field, pin) = match field.split_once('@') {
            Some((f, n)) => (f, Some(n.parse::<i64>()?)),
            None => (field, None),
        };
        if field.is_empty()
            || !field
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            || pin.is_some_and(|n| n <= 0)
        {
            return Err("invalid template field or revision".into());
        }
        let reference = json!({"id":target,"field":field,"rev":pin});
        if !refs.contains(&reference) {
            refs.push(reference);
        }
    }
    Ok(json!({"text":text,"refs":refs,"template":true}))
}

fn template_tokens(text: &str) -> Result<Vec<(std::ops::Range<usize>, &str)>> {
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(i) = text[offset..].find("{{") {
        let start = offset + i;
        let body = start + 2;
        let end = body + text[body..].find("}}").ok_or("unclosed template token")?;
        let token = &text[body..end];
        if token.contains('{') || token.contains('}') {
            return Err("nested template token".into());
        }
        out.push((start..end + 2, token));
        offset = end + 2;
    }
    Ok(out)
}

fn interpolate(text: &str, doc: &Value, values: &[Value]) -> Result<String> {
    let mut result = String::new();
    let mut offset = 0;
    for (range, token) in template_tokens(text)? {
        let (id, field) = token.split_once(':').ok_or("invalid template token")?;
        let (field, pin) = match field.split_once('@') {
            Some((f, n)) => (f, Some(n.parse::<i64>()?)),
            None => (field, None),
        };
        let index = doc["refs"]
            .as_array()
            .ok_or("missing refs")?
            .iter()
            .position(|r| r["id"] == id && r["field"] == field && r["rev"].as_i64() == pin)
            .ok_or("template reference missing")?;
        let value = &values.get(index).ok_or("unresolved template reference")?["value"];
        result.push_str(&text[offset..range.start]);
        if let Some(s) = value.as_str() {
            result.push_str(s);
        } else {
            result.push_str(&value.to_string());
        }
        offset = range.end;
    }
    result.push_str(&text[offset..]);
    Ok(result)
}

fn validate(kind: &str, value: &Value) -> Result<()> {
    match kind {
        "data" | "instance" if value.is_object() => Ok(()),
        "ontology" => ontology::validate_ontology(value),
        "artifact" => semantic::validate_artifact(value),
        "import_receipt" => semantic::validate_receipt(value),
        "document" if value["text"].is_string() && value["refs"].is_array() => {
            if value["template"] == json!(true)
                && template_payload(value["text"].as_str().ok_or("invalid template text")?)?["refs"]
                    != value["refs"]
            {
                return Err("template refs must match tokens".into());
            }
            for r in value["refs"].as_array().into_iter().flatten() {
                let pin_ok = r["rev"].is_null() || r["rev"].as_i64().is_some_and(|n| n > 0);
                if r["id"].as_str().is_none_or(str::is_empty) || !r["field"].is_string() || !pin_ok
                {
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
    payload["refs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            (
                r["id"].as_str().unwrap_or_default(),
                r["field"].as_str().unwrap_or_default(),
                r["rev"].as_i64(),
            )
        })
        .collect()
}

/// Exact top-level keys take precedence; typed properties use explicit properties.NAME paths.
fn field_value<'a>(payload: &'a Value, field: &str) -> Option<&'a Value> {
    payload.get(field).or_else(|| {
        field
            .strip_prefix("properties.")
            .and_then(|key| payload.get("properties")?.get(key))
    })
}
