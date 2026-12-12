//! Semantic import boundary: AI proposes, deterministic engine validates, authority commits.
use crate::{apply, check_id, digest_of, head, seal, template_payload, Result, LATEST};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing {k}").into())
}
pub(crate) fn rows(c: &Connection, baseline: Option<&str>) -> Result<BTreeMap<String, i64>> {
    if let Some(b) = baseline {
        let raw: String = c.query_row("SELECT manifest FROM baselines WHERE name=?", [b], |r| {
            r.get(0)
        })?;
        return Ok(serde_json::from_str(&raw)?);
    }
    let mut q = c.prepare(LATEST)?;
    let r = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(r.collect::<std::result::Result<_, _>>()?)
}
pub(crate) fn payload(c: &Connection, id: &str, rev: i64) -> Result<(String, Value, String)> {
    let (k, p, a): (String, String, String) = c.query_row(
        "SELECT kind,payload,authority FROM revisions WHERE id=? AND rev=?",
        params![id, rev],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok((k, serde_json::from_str(&p)?, a))
}
pub(crate) fn context(c: &Connection) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    let mut objects = Vec::new();
    for (id, rev) in rows(&tx, None)? {
        let (kind, p, authority) = payload(&tx, &id, rev)?;
        if matches!(kind.as_str(), "ontology" | "instance") {
            objects.push(json!({"id":id,"rev":rev,"kind":kind,"authority":authority,"payload":p}));
        }
    }
    let result = json!({"head":head(&tx)?,"objects":objects,"contract":"mbos.semantic.v1"});
    tx.commit()?;
    Ok(result)
}
/// Bounded bidirectional graph over selected revisions. Pinned historical targets are
/// explicit nodes; their outgoing edges are explored, not silently substituted.
pub(crate) fn trace(
    c: &Connection,
    id: &str,
    baseline: Option<&str>,
    limit: usize,
) -> Result<Value> {
    let tx = c.unchecked_transaction()?;
    let manifest = rows(&tx, baseline)?;
    let root = *manifest.get(id).ok_or("trace root absent")?;
    let cap = limit.clamp(1, 10000);
    let mut edges = Vec::new();
    let mut pending: VecDeque<(String, i64)> =
        manifest.iter().map(|(id, r)| (id.clone(), *r)).collect();
    let mut expanded = BTreeSet::new();
    // Build revision-aware adjacency from selected snapshot; expand pinned targets.
    while let Some((src, rev)) = pending.pop_front() {
        if !expanded.insert((src.clone(), rev)) {
            continue;
        }
        if expanded.len() > 50000 {
            return Err("graph snapshot exceeds 50000 revisions".into());
        }
        let (kind, p, _) = payload(&tx, &src, rev)?;
        let mut links: Vec<(&str, &str, Option<i64>, &str)> = crate::doc_refs(&kind, &p)
            .into_iter()
            .map(|(t, f, r)| (t, f, r, "field"))
            .collect();
        links.extend(
            crate::ontology::edges(&kind, &p)
                .into_iter()
                .map(|(t, f, r)| (t, f, r, "semantic")),
        );
        if kind == "document" {
            if let Some(a) = p["source_artifact"].as_str() {
                links.push((a, "source", Some(1), "provenance"));
            }
        }
        if kind == "import_receipt" {
            if let Some(a) = p["source_artifact"].as_str() {
                links.push((a, "source", Some(1), "provenance"));
            }
            if let Some(d) = p["plan"]["document_id"].as_str() {
                links.push((d, "generated", p["document_rev"].as_i64(), "provenance"));
            }
            for r in p["revisions"].as_array().into_iter().flatten() {
                links.push((
                    string(r, "id")?,
                    "imported",
                    r["rev"].as_i64(),
                    "provenance",
                ));
            }
        }
        for (target, label, pin, edge_kind) in links {
            let target_rev = pin
                .or_else(|| manifest.get(target).copied())
                .ok_or("trace target absent")?;
            if pin.is_some() {
                pending.push_back((target.to_owned(), target_rev));
            }
            edges.push(json!({"source":src,"source_rev":rev,"target":target,"target_rev":target_rev,"label":label,"kind":edge_kind,"pinned":pin.is_some()}));
            if edges.len() > 250000 {
                return Err("graph exceeds 250000 edges".into());
            }
        }
    }
    let mut adjacency: BTreeMap<(String, i64), Vec<usize>> = BTreeMap::new();
    let endpoint = |e: &Value, k: &str, r: &str| -> (String, i64) {
        (
            e[k].as_str().unwrap_or_default().to_owned(),
            e[r].as_i64().unwrap_or(0),
        )
    };
    for (i, e) in edges.iter().enumerate() {
        adjacency
            .entry(endpoint(e, "source", "source_rev"))
            .or_default()
            .push(i);
        adjacency
            .entry(endpoint(e, "target", "target_rev"))
            .or_default()
            .push(i);
    }
    let mut queue = VecDeque::from([(id.to_owned(), root)]);
    let mut visited = BTreeSet::new();
    let mut selected = BTreeSet::new();
    let mut truncated = false;
    while let Some(node) = queue.pop_front() {
        if visited.contains(&node) {
            continue;
        }
        if visited.len() >= cap {
            truncated = true;
            break;
        }
        visited.insert(node.clone());
        for i in adjacency.get(&node).into_iter().flatten() {
            let e = &edges[*i];
            selected.insert(*i);
            let a = endpoint(e, "source", "source_rev");
            let b = endpoint(e, "target", "target_rev");
            if !visited.contains(&a) {
                queue.push_back(a);
            }
            if !visited.contains(&b) {
                queue.push_back(b);
            }
        }
    }
    let nodes: Vec<_> = visited
        .iter()
        .map(|(i, r)| json!({"id":i,"rev":r}))
        .collect();
    let edges: Vec<_> = selected
        .into_iter()
        .map(|i| &edges[i])
        .filter(|e| {
            visited.contains(&endpoint(e, "source", "source_rev"))
                && visited.contains(&endpoint(e, "target", "target_rev"))
        })
        .collect();
    let result = json!({"head":head(&tx)?,"baseline":baseline,"nodes":nodes,"edges":edges,"truncated":truncated});
    tx.commit()?;
    Ok(result)
}

