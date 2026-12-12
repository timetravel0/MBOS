//! Versioned ontology and typed instance validation, executed during writes AND replay.
use crate::{check_id, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

fn object<'a>(v: &'a Value, label: &str) -> Result<&'a Map<String, Value>> {
    v.as_object()
        .ok_or_else(|| format!("{label} must be an object").into())
}
fn keys(v: &Map<String, Value>, allowed: &[&str]) -> Result<()> {
    for k in v.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("unknown key {k}").into());
        }
    }
    Ok(())
}
fn name(v: &Value) -> Result<&str> {
    let s = v.as_str().ok_or("expected name")?;
    check_id(s)?;
    Ok(s)
}
fn kind(v: &Value) -> Result<&str> {
    let s = v.as_str().ok_or("missing property type")?;
    if !matches!(s, "string" | "integer" | "number" | "boolean" | "date") {
        return Err("unsupported property type".into());
    }
    Ok(s)
}
fn date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let (y, m, d) = (
        s[..4].parse::<u32>().unwrap_or(0),
        s[5..7].parse::<u32>().unwrap_or(0),
        s[8..].parse::<u32>().unwrap_or(0),
    );
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    y > 0 && d > 0 && d <= max
}
fn value_type(v: &Value, t: &str) -> bool {
    match t {
        "string" => v.is_string(),
        "integer" => v.as_i64().is_some(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "date" => v.as_str().is_some_and(date),
        _ => false,
    }
}
fn property(v: &Value) -> Result<()> {
    let p = object(v, "property")?;
    keys(p, &["type", "required", "unit", "min", "max", "enum"])?;
    let t = kind(&v["type"])?;
    if p.contains_key("required") && !v["required"].is_boolean() {
        return Err("required must be boolean".into());
    }
    if p.contains_key("unit")
        && (!matches!(t, "integer" | "number") || v["unit"].as_str().is_none_or(str::is_empty))
    {
        return Err("unit requires numeric property and nonempty string".into());
    }
    for k in ["min", "max"] {
        if p.contains_key(k) && (!matches!(t, "integer" | "number") || !value_type(&v[k], t)) {
            return Err("invalid numeric bound".into());
        }
    }
    if let (Some(a), Some(b)) = (v["min"].as_f64(), v["max"].as_f64()) {
        if a > b {
            return Err("min exceeds max".into());
        }
    }
    if let Some(e) = p.get("enum") {
        let values = e.as_array().ok_or("enum must be array")?;
        if values.is_empty() || values.iter().any(|x| !value_type(x, t)) {
            return Err("invalid enum values".into());
        }
        for (i, x) in values.iter().enumerate() {
            if values[..i].contains(x) {
                return Err("duplicate enum".into());
            }
        }
    }
    Ok(())
}
fn cardinality(v: &Value) -> Result<(u64, Option<u64>)> {
    let min = v["min"]
        .as_u64()
        .ok_or("relation min must be unsigned integer")?;
    let max = if v["max"].is_null() {
        None
    } else {
        Some(v["max"].as_u64().ok_or("invalid relation max")?)
    };
    if max.is_some_and(|n| n < min) {
        return Err("relation max below min".into());
    }
    Ok((min, max))
}
pub fn validate_ontology(v: &Value) -> Result<()> {
    keys(object(v, "ontology")?, &["types", "relations"])?;
    let types = object(&v["types"], "types")?;
    if types.is_empty() {
        return Err("ontology requires at least one type".into());
    }
    for (n, t) in types {
        check_id(n)?;
        keys(object(t, "type")?, &["properties", "extends", "identity"])?;
        if !t["extends"].is_null() {
            name(&t["extends"])?;
        }
        for (p, rule) in object(&t["properties"], "properties")? {
            check_id(p)?;
            property(rule)?;
        }
    }
    for (n, t) in types {
        let props = effective(v, n)?;
        if let Some(keys) = t.get("identity") {
            let keys = keys.as_array().ok_or("identity must be array")?;
            if keys.is_empty() {
                return Err("identity cannot be empty".into());
            }
            let mut seen = BTreeSet::new();
            for k in keys {
                let key = name(k)?;
                if !seen.insert(key) || props.get(key).is_none_or(|r| r["required"] != true) {
                    return Err("identity requires distinct required properties".into());
                }
            }
        }
    }
    for (n, r) in object(&v["relations"], "relations")? {
        check_id(n)?;
        keys(object(r, "relation")?, &["from", "to", "min", "max"])?;
        let from = name(&r["from"])?;
        let to = name(&r["to"])?;
        if !types.contains_key(from) || !types.contains_key(to) {
            return Err("relation references unknown type".into());
        }
        cardinality(r)?;
    }
    Ok(())
}
fn load(c: &Connection, id: &str, rev: Option<i64>, kind: &str) -> Result<(i64, Value)> {
    let (n,k,raw):(i64,String,String)=c.query_row("SELECT rev,kind,payload FROM revisions WHERE id=?1 AND (?2 IS NULL OR rev=?2) ORDER BY rev DESC LIMIT 1",params![id,rev],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.ok_or("semantic reference target missing")?;
    if k != kind {
        return Err("semantic reference kind mismatch".into());
    }
    Ok((n, serde_json::from_str(&raw)?))
}
pub(crate) fn validate_instance(
    c: &Connection,
    id: &str,
    v: &Value,
    previous: Option<&Value>,
) -> Result<()> {
    keys(
        object(v, "instance")?,
        &[
            "ontology",
            "ontology_rev",
            "type",
            "properties",
            "relations",
        ],
    )?;
    let ontology = name(&v["ontology"])?;
    let rev = v["ontology_rev"]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or("ontology revision required")?;
    let typ = name(&v["type"])?;
    if let Some(old) = previous {
        if old["ontology"] != v["ontology"] || old["type"] != v["type"] {
            return Err("instance ontology and type identity are immutable".into());
        }
    }
    let (_, schema) = load(c, ontology, Some(rev), "ontology")?;
    let rules = effective(&schema, typ)?;
    let props = object(&v["properties"], "instance properties")?;
    for (k, x) in props {
        let rule = rules
            .get(k)
            .ok_or_else(|| format!("unknown property {k}"))?;
        let t = kind(&rule["type"])?;
        if !value_type(x, t) {
            return Err(format!("invalid type for {k}").into());
        }
        if let Some(e) = rule["enum"].as_array() {
            if !e.contains(x) {
                return Err(format!("value outside enum for {k}").into());
            }
        }
        if let Some(n) = x.as_f64() {
            if rule["min"].as_f64().is_some_and(|m| n < m)
                || rule["max"].as_f64().is_some_and(|m| n > m)
            {
                return Err(format!("value outside bounds for {k}").into());
            }
        }
    }
    for (k, r) in &rules {
        if r["required"] == true && !props.contains_key(k) {
            return Err(format!("required property missing: {k}").into());
        }
    }
    if let Some(keys) = schema["types"][typ]["identity"].as_array() {
        if let Some(old) = previous {
            for k in keys {
                let k = name(k)?;
                if old["properties"][k] != v["properties"][k] {
                    return Err("identity property is immutable".into());
                }
            }
        }
        let mut q=c.prepare("SELECT r.id,r.payload FROM revisions r WHERE r.kind='instance' AND r.rev=(SELECT MAX(rev) FROM revisions WHERE id=r.id) AND r.id<>?")?;
        let rows = q.query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (other, raw) = row?;
            let p: Value = serde_json::from_str(&raw)?;
            if p["ontology"] == ontology
                && p["type"] == typ
                && keys.iter().all(|k| {
                    k.as_str()
                        .is_some_and(|k| p["properties"][k] == v["properties"][k])
                })
            {
                return Err(format!("duplicate semantic identity: {other}").into());
            }
        }
    }
    let relations = v["relations"].as_array().ok_or("relations must be array")?;
    let rules = object(&schema["relations"], "relations")?;
    let mut seen = BTreeSet::new();
    let mut counts = std::collections::BTreeMap::new();
    for edge in relations {
        keys(object(edge, "edge")?, &["type", "target", "rev"])?;
        let rel = name(&edge["type"])?;
        let target = name(&edge["target"])?;
        let pin = if edge["rev"].is_null() {
            None
        } else {
            Some(
                edge["rev"]
                    .as_i64()
                    .filter(|n| *n > 0)
                    .ok_or("invalid target revision")?,
            )
        };
        if !seen.insert((rel, target, pin)) {
            return Err("duplicate semantic relation".into());
        }
        let rule = rules.get(rel).ok_or("unknown relation type")?;
        let (_, other) = load(c, target, pin, "instance")?;
        let (_, target_schema) = load(c, ontology, other["ontology_rev"].as_i64(), "ontology")?;
        if !is_a(&schema, typ, name(&rule["from"])?)?
            || other["ontology"] != ontology
            || !is_a(&target_schema, name(&other["type"])?, name(&rule["to"])?)?
        {
            return Err("relation endpoint type mismatch".into());
        }
        *counts.entry(rel).or_insert(0u64) += 1;
    }
    for (rel, rule) in rules {
        if is_a(&schema, typ, name(&rule["from"])?)? {
            let (min, max) = cardinality(rule)?;
            let count = *counts.get(rel.as_str()).unwrap_or(&0);
            if count < min || max.is_some_and(|n| count > n) {
                return Err(format!("relation cardinality violated: {rel}").into());
            }
        }
    }
    Ok(())
}
/// Semantic links are separate from field references; expose revision and kind explicitly.
pub(crate) fn edges<'a>(kind: &str, v: &'a Value) -> Vec<(&'a str, &'a str, Option<i64>)> {
    if kind != "instance" {
        return Vec::new();
    }
    v["relations"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            (
                e["target"].as_str().unwrap_or_default(),
                e["type"].as_str().unwrap_or_default(),
                e["rev"].as_i64(),
            )
        })
        .collect()
}
pub(crate) fn catalog(c: &Connection) -> Result<Value> {
    let mut q=c.prepare("SELECT id,rev,payload,authority FROM revisions r WHERE kind='ontology' AND rev=(SELECT MAX(rev) FROM revisions WHERE id=r.id) ORDER BY id")?;
    let rows = q.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, rev, raw, authority) = row?;
        out.push(json!({"id":id,"rev":rev,"authority":authority,"schema":serde_json::from_str::<Value>(&raw)?}));
    }
    Ok(json!(out))
}

