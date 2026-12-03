use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct Store(Connection);

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
          CREATE TABLE IF NOT EXISTS revisions(id TEXT NOT NULL, rev INTEGER NOT NULL, kind TEXT NOT NULL, payload TEXT NOT NULL, actor TEXT NOT NULL, PRIMARY KEY(id,rev));
          CREATE TABLE IF NOT EXISTS events(seq INTEGER PRIMARY KEY, id TEXT NOT NULL, rev INTEGER NOT NULL, action TEXT NOT NULL, FOREIGN KEY(id,rev) REFERENCES revisions(id,rev));
          CREATE TABLE IF NOT EXISTS baselines(name TEXT PRIMARY KEY, manifest TEXT NOT NULL);")?;
        Ok(Self(c))
    }

    fn validate(kind: &str, value: &Value) -> Result<()> {
        match kind {
            "data" if value.is_object() => Ok(()),
            "document" if value.get("text").and_then(Value::as_str).is_some() && value.get("refs").and_then(Value::as_array).is_some() => {
                for r in value["refs"].as_array().unwrap() {
                    if r["id"].as_str().filter(|s| !s.is_empty()).is_none()
                        || r["field"].as_str().is_none()
                        || (!r["rev"].is_null() && r["rev"].as_u64().filter(|n| *n > 0 && *n <= i64::MAX as u64).is_none()) {
                        return Err("invalid reference".into());
                    }
                }
                Ok(())
            }
            _ => Err("invalid object type or payload".into()),
        }
    }

    pub fn put(&mut self, id: &str, kind: &str, expected: i64, value: Value, actor: &str) -> Result<i64> {
        self.write(id, kind, expected, value, actor, "put")
    }

    fn write(&mut self, id: &str, kind: &str, expected: i64, value: Value, actor: &str, action: &str) -> Result<i64> {
        if id.trim().is_empty() || actor.trim().is_empty() { return Err("missing identity or actor".into()); }
        Self::validate(kind, &value)?;
        let tx = self.0.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let previous: Option<(i64, String)> = tx.query_row("SELECT rev,kind FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1", [id], |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
        let actual = previous.as_ref().map_or(0, |p| p.0);
        if expected != actual { return Err("revision conflict".into()); }
        if previous.as_ref().is_some_and(|p| p.1 != kind) { return Err("type is immutable".into()); }
        if kind == "document" {
            for r in value["refs"].as_array().unwrap() {
                let target = r["id"].as_str().unwrap();
                let revision = r["rev"].as_i64();
                let raw: String = tx.query_row("SELECT payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1", params![target, revision], |row| row.get(0))?;
                let payload: Value = serde_json::from_str(&raw)?;
                if payload.get(r["field"].as_str().unwrap()).is_none() { return Err("missing target field".into()); }
            }
        }
        // Prevent floating references from silently losing an existing field.
        if actual > 0 {
            let mut q = tx.prepare("SELECT payload FROM revisions r WHERE kind='document' AND rev=(SELECT MAX(rev) FROM revisions WHERE id=r.id)")?;
            let rows = q.query_map([], |r| r.get::<_,String>(0))?;
            for row in rows {
                let doc: Value = serde_json::from_str(&row?)?;
                for r in doc["refs"].as_array().unwrap() {
                    if r["id"].as_str()==Some(id) && r["rev"].is_null() && value.get(r["field"].as_str().unwrap()).is_none() { return Err("update breaks floating reference".into()); }
                }
            }
        }
        let rev = actual.checked_add(1).ok_or("revision overflow")?;
        tx.execute("INSERT INTO revisions VALUES (?1,?2,?3,?4,?5)", params![id,rev,kind,value.to_string(),actor])?;
        tx.execute("INSERT INTO events(id,rev,action) VALUES (?1,?2,?3)", params![id,rev,action])?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn get(&self, id: &str, rev: Option<i64>) -> Result<(i64,String,Value)> {
        let (n,k,p): (i64,String,String) = self.0.query_row("SELECT rev,kind,payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1", params![id,rev], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        Ok((n,k,serde_json::from_str(&p)?))
    }

    pub fn history(&self,id:&str) -> Result<Vec<(i64,String,Value)>> {
        let mut q=self.0.prepare("SELECT rev,actor,payload FROM revisions WHERE id=? ORDER BY rev")?;
        let rows=q.query_map([id],|r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))?;
        let mut out=Vec::new();
        for row in rows { let (n,a,p)=row?; out.push((n,a,serde_json::from_str(&p)?)); }
        Ok(out)
    }

    pub fn restore(&mut self,id:&str,rev:i64,expected:i64,actor:&str)->Result<i64>{
        let (_,kind,p)=self.get(id,Some(rev))?;
        self.write(id,&kind,expected,p,actor,"restore")
    }

    pub fn resolve(&mut self,id:&str)->Result<Value>{
        self.resolve_at(id,None)
    }

    pub fn resolve_at(&mut self,id:&str,baseline:Option<&str>)->Result<Value>{
        let tx=self.0.transaction()?;
        let manifest:Option<BTreeMap<String,i64>>=baseline.map(|name| -> Result<_> {
            let raw:String=tx.query_row("SELECT manifest FROM baselines WHERE name=?",[name],|r|r.get(0))?;
            Ok(serde_json::from_str(&raw)?)
        }).transpose()?;
        let doc_rev=manifest.as_ref().map(|m|m.get(id).copied().ok_or("document absent from baseline")).transpose()?;
        let raw:String=tx.query_row("SELECT payload FROM revisions WHERE id=?1 AND kind='document' AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",params![id,doc_rev],|r|r.get(0))?;
        let doc:Value=serde_json::from_str(&raw)?;
        let mut values=Vec::new();
        for r in doc["refs"].as_array().unwrap(){
            let target=r["id"].as_str().unwrap();
            let wanted=match (r["rev"].as_i64(),&manifest){(Some(n),_)=>Some(n),(None,Some(m))=>Some(*m.get(target).ok_or("target absent from baseline")?),(None,None)=>None};
            let (rev,raw):(i64,String)=tx.query_row("SELECT rev,payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",params![target,wanted],|row|Ok((row.get(0)?,row.get(1)?)))?;
            let p:Value=serde_json::from_str(&raw)?;
            values.push(serde_json::json!({"id":r["id"],"rev":rev,"value":p[r["field"].as_str().unwrap()]}));
        }
        tx.commit()?;
        Ok(serde_json::json!({"text":doc["text"],"resolved":values}))
    }

    pub fn impact(&self,id:&str)->Result<Vec<String>>{
        let mut q=self.0.prepare("SELECT id,payload FROM revisions r WHERE kind='document' AND rev=(SELECT MAX(rev) FROM revisions WHERE id=r.id)")?;
        let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?;
        let mut edges:BTreeMap<String,Vec<String>>=BTreeMap::new();
        for row in rows {let (doc,p)=row?;let p:Value=serde_json::from_str(&p)?;for r in p["refs"].as_array().unwrap(){if r["rev"].is_null(){edges.entry(r["id"].as_str().unwrap().to_owned()).or_default().push(doc.clone());}}}
        let mut seen=BTreeSet::from([id.to_owned()]);let mut todo=vec![id.to_owned()];
        while let Some(n)=todo.pop(){if let Some(children)=edges.get(&n){for child in children{if seen.insert(child.clone()){todo.push(child.clone());}}}}
        seen.remove(id);Ok(seen.into_iter().collect())
    }

    pub fn baseline(&mut self,name:&str)->Result<Value>{
        let tx=self.0.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let manifest={
            let mut q=tx.prepare("SELECT id,MAX(rev) FROM revisions GROUP BY id ORDER BY id")?;
            let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))?;
            let mut map=BTreeMap::new();for row in rows{let (id,rev)=row?;map.insert(id,rev);}serde_json::to_value(map)?
        };
        tx.execute("INSERT INTO baselines VALUES (?1,?2)",params![name,manifest.to_string()])?;tx.commit()?;Ok(manifest)
    }
}
