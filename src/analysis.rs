//! Deterministic analysis primitives. Unknown semantic consequences remain unknown.
use crate::semantic::{payload, rows};
use crate::{apply, field_value, head, seal, Result, LATEST};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};

pub(crate) fn what_if(
    c: &mut Connection,
    id: &str,
    expected: i64,
    value: Value,
    actor: &str,
) -> Result<Value> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let snapshot = head(&tx)?;
    let (kind, old, authority) = payload(&tx, id, expected)?;
    if rows(&tx, None)?.get(id) != Some(&expected) {
        return Err("revision conflict".into());
    }
    let rev = expected.checked_add(1).ok_or("revision overflow")?;
    let event = seal(
        &tx,
        json!({"op":"put","id":id,"kind":kind,"rev":rev,"payload":value,"actor":actor,"authority":authority}),
    )?;
    apply(&tx, &event)?;
    let mut q=tx.prepare(&format!("SELECT r.src,r.field FROM refs r JOIN ({LATEST}) l ON r.src=l.id AND r.src_rev=l.rev WHERE r.dst=?1 AND r.pin IS NULL ORDER BY r.src,r.field"))?;
    let direct = q
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(q);
    let mut q=tx.prepare(&format!("SELECT r.src,r.relation FROM semantic_edges r JOIN ({LATEST}) l ON r.src=l.id AND r.src_rev=l.rev WHERE r.dst=?1 AND r.pin IS NULL ORDER BY r.src,r.relation"))?;
    let semantic = q
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(q);
    let mut hits = Vec::new();
    let mut queue = VecDeque::new();
    let mut seen = BTreeSet::from([id.to_owned()]);
    for (src, field) in direct {
        if field_value(&old, &field) != field_value(&value, &field) {
            hits.push(json!({"id":src,"reason":"changed referenced field","field":field,"classification":"direct","path":[id,src]}));
            if seen.insert(src.clone()) {
                queue.push_back((src.clone(), vec![id.to_owned(), src]));
            }
        }
    }
    if old != value {
        for (src, rel) in semantic {
            hits.push(json!({"id":src,"reason":"semantic dependency","relation":rel,"classification":"potential","path":[id,src]}));
            if seen.insert(src.clone()) {
                queue.push_back((src.clone(), vec![id.to_owned(), src]));
            }
        }
    }
    // Schema pinning means no automatic migration. Report old instances for explicit review.
    if kind == "ontology" && old != value {
        for (src, r) in rows(&tx, None)? {
            let (k, p, _) = payload(&tx, &src, r)?;
            if k == "instance" && p["ontology"] == id {
                hits.push(json!({"id":src,"classification":"migration_review","schema_rev":p["ontology_rev"]}));
            }
        }
    }
    let mut q=tx.prepare(&format!("SELECT r.src FROM refs r JOIN ({LATEST}) l ON r.src=l.id AND r.src_rev=l.rev WHERE r.dst=?1 AND r.pin IS NULL UNION SELECT r.src FROM semantic_edges r JOIN ({LATEST}) l ON r.src=l.id AND r.src_rev=l.rev WHERE r.dst=?1 AND r.pin IS NULL ORDER BY 1"))?;
    while let Some((node, path)) = queue.pop_front() {
        let dependents = q
            .query_map([&node], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for src in dependents {
            if seen.insert(src.clone()) {
                let mut p = path.clone();
                p.push(src.clone());
                hits.push(json!({"id":src,"classification":"potential","reason":"transitive dependency","path":p}));
                queue.push_back((src, p));
            }
        }
        if seen.len() > 10000 {
            return Err("impact bound exceeded".into());
        }
    }
    drop(q);
    tx.rollback()?;
    Ok(
        json!({"head":snapshot,"id":id,"expected":expected,"impacts":hits,"scope":"modeled dependencies only","unmodeled":"unknown"}),
    )
}

