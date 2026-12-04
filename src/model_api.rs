//! Transport-independent model operations. Caller supplies authenticated or explicitly local actor.
use crate::{Result,Store};
use serde_json::{json,Value};
pub fn dispatch(s:&mut Store,p:&Value,actor:&str)->Result<Value>{
    let str_arg=|key:&str|p[key].as_str().ok_or_else(||format!("Missing {key}"));
    let rev=||p["expected"].as_i64().ok_or("Missing expected revision");
    Ok(match str_arg("op")?{
        "what-if"=>s.what_if(str_arg("id")?,rev()?,p["payload"].clone(),actor)?,
        "coverage"=>s.coverage(&p["rule"],p["baseline"].as_str())?,
        "reconcile"=>s.reconcile(&p["plan"])?,
        "semantic-context"=>s.semantic_context()?,
        "trace"=>s.trace(str_arg("id")?,p["baseline"].as_str(),1000)?,
        "import-preview"=>s.semantic_import(&p["plan"],actor,None)?,
        "import-commit"=>s.semantic_import(&p["plan"],actor,Some(str_arg("approval")?))?,
        "ontologies"=>s.ontologies()?,
        "list"=>s.list()?,
        "get"=>json!(s.get(str_arg("id")?,p["revision"].as_i64())?),
        "put"=>json!(s.put(str_arg("id")?,str_arg("kind")?,rev()?,p["payload"].clone(),actor)?),
        "template"=>json!(s.put(str_arg("id")?,"document",rev()?,crate::template_payload(str_arg("text")?)?,actor)?),
        "resolve"=>s.resolve_at(str_arg("id")?,p["baseline"].as_str())?,
        "impact"=>json!(s.impact(str_arg("id")?)?),
        "history"=>json!(s.history(str_arg("id")?)?),
        "baselines"=>s.list_baselines()?,
        "baseline"=>s.baseline(str_arg("name")?,actor)?,
        "restore"=>json!(s.restore(str_arg("id")?,p["revision"].as_i64().ok_or("Missing restore revision")?,rev()?,actor)?),
        "verify"=>s.verify()?,
        _=>return Err("Unknown operation".into()),
    })
}