/// A plan is untrusted JSON. Approved source spans must exactly match original UTF-8
/// bytes. This first contract supports text, not PDF layout or inferred facts.
pub(crate) fn import(
    c: &mut Connection,
    plan: &Value,
    actor: &str,
    approve: Option<&str>,
) -> Result<Value> {
    if plan["contract"] != "mbos.semantic.v1" {
        return Err("unknown import contract".into());
    }
    if !plan["unresolved"]
        .as_array()
        .ok_or("unresolved array required")?
        .is_empty()
    {
        return Err("unresolved import issues require review".into());
    }
    let source = string(plan, "source")?;
    if source.len() > 1024 * 1024 {
        return Err("source exceeds 1 MiB".into());
    }
    let source_hash = hash(source);
    let original = plan.get("original");
    if let Some(o) = original {
        validate_original(o)?;
    }
    if plan["source_hash"] != source_hash {
        return Err("source hash mismatch".into());
    }
    string(plan, "planner")?;
    let operations = plan["operations"]
        .as_array()
        .ok_or("operations array required")?;
    if operations.len() > 1000 {
        return Err("invalid operation count".into());
    }
    let document = string(plan, "document_id")?;
    check_id(document)?;
    let template = string(plan, "template")?;
    let mut doc = template_payload(template)?;
    let plan_hash = digest_of(&json!({"plan":plan,"actor":actor}));
    if approve.is_some_and(|h| h != plan_hash) {
        return Err("approval hash mismatch".into());
    }
    let receipt = format!("import-{plan_hash}");
    let artifact = format!(
        "source-{}",
        original
            .and_then(|o| o["sha256"].as_str())
            .unwrap_or(&source_hash)
    );
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing:Option<String>=tx.query_row("SELECT payload FROM revisions WHERE id=? AND kind='import_receipt' ORDER BY rev DESC LIMIT 1",[&receipt],|r|r.get(0)).optional()?;
    if let Some(raw) = existing {
        let v: Value = serde_json::from_str(&raw)?;
        if v["plan_hash"] != plan_hash
            || v["source_hash"] != source_hash
            || v["actor"] != actor
            || v["plan"] != *plan
        {
            return Err("receipt collision".into());
        }
        return Ok(json!({"status":"already_imported","plan_hash":plan_hash,"receipt":receipt}));
    }
    let mut receipts = tx.prepare("SELECT payload FROM revisions WHERE kind='import_receipt'")?;
    let prior = receipts
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(receipts);
    for raw in prior {
        let p: Value = serde_json::from_str(&raw)?;
        if p["source_hash"] == source_hash
            && p["plan"]["document_id"] == document
            && p["plan"].get("original") == original
        {
            return Err(
                "source already imported for this document; reuse existing document".into(),
            );
        }
    }
    if plan["head"] != head(&tx)? {
        return Err("stale import plan".into());
    }
    let mut ids = BTreeSet::new();
    let mut revisions = Vec::new();
    let write = |id: &str, kind: &str, expected: i64, p: Value| -> Result<i64> {
        check_id(id)?;
        let previous: Option<(i64, String)> = tx
            .query_row(
                "SELECT rev,authority FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let current = previous.as_ref().map_or(0, |x| x.0);
        if current != expected {
            return Err("revision conflict".into());
        }
        let authority = previous.as_ref().map_or(actor, |x| x.1.as_str());
        let rev = expected.checked_add(1).ok_or("revision overflow")?;
        let event = seal(
            &tx,
            json!({"op":"put","id":id,"kind":kind,"rev":rev,"payload":p,"actor":actor,"authority":authority}),
        )?;
        apply(&tx, &event)?;
        Ok(rev)
    };
    let old_artifact: Option<String> = tx
        .query_row(
            "SELECT payload FROM revisions WHERE id=? AND rev=1 AND kind='artifact'",
            [&artifact],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(raw) = old_artifact {
        let v: Value = serde_json::from_str(&raw)?;
        if v["sha256"] != source_hash
            || v["text"] != source
            || v["original"]["sha256"] != plan["original"]["sha256"]
        {
            return Err("artifact collision".into());
        }
    } else {
        let mut a = json!({"sha256":source_hash,"text":source,"media_type":"text/plain"});
        if let Some(o) = original {
            a["original"] = o.clone();
        }
        write(&artifact, "artifact", 0, a)?;
    }
    for op in operations {
        let id = string(op, "id")?;
        let kind = string(op, "kind")?;
        if !matches!(kind, "ontology" | "instance")
            || id.starts_with("source-")
            || id.starts_with("import-")
            || id == document
            || !ids.insert(id)
        {
            return Err("invalid or duplicate import operation".into());
        }
        let expected = op["expected"]
            .as_i64()
            .ok_or("expected revision required")?;
        // Explicit anchors per property or relation, not confidence as authority.
        let anchors = op["anchors"].as_array().ok_or("anchors required")?;
        if anchors.is_empty() {
            return Err("at least one source anchor required".into());
        }
        let mut covered = BTreeSet::new();
        for a in anchors {
            let start = usize::try_from(a["start"].as_u64().ok_or("start required")?)?;
            let end = usize::try_from(a["end"].as_u64().ok_or("end required")?)?;
            let quote = string(a, "quote")?;
            let path = string(a, "path")?;
            if start >= end || source.get(start..end) != Some(quote) {
                return Err("source anchor mismatch".into());
            }
            if op["payload"].pointer(path).is_none() {
                return Err("anchor path absent".into());
            }
            covered.insert(path.to_owned());
        }
        if kind == "instance" {
            for k in op["payload"]["properties"]
                .as_object()
                .ok_or("properties required")?
                .keys()
            {
                let path = format!("/properties/{}", k.replace('~', "~0").replace('/', "~1"));
                if !covered.contains(&path) {
                    return Err(format!("missing evidence for {path}").into());
                }
            }
            for (i, _) in op["payload"]["relations"]
                .as_array()
                .ok_or("relations required")?
                .iter()
                .enumerate()
            {
                if !covered.contains(&format!("/relations/{i}")) {
                    return Err("missing relation evidence".into());
                }
            }
        }
        revisions.push(json!({"id":id,"rev":write(id,kind,expected,op["payload"].clone())?}));
    }
    // The document carries the pinned immutable source artifact. Only explicit
    // tokens chosen by the reviewed plan are evaluated.
    doc["source_artifact"] = json!(artifact);
    doc["source_sha256"] = json!(source_hash);
    doc["import_plan"] = json!(plan_hash);
    let expected = plan["document_expected"]
        .as_i64()
        .ok_or("document_expected required")?;
    let doc_rev = write(document, "document", expected, doc)?;
    write(
        &receipt,
        "import_receipt",
        0,
        json!({"plan_hash":plan_hash,"source_hash":source_hash,"actor":actor,"plan":plan,"document_rev":doc_rev,"revisions":revisions,"source_artifact":artifact}),
    )?;
    let result = json!({"status":if approve.is_some(){"committed"}else{"preview"},"plan_hash":plan_hash,"receipt":receipt,"source":artifact,"document_rev":doc_rev,"revisions":revisions});
    if approve.is_some() {
        tx.commit()?;
    } else {
        tx.rollback()?;
    }
    Ok(result)
}

pub(crate) fn validate_artifact(v: &Value) -> Result<()> {
    let source = string(v, "text")?;
    if v["sha256"] != hash(source) {
        return Err("artifact text digest mismatch".into());
    }
    if let Some(o) = v.get("original") {
        validate_original(o)?;
    }
    Ok(())
}
pub(crate) fn validate_receipt(v: &Value) -> Result<()> {
    let actor = string(v, "actor")?;
    if v["plan_hash"] != digest_of(&json!({"plan":v["plan"],"actor":actor})) {
        return Err("receipt plan digest mismatch".into());
    }
    if v["source_hash"] != v["plan"]["source_hash"] {
        return Err("receipt source mismatch".into());
    }
    Ok(())
}

fn validate_original(v: &Value) -> Result<()> {
    let hex = string(v, "hex")?;
    if hex.len() > 16 * 1024 * 1024
        || hex.len() % 2 != 0
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("invalid original bytes or size".into());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let digest = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if v["sha256"] != digest {
        return Err("original digest mismatch".into());
    }
    string(v, "media_type")?;
    Ok(())
}