/// Coverage rule: explicit ontology/type and outgoing relation to evidence instance.
/// Evidence is current only when its subject revision field equals selected subject revision.
pub(crate) fn coverage(c: &Connection, rule: &Value, baseline: Option<&str>) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    let manifest = rows(&tx, baseline)?;
    let ontology = rule["ontology"].as_str().ok_or("ontology required")?;
    let subject_type = rule["subject_type"]
        .as_str()
        .ok_or("subject_type required")?;
    let relation = rule["relation"].as_str().ok_or("relation required")?;
    let mut entries = Vec::new();
    let mut passed = 0;
    for (id, rev) in &manifest {
        let (k, p, _) = payload(&tx, id, *rev)?;
        if k != "instance" || p["ontology"] != ontology || p["type"] != subject_type {
            continue;
        }
        let mut statuses = Vec::new();
        for e in p["relations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["type"] == relation)
        {
            let dst = e["target"].as_str().ok_or("missing target")?;
            let r = e["rev"]
                .as_i64()
                .or_else(|| manifest.get(dst).copied())
                .ok_or("missing evidence target")?;
            let (_, evidence, _) = payload(&tx, dst, r)?;
            let props = &evidence["properties"];
            let status = if props["subject_id"] != *id || props["subject_rev"] != *rev {
                "stale"
            } else if props["result"] == "pass" {
                "valid"
            } else if props["result"] == "fail" {
                "failed"
            } else {
                "unknown"
            };
            statuses.push(status);
        }
        let state = if statuses.is_empty() {
            "missing"
        } else if statuses.iter().all(|s| *s == "valid") {
            "valid"
        } else if statuses.contains(&"failed") {
            "failed"
        } else if statuses.contains(&"stale") {
            "stale"
        } else {
            "unknown"
        };
        if state == "valid" {
            passed += 1;
        }
        entries.push(json!({"id":id,"rev":rev,"status":state,"evidence":statuses}));
    }
    let total = entries.len();
    let result = json!({"head":head(&tx)?,"baseline":baseline,"total":total,"valid":passed,"release_ready":total>0&&total==passed,"entries":entries});
    tx.commit()?;
    Ok(result)
}
/// Review aid; exact identity keys are declared in the proposed plan, not inferred
/// from similar names. Never mutates or merges; the validator checks decisions.
pub(crate) fn reconcile(c: &Connection, plan: &Value) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    let manifest = rows(&tx, None)?;
    let mut matches = Vec::new();
    for op in plan["operations"].as_array().ok_or("operations required")? {
        if op["kind"] != "instance" {
            continue;
        }
        let candidate = &op["payload"];
        let id = op["id"].as_str().ok_or("id required")?;
        let schema_id = candidate["ontology"].as_str().ok_or("ontology required")?;
        let schema_rev = candidate["ontology_rev"]
            .as_i64()
            .ok_or("ontology revision required")?;
        let proposed = plan["operations"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| {
                x["id"] == schema_id
                    && x["kind"] == "ontology"
                    && x["expected"].as_i64().and_then(|n| n.checked_add(1)) == Some(schema_rev)
            });
        let schema = if let Some(x) = proposed {
            x["payload"].clone()
        } else {
            payload(&tx, schema_id, schema_rev)?.1
        };
        let typ = candidate["type"].as_str().ok_or("type required")?;
        let keys = schema["types"][typ]["identity"].as_array();
        for (other, rev) in &manifest {
            let (kind, p, authority) = payload(&tx, other, *rev)?;
            if kind != "instance"
                || p["ontology"] != candidate["ontology"]
                || p["type"] != candidate["type"]
            {
                continue;
            }
            let identity = keys.is_some_and(|ks| {
                !ks.is_empty()
                    && ks.iter().all(|k| {
                        k.as_str().is_some_and(|k| {
                            candidate["properties"]
                                .get(k)
                                .is_some_and(|v| !v.is_null() && p["properties"].get(k) == Some(v))
                        })
                    })
            });
            if other == id || identity {
                let mut conflicts = Vec::new();
                if let Some(props) = candidate["properties"].as_object() {
                    for (k, v) in props {
                        if let Some(old) = p["properties"].get(k) {
                            if old != v {
                                conflicts.push(json!({"field":k,"current":old,"proposed":v}));
                            }
                        }
                    }
                }
                matches.push(json!({"candidate":id,"existing":other,"rev":rev,"authority":authority,"match":if other==id{"stable_id"}else{"declared_key"},"conflicts":conflicts}));
            }
        }
    }
    let result = json!({"head":head(&tx)?,"matches":matches,"automatic_merge":false});
    tx.commit()?;
    Ok(result)
}

pub(crate) fn classify(c: &Connection, id: &str, baseline: Option<&str>) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    let manifest = rows(&tx, baseline)?;
    let rev = *manifest.get(id).ok_or("object absent")?;
    let (kind, p, _) = payload(&tx, id, rev)?;
    if kind != "instance" {
        return Err("classification requires instance".into());
    }
    let ontology = p["ontology"].as_str().ok_or("ontology required")?;
    let (_, schema, _) = payload(
        &tx,
        ontology,
        p["ontology_rev"]
            .as_i64()
            .ok_or("schema revision required")?,
    )?;
    let typ = p["type"].as_str().ok_or("type required")?;
    let result = json!({"id":id,"rev":rev,"ontology":ontology,"ontology_rev":p["ontology_rev"],"classes":crate::ontology::lineage(&schema,typ)?,"properties":crate::ontology::effective(&schema,typ)?});
    tx.commit()?;
    Ok(result)
}
/// Compose explicit packages in a single namespace, refusing incompatible definitions.
pub fn compose(packages: &Value) -> Result<Value> {
    let packages = packages.as_array().ok_or("packages must be array")?;
    let mut result = json!({"types":{},"relations":{}});
    for p in packages {
        for section in ["types", "relations"] {
            let target = result[section]
                .as_object_mut()
                .ok_or("invalid composition")?;
            for (name, def) in p[section].as_object().ok_or("package section missing")? {
                if target.get(name).is_some_and(|old| old != def) {
                    return Err(format!("incompatible package definition: {name}").into());
                }
                target.insert(name.clone(), def.clone());
            }
        }
    }
    crate::ontology::validate_ontology(&result)?;
    Ok(result)
}