pub(crate) fn lineage(schema: &Value, typ: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut current = Some(typ.to_owned());
    while let Some(t) = current {
        if out.contains(&t) {
            return Err("ontology inheritance cycle".into());
        }
        let def = schema["types"].get(&t).ok_or("unknown inherited type")?;
        out.push(t);
        current = def["extends"].as_str().map(str::to_owned);
    }
    Ok(out)
}
fn is_a(schema: &Value, typ: &str, parent: &str) -> Result<bool> {
    Ok(lineage(schema, typ)?.iter().any(|t| t == parent))
}
pub(crate) fn effective(schema: &Value, typ: &str) -> Result<Map<String, Value>> {
    let mut result = Map::new();
    for t in lineage(schema, typ)?.iter().rev() {
        for (k, v) in object(&schema["types"][t]["properties"], "properties")? {
            if result.get(k).is_some_and(|old| old != v) {
                return Err("inherited property override is not supported".into());
            }
            result.insert(k.clone(), v.clone());
        }
    }
    Ok(result)
}

pub(crate) fn evolution(old: &Value, new: &Value) -> Result<()> {
    for (typ, def) in object(&old["types"], "types")? {
        let next = new["types"]
            .get(typ)
            .ok_or("existing type removal is not supported")?;
        if def["identity"] != next["identity"] {
            return Err("existing identity definition cannot change".into());
        }
        if def["extends"] != next["extends"] {
            return Err("existing type ancestry cannot change".into());
        }
    }
    Ok(())
}
