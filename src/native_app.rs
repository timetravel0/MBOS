//! Native application manifest contract, independent of OS transport.
use crate::Result;
use serde_json::Value;
use std::collections::BTreeSet;
pub fn validate(v: &Value) -> Result<()> {
    let o = v.as_object().ok_or("manifest must be object")?;
    if o.len() != 6
        || ![
            "version",
            "entry",
            "uid",
            "requires",
            "capabilities",
            "limits",
        ]
        .iter()
        .all(|k| o.contains_key(*k))
    {
        return Err("invalid manifest fields".into());
    }
    if v["version"]
        .as_str()
        .is_none_or(|s| s.is_empty() || s.len() > 64)
    {
        return Err("invalid version".into());
    }
    if !matches!(
        v["entry"].as_str(),
        Some(
            "model-explorer"
                | "document-studio"
                | "system-manager"
                | "security-center"
                | "ai-control-center"
        )
    ) {
        return Err("unknown built-in application".into());
    }
    // 61900–61999 are reserved for system principals (web gateway 61900, parser 61950).
    if v["uid"]
        .as_u64()
        .is_none_or(|u| !(61000..=61899).contains(&u))
    {
        return Err("invalid UID".into());
    }
    let mut deps = BTreeSet::new();
    for d in v["requires"].as_array().ok_or("requires array")? {
        let d = d.as_str().ok_or("invalid dependency")?;
        id(d)?;
        if !deps.insert(d) {
            return Err("duplicate dependency".into());
        }
    }
    let mut grants = BTreeSet::new();
    for c in v["capabilities"].as_array().ok_or("capabilities array")? {
        if c.as_object().is_none_or(|o| o.len() != 2) {
            return Err("invalid capability".into());
        }
        let resource = c["resource"].as_str().ok_or("resource required")?;
        id(resource)?;
        if resource.starts_with("runtime-") {
            return Err("reserved resource".into());
        }
        let op = c["operation"]
            .as_str()
            .filter(|o| matches!(*o, "read" | "propose"))
            .ok_or("unsupported app capability")?;
        if !grants.insert((resource, op)) {
            return Err("duplicate capability".into());
        }
    }
    let l = &v["limits"];
    if l.as_object().is_none_or(|o| o.len() != 2)
        || l["memory_mib"]
            .as_u64()
            .is_none_or(|n| !(32..=256).contains(&n))
        || l["cpu_seconds"]
            .as_u64()
            .is_none_or(|n| !(1..=60).contains(&n))
    {
        return Err("invalid limits".into());
    }
    Ok(())
}
fn id(s: &str) -> Result<()> {
    if s.is_empty()
        || s.len() > 100
        || s.starts_with('.')
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err("invalid ID".into());
    }
    Ok(())
}
