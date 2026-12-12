//! First local reference monitor. Linux UID is the principal; no caller-selected actor.
//! Only the broker owns the protected database. Root and broker UID are trusted.
use mbos::{Result, Store};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::os::unix::{
    fs::{MetadataExt, PermissionsExt},
    io::AsRawFd,
    net::{UnixListener, UnixStream},
};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use mbos::{principal, ADMIN, POLICY};
// Requests up to 1.5 MiB: a 1 MiB document in base64. Bounded by the connection limits (≤ 96 MiB).
const MAX: usize = 1536 * 1024;
use libc::{pollfd as PollFd, POLLIN, POLLOUT};
#[cfg(target_env = "gnu")]
type Resource = libc::__rlimit_resource_t;
#[cfg(not(target_env = "gnu"))]
type Resource = libc::c_int;
fn limit(resource: Resource, value: u64) -> bool {
    unsafe {
        libc::setrlimit(
            resource,
            &libc::rlimit {
                rlim_cur: value,
                rlim_max: value,
            },
        ) == 0
    }
}
/// PR_SET_PDEATHSIG(SIGKILL), PR_SET_NO_NEW_PRIVS, and the parent is still `parent`.
fn isolate(parent: i32) -> bool {
    unsafe {
        libc::prctl(
            libc::PR_SET_PDEATHSIG,
            libc::SIGKILL as libc::c_ulong,
            0,
            0,
            0,
        ) == 0
            && libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1 as libc::c_ulong, 0, 0, 0) == 0
            && libc::getppid() == parent
    }
}
fn uid(stream: &UnixStream) -> Result<u32> {
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // Kernel fills exactly struct ucred. The fd is borrowed for this call and both output buffers are valid.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut peer as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    if rc != 0 || len as usize != std::mem::size_of::<libc::ucred>() {
        return Err("peer credentials unavailable".into());
    }
    Ok(peer.uid)
}
fn effective_uid() -> u32 {
    unsafe { libc::geteuid() }
}
fn trusted_path(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err("absolute path required".into());
    }
    for p in path.ancestors() {
        let m = std::fs::symlink_metadata(p)?;
        if !m.is_dir() || m.uid() != 0 || (m.mode() & 0o022 != 0 && m.mode() & 0o1000 == 0) {
            return Err("untrusted path ancestor".into());
        }
    }
    Ok(())
}
fn private_dir(path: &Path) -> Result<()> {
    trusted_path(path)?;
    let m = std::fs::symlink_metadata(path)?;
    if !m.is_dir() || m.uid() != effective_uid() || m.mode() & 0o077 != 0 {
        return Err("storage directory must be owned by broker UID, mode 0700".into());
    }
    Ok(())
}
fn check_file(path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(m)
            if m.is_file()
                && m.uid() == effective_uid()
                && m.mode() & 0o077 == 0
                && m.nlink() == 1 =>
        {
            Ok(())
        }
        Ok(_) => Err("unsafe database file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}
fn resource_id(id: &str) -> bool {
    valid_id(id) && id != POLICY && !id.starts_with("runtime-")
}
fn validate_policy(p: &Value) -> Result<()> {
    let entries = p["grants"].as_array().ok_or("grants array required")?;
    if p.as_object().is_none_or(|o| {
        o.keys()
            .any(|k| !matches!(k.as_str(), "grants" | "resources" | "approvals"))
    }) || entries.len() > 10000
    {
        return Err("invalid policy".into());
    }
    // Multi-authority approval (ADR-0019): {"ID":{"required":N,"approvers":[UID,...]}}.
    if let Some(a) = p.get("approvals") {
        let a = a
            .as_object()
            .filter(|a| a.len() <= 1000)
            .ok_or("invalid approvals")?;
        for (id, rule) in a {
            let list = rule["approvers"]
                .as_array()
                .filter(|l| (1..=32).contains(&l.len()))
                .ok_or("invalid approvers")?;
            let uids = list
                .iter()
                .map(|u| u.as_u64().filter(|u| *u <= u32::MAX as u64))
                .collect::<Option<BTreeSet<_>>>()
                .ok_or("invalid approver UID")?;
            let required = rule["required"].as_u64().unwrap_or(0);
            if !resource_id(id)
                || rule.as_object().is_none_or(|o| o.len() != 2)
                || uids.len() != list.len()
                || required == 0
                || required > uids.len() as u64
            {
                return Err("invalid approval rule".into());
            }
        }
    }
    // Host resources opened through `resource-open`: file:NAME/device:NAME {path}, tcp:NAME {address}.
    let resources = match p.get("resources") {
        None => &serde_json::Map::new(),
        Some(r) => r
            .as_object()
            .filter(|r| r.len() <= 1000)
            .ok_or("invalid resources")?,
    };
    for (name, spec) in resources {
        let (kind, _) = name
            .split_once(':')
            .filter(|(_, r)| valid_id(r))
            .ok_or("invalid resource name")?;
        let ok = spec.as_object().is_some_and(|o| o.len() == 1)
            && match kind {
                "file" | "device" => spec["path"].as_str().is_some_and(|x| {
                    x.starts_with('/') && !x.split('/').any(|c| c == ".." || c == ".")
                }),
                "tcp" => spec["address"]
                    .as_str()
                    .is_some_and(|x| x.parse::<std::net::SocketAddr>().is_ok()),
                _ => false,
            };
        if !ok {
            return Err("invalid resource".into());
        }
    }
    let mut seen = BTreeSet::new();
    for g in entries {
        let uid = g["uid"]
            .as_u64()
            .filter(|x| *x > 0 && *x <= u32::MAX as u64)
            .ok_or("invalid principal UID")?;
        let host = |x: &str| resources.contains_key(x);
        let id = g["id"]
            .as_str()
            .filter(|x| resource_id(x) || *x == SERVICES_VIEW || host(x))
            .ok_or("invalid resource id")?;
        let op = g["op"]
            .as_str()
            .filter(|x| {
                matches!(*x, "read" | "write" | "propose")
                    && (id != SERVICES_VIEW || *x == "read")
                    && (!host(id) || *x != "propose")
            })
            .ok_or("invalid capability")?;
        if g.as_object().is_none_or(|o| o.len() != 3) || !seen.insert((uid, id, op)) {
            return Err("invalid or duplicate grant".into());
        }
    }
    Ok(())
}
thread_local! {static POLICY_CACHE:std::cell::RefCell<Option<(i64,Value)>>=const{std::cell::RefCell::new(None)};}
/// The validated policy, parsed once per revision: revisions are immutable and only this
/// broker writes the database.
fn policy(s: &Store) -> Result<(i64, Value)> {
    let current = s.rev(POLICY)?.ok_or("missing policy")?;
    if let Some(hit) = POLICY_CACHE.with(|c| c.borrow().clone().filter(|(r, _)| *r == current)) {
        return Ok(hit);
    }
    let (rev, kind, p) = s.get(POLICY, None)?;
    if kind != "data" || s.authority(POLICY)?.as_deref() != Some(ADMIN) {
        return Err("invalid policy authority".into());
    }
    validate_policy(&p)?;
    POLICY_CACHE.with(|c| *c.borrow_mut() = Some((rev, p.clone())));
    Ok((rev, p))
}
fn allowed(p: &Value, uid: u32, id: &str, op: &str, generation: i64) -> bool {
    use mbos::capability::{permits, Grant, Operation, Request};
    let decode = |s: &str| match s {
        "read" => Some(Operation::Read),
        "write" => Some(Operation::Write),
        "propose" => Some(Operation::Propose),
        _ => None,
    };
    let Ok(active) = u64::try_from(generation) else {
        return false;
    };
    let Some(operation) = decode(op) else {
        return false;
    };
    let request = Request {
        principal: uid,
        resource: id,
        operation,
        generation: active,
    };
    p["grants"].as_array().is_some_and(|a| {
        a.iter().any(|g| {
            let Some(principal) = g["uid"].as_u64().and_then(|n| u32::try_from(n).ok()) else {
                return false;
            };
            let Some(resource) = g["id"].as_str() else {
                return false;
            };
            let Some(operation) = g["op"].as_str().and_then(decode) else {
                return false;
            };
            permits(
                Grant {
                    principal,
                    resource,
                    operation,
                    generation: active,
                },
                request,
                active,
            )
        })
    })
}
fn dispatch(s: &mut Store, services: &mut Services, peer: u32, req: &Value) -> Result<Value> {
    let op = req["op"].as_str().ok_or("denied")?;
    let (generation, p) = policy(s)?;
    let admin = peer == 0;
    let p = if admin {
        p
    } else {
        restrict_app_policy(s, peer, p)?
    };
    if op == "file-read" {
        let name = req["name"].as_str().ok_or("denied")?;
        let (id, ext) = name.rsplit_once('.').ok_or("denied")?;
        if !resource_id(id) {
            return Err("denied".into());
        }
        let mapped = match ext {
            "md" => "render",
            "json" => "read",
            _ => return Err("denied".into()),
        };
        let result = dispatch(s, services, peer, &json!({"op":mapped,"id":id}))?;
        let body = if ext == "md" {
            result["text"].as_str().ok_or("denied")?.to_owned()
        } else {
            serde_json::to_string_pretty(&result["payload"])?
        };
        return Ok(json!({"body":body}));
    }
    if op == "identity" {
        return Ok(json!({"uid":peer,"administrator":admin,"policy_generation":generation}));
    }
    if op == "my-capabilities" {
        let grants = p["grants"].as_array().ok_or("denied")?;
        return Ok(json!(grants
            .iter()
            .filter(|g| g["uid"].as_u64() == Some(peer as u64))
            .collect::<Vec<_>>()));
    }
    if op == "model-admin" {
        if !admin {
            return Err("denied".into());
        }
        let request = &req["request"];
        let operation = request["op"].as_str().ok_or("denied")?;
        if !matches!(
            operation,
            "list"
                | "get"
                | "resolve"
                | "history"
                | "impact"
                | "trace"
                | "classify"
                | "coverage"
                | "what-if"
                | "baselines"
                | "baseline"
                | "verify"
                | "ontologies"
                | "semantic-context"
                | "reconcile"
                | "import-preview"
                | "import-commit"
                | "compose"
        ) {
            return Err("denied".into());
        }
        if operation.starts_with("import-") {
            let plan = &request["plan"];
            let safe = |id: &Value| id.as_str().is_some_and(resource_id);
            if !safe(&plan["document_id"])
                || !plan["operations"]
                    .as_array()
                    .is_some_and(|ops| ops.iter().all(|o| safe(&o["id"])))
            {
                return Err("reserved runtime resource".into());
            }
        }
        // Model API calls are still broker-owned; no database handles leave the process.
        return mbos::model_api::dispatch(s, request, ADMIN);
    }
    if op == "app-call" {
        let app_id = req["app"].as_str().ok_or("denied")?;
        service_key(app_id)?;
        let (_, _, a) = s.get(&format!("{APP_PREFIX}{app_id}"), None)?;
        let app_uid = a["manifest"]["uid"].as_u64().ok_or("denied")? as u32;
        if !admin && peer != app_uid {
            return Err("denied".into());
        }
        if a["desired"] != true || !app_grants(s, &a)? || !services.running(app_id)? {
            return Err("denied".into());
        }
        let call = &req["request"];
        let operation = call["op"].as_str().ok_or("denied")?;
        let entry = a["manifest"]["entry"].as_str().ok_or("denied")?;
        let permitted = match entry {
            "model-explorer" => matches!(operation, "read" | "semantic-read"),
            "document-studio" => operation == "render",
            "ai-control-center" => matches!(operation, "read" | "semantic-read" | "render"),
            _ => false,
        };
        if !permitted {
            return Err("denied".into());
        }
        // Even administrator diagnostics use the application's actual UID policy.
        let result = dispatch(s, services, app_uid, call)?;
        let bytes = serde_json::to_vec(&result)?;
        let computed = services.compute(app_id, &bytes)?;
        return Ok(json!({"result":result,"isolated_compute":computed}));
    }
    if op.starts_with("app-") {
        if !admin {
            return Err("denied".into());
        }
        return services.app(s, op, req);
    }
    if op.starts_with("service-") {
        // Read-only observation for a principal granted read on SERVICES_VIEW (e.g. the web gateway).
        if !(admin
            || op == "service-observe" && allowed(&p, peer, SERVICES_VIEW, "read", generation))
        {
            return Err("denied".into());
        }
        return services.dispatch(s, op, req);
    }
    if op == "resource-open" {
        // Authorize and journal; the connection thread opens the handle and passes the descriptor.
        let id = req["id"].as_str().ok_or("denied")?;
        let mode = req["mode"]
            .as_str()
            .filter(|m| matches!(*m, "read" | "write"))
            .ok_or("denied")?;
        let spec = p["resources"].get(id).cloned().ok_or("denied")?;
        if !admin && !allowed(&p, peer, id, mode, generation) {
            return Err("denied".into());
        }
        // ponytail: granted opens only; denials are not journaled (unbounded growth from any local UID).
        let rev = s.get(RESOURCE_LOG, None).map_or(0, |x| x.0);
        s.put(
            RESOURCE_LOG,
            "data",
            rev,
            json!({"uid":peer,"resource":id,"mode":mode}),
            ADMIN,
        )?;
        return Ok(json!({"resource":id,"mode":mode,"spec":spec}));
    }
    if op == "proposal-mine" {
        // A principal's own proposals and their status, as proposal-review would judge them.
        let mut out = Vec::new();
        for full in s.ids("runtime-proposal-")? {
            let Some(hash) = full.strip_prefix("runtime-proposal-") else {
                continue;
            };
            let (_, _, r) = s.get(&format!("runtime-proposal-{hash}"), None)?;
            if r["uid"].as_u64() != Some(u64::from(peer)) {
                continue;
            }
            let target = r["target"].as_str().ok_or("invalid proposal")?;
            let status = if s
                .history(target)?
                .iter()
                .any(|h| h["payload"]["_runtime_proposal"] == hash)
            {
                "committed"
            } else if s.get(target, None)?.0 != r["expected"].as_i64().unwrap_or(-1)
                || r["policy_generation"] != json!(generation)
            {
                "stale"
            } else {
                "pending"
            };
            out.push(
                json!({"proposal":hash,"target":target,"expected":r["expected"],"status":status}),
            );
        }
        return Ok(json!(out));
    }
    if op == "proposal-pending" {
        // Proposals this principal may approve: listed in the object's rule (root: objects without one).
        let mut out = Vec::new();
        for full in s.ids("runtime-proposal-")? {
            let Some(hash) = full.strip_prefix("runtime-proposal-") else {
                continue;
            };
            let (_, _, r) = s.get(&full, None)?;
            let target = r["target"].as_str().ok_or("invalid proposal")?;
            let rule = p["approvals"].get(target);
            if !rule.map_or(admin, |x| {
                x["approvers"]
                    .as_array()
                    .is_some_and(|l| l.contains(&json!(peer)))
            }) || r["uid"] == json!(peer)
                || !admin && !allowed(&p, peer, target, "read", generation)
            {
                continue;
            }
            if s.history(target)?
                .iter()
                .any(|h| h["payload"]["_runtime_proposal"] == hash)
                || s.get(target, None)?.0 != r["expected"].as_i64().unwrap_or(-1)
                || r["policy_generation"] != json!(generation)
            {
                continue;
            }
            // Document payloads name their references: shown only if the approver can read them all.
            let visible = admin
                || r["payload"]["refs"].as_array().is_none_or(|refs| {
                    refs.iter().all(|x| {
                        x["id"]
                            .as_str()
                            .is_some_and(|d| allowed(&p, peer, d, "read", generation))
                    })
                });
            let approvals = s
                .get(&format!("runtime-approval-{hash}"), None)
                .map_or(json!([]), |x| x.2["approvers"].clone());
            out.push(json!({"proposal":hash,"target":target,"expected":r["expected"],"proposer":r["uid"],"payload":if visible{r["payload"].clone()}else{Value::Null},"approvals":approvals,"required":rule.map_or(json!(1),|x|x["required"].clone())}));
        }
        return Ok(json!(out));
    }
    if matches!(
        op,
        "proposal-submit" | "proposal-review" | "proposal-approve"
    ) {
        return proposal(s, &p, generation, peer, op, req);
    }
    if op == "policy" {
        if !admin {
            return Err("denied".into());
        }
        return Ok(json!({"generation":generation,"policy":p}));
    }
    if op == "policy-replace" {
        if !admin {
            return Err("denied".into());
        }
        validate_policy(&req["policy"])?;
        for g in req["policy"]["grants"].as_array().ok_or("invalid policy")? {
            let id = g["id"].as_str().ok_or("invalid id")?;
            if id == SERVICES_VIEW || req["policy"]["resources"].get(id).is_some() {
                continue;
            } // validated by validate_policy
            if !matches!(
                s.get(id, None)?.1.as_str(),
                "data" | "ontology" | "instance" | "document"
            ) {
                return Err("unsupported resource kind".into());
            }
        }
        let rev = s.put(
            POLICY,
            "data",
            req["expected"]
                .as_i64()
                .ok_or("expected generation required")?,
            req["policy"].clone(),
            ADMIN,
        )?;
        return Ok(json!({"generation":rev}));
    }
    if op == "list" {
        let list = s.list()?;
        let mut visible = Vec::new();
        // One pass over the grants, each decided by `permits` exactly as `allowed` would:
        // linear in objects plus grants instead of objects times grants.
        let readable: BTreeSet<&str> = {
            use mbos::capability::{permits, Grant, Operation, Request};
            let active = u64::try_from(generation).unwrap_or(0);
            p["grants"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| {
                    let id = g["id"].as_str()?;
                    let ok = g["uid"].as_u64() == Some(u64::from(peer))
                        && g["op"] == "read"
                        && permits(
                            Grant {
                                principal: peer,
                                resource: id,
                                operation: Operation::Read,
                                generation: active,
                            },
                            Request {
                                principal: peer,
                                resource: id,
                                operation: Operation::Read,
                                generation: active,
                            },
                            active,
                        );
                    ok.then_some(id)
                })
                .collect()
        };
        for v in list.as_array().ok_or("invalid catalog")? {
            let Some(id) = v["id"].as_str().filter(|id| resource_id(id)) else {
                continue;
            };
            if !(admin || readable.contains(id)) {
                continue;
            }
            if admin || v["kind"] == "data" {
                visible.push(v.clone());
            } else {
                visible.push(json!({"id":id,"kind":v["kind"]}));
            }
        }
        return Ok(json!(visible));
    }
    let id = req["id"]
        .as_str()
        .filter(|x| resource_id(x))
        .ok_or("denied")?;
    match op {
        "history" => {
            // Read grant on the object covers its own past revisions. Document text is omitted:
            // raw templates can name objects this principal cannot read.
            if !admin && !allowed(&p, peer, id, "read", generation) {
                return Err("denied".into());
            }
            Ok(json!(s.history(id)?.iter().map(|r|{
                let shown=matches!(r["kind"].as_str(),Some("data"|"instance"));
                json!({"rev":r["rev"],"actor":r["actor"],"ts":r["ts"],"kind":r["kind"],"payload":if shown{r["payload"].clone()}else{Value::Null}})
            }).collect::<Vec<_>>()))
        }
        "semantic-read" => {
            if !admin && !allowed(&p, peer, id, "read", generation) {
                return Err("denied".into());
            }
            let (rev, kind, v) = s.get(id, None)?;
            if !matches!(kind.as_str(), "instance" | "ontology") {
                return Err("denied".into());
            }
            if kind == "instance" && !admin {
                let schema = v["ontology"]
                    .as_str()
                    .filter(|x| resource_id(x))
                    .ok_or("denied")?;
                if !allowed(&p, peer, schema, "read", generation) {
                    return Err("denied".into());
                }
                for edge in v["relations"].as_array().ok_or("denied")? {
                    let target = edge["target"]
                        .as_str()
                        .filter(|x| resource_id(x))
                        .ok_or("denied")?;
                    if !edge["rev"].is_null() || !allowed(&p, peer, target, "read", generation) {
                        return Err("denied".into());
                    }
                }
            }
            Ok(json!({"id":id,"rev":rev,"kind":kind,"payload":v,"generation":generation}))
        }
        "provision" => {
            if !admin {
                return Err("denied".into());
            }
            let kind = req["kind"]
                .as_str()
                .filter(|k| matches!(*k, "ontology" | "instance" | "document"))
                .ok_or("denied")?;
            let expected = req["expected"]
                .as_i64()
                .ok_or("expected revision required")?;
            let rev = s.put(id, kind, expected, req["payload"].clone(), ADMIN)?;
            Ok(json!({"rev":rev,"generation":generation}))
        }
        "render" => {
            if !admin && !allowed(&p, peer, id, "read", generation) {
                return Err("denied".into());
            }
            let (_, kind, doc) = s.get(id, None).map_err(|_| "denied")?;
            if kind != "document" {
                return Err("denied".into());
            }
            // No raw source metadata, history or graph traversal in restricted mode.
            // Every referenced resource must independently be readable. Nested semantic
            // objects cannot be exposed via whole-object fields; only scalar fields.
            for r in doc["refs"].as_array().ok_or("denied")? {
                let target = r["id"]
                    .as_str()
                    .filter(|x| resource_id(x))
                    .ok_or("denied")?;
                if !admin && !allowed(&p, peer, target, "read", generation) {
                    return Err("denied".into());
                }
                let (_, k, v) = s.get(target, r["rev"].as_i64()).map_err(|_| "denied")?;
                if !admin {
                    // Historical access requires a separate capability not yet implemented.
                    if !r["rev"].is_null() || !matches!(k.as_str(), "data" | "instance") {
                        return Err("denied".into());
                    }
                    let field = r["field"].as_str().ok_or("denied")?;
                    let value = if k == "instance" {
                        v["properties"].get(field.strip_prefix("properties.").ok_or("denied")?)
                    } else {
                        v.get(field)
                    }
                    .ok_or("denied")?;
                    if value.is_object() || value.is_array() {
                        return Err("denied".into());
                    }
                }
            }
            let resolved = s.resolve(id)?;
            Ok(
                json!({"text":resolved["rendered"].as_str().or_else(||resolved["text"].as_str()).ok_or("denied")?,"generation":generation}),
            )
        }
        "read" => {
            if !admin && !allowed(&p, peer, id, "read", generation) {
                return Err("denied".into());
            }
            let (rev, kind, payload) = s.get(id, None).map_err(|_| "denied")?;
            if kind != "data" {
                return Err("denied".into());
            }
            Ok(json!({"id":id,"rev":rev,"payload":payload,"generation":generation}))
        }
        "create" | "write" => {
            if op == "create" && !admin {
                return Err("denied".into());
            }
            if !admin
                && (!allowed(&p, peer, id, "write", generation)
                    || !allowed(&p, peer, id, "read", generation))
            {
                return Err("denied".into());
            }
            let expected = req["expected"]
                .as_i64()
                .ok_or("expected revision required")?;
            if (op == "create" && expected != 0) || (op == "write" && expected <= 0) {
                return Err("invalid expected revision".into());
            }
            if op == "write" && s.get(id, None).map_err(|_| "denied")?.1 != "data" {
                return Err("denied".into());
            }
            let v = &req["payload"];
            if !v.is_object()
                || v.as_object()
                    .is_some_and(|o| o.values().any(|x| x.is_array() || x.is_object()))
            {
                return Err("flat scalar payload required".into());
            }
            if v.as_object()
                .is_some_and(|o| o.keys().any(|k| k.starts_with("_runtime_")))
            {
                return Err("reserved property".into());
            }
            // ADR-0018: the authenticated principal is the journal actor; the engine re-checks
            // the write grant in apply, so replay verifies it too.
            let rev = s.put(id, "data", expected, v.clone(), &principal(peer))?;
            Ok(json!({"rev":rev,"generation":generation}))
        }
        _ => Err("denied".into()),
    }
}
fn read_request(stream: &mut UnixStream) -> Result<Vec<u8>> {
    let mut line = Vec::new();
    // Bound a single request; no long-lived handles, policy checked on each call.
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut buf = [0u8; 4096];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or("request timeout")?;
        if remaining.is_zero() {
            return Err("request timeout".into());
        }
        stream.set_read_timeout(Some(remaining))?;
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Err("invalid request".into());
        }
        line.extend_from_slice(&buf[..n]);
        if line.len() > MAX {
            return Err("request too large".into());
        }
        if line.contains(&b'\n') {
            if line.last() != Some(&b'\n') {
                return Err("invalid request".into());
            }
            return Ok(line);
        }
    }
}
pub fn serve(db: &Path, socket: &Path) -> Result<()> {
    if effective_uid() != 0 {
        return Err("initial runtime requires root broker; use isolated VM".into());
    }
    // Single-threaded startup, before any files are created.
    unsafe {
        libc::umask(0o077);
        if libc::setgroups(0, std::ptr::null()) != 0 {
            return Err("cannot clear broker supplementary groups".into());
        }
    }
    let dir = db.parent().ok_or("storage parent required")?;
    private_dir(dir)?;
    check_file(db)?;
    let lock_path = dir.join(".broker.lock");
    check_file(&lock_path)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path)?;
    // Held for broker lifetime.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("runtime already active".into());
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = db.as_os_str().to_os_string();
        name.push(suffix);
        check_file(Path::new(&name))?;
    }
    let sockdir = socket.parent().ok_or("socket parent required")?;
    trusted_path(sockdir)?;
    let m = std::fs::symlink_metadata(sockdir)?;
    if !m.is_dir() || m.uid() != 0 || m.mode() & 0o022 != 0 {
        return Err("socket directory must be root owned and not group/world writable".into());
    }
    if socket.exists() {
        return Err("socket already exists; remove only after stopping prior broker".into());
    }
    let mut s = Store::open(db)?;
    std::fs::set_permissions(db, std::fs::Permissions::from_mode(0o600))?;
    s.verify()?;
    match s.get(POLICY, None) {
        Ok(_) => {
            policy(&s)?;
        }
        Err(_) => {
            if !s.list()?.as_array().is_some_and(Vec::is_empty) {
                return Err("runtime requires fresh dedicated database".into());
            }
            s.put(POLICY, "data", 0, json!({"grants":[]}), ADMIN)?;
        }
    }
    let executable = std::env::current_exe()?;
    trusted_path(executable.parent().ok_or("executable parent required")?)?;
    let meta = std::fs::symlink_metadata(&executable)?;
    if !meta.is_file() || meta.uid() != 0 || meta.mode() & 0o022 != 0 {
        return Err("runtime executable must be root owned and not group/world writable".into());
    }
    let mut services = Services::default();
    services.reconcile(&mut s, false)?;
    let listener = UnixListener::bind(socket)?;
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o666))?;
    println!("MBOS RUNTIME READY");
    std::io::stdout().flush()?;
    // Connection I/O runs in one thread per connection; only complete requests reach this
    // thread, which alone owns the journal. A slow or stalled client holds only its own thread.
    let (jobs, queue) = std::sync::mpsc::channel::<Job>();
    std::thread::spawn(move || accept(listener, jobs));
    let mut next = Instant::now();
    // Pending jobs per UID. Root first, then one job per UID in turn: a UID with many queued
    // (expensive) requests delays another UID by at most one of its requests.
    let mut pending: BTreeMap<u32, std::collections::VecDeque<Job>> = BTreeMap::new();
    let mut last = 0u32;
    loop {
        if Instant::now() >= next {
            if services.reconcile(&mut s, false).is_err() {
                services = Services::default();
            }
            next = Instant::now() + Duration::from_secs(2);
        }
        if pending.is_empty() {
            match queue.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(job) => pending.entry(job.0).or_default().push_back(job),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(e) => return Err(e.into()),
            }
        }
        while let Ok(job) = queue.try_recv() {
            pending.entry(job.0).or_default().push_back(job);
        }
        let uid = if pending.contains_key(&0) {
            0
        } else {
            pending
                .range(last.saturating_add(1)..)
                .next()
                .or_else(|| pending.iter().next())
                .map(|(u, _)| *u)
                .ok_or("empty queue")?
        };
        let jobs = pending.get_mut(&uid).ok_or("empty queue")?;
        let (peer, request, reply) = jobs.pop_front().ok_or("empty queue")?;
        if jobs.is_empty() {
            pending.remove(&uid);
        }
        if uid != 0 {
            last = uid;
        }
        let response = match route(&mut s, &mut services, peer, &request) {
            Ok(v) => json!({"ok":true,"result":v}),
            Err(_) => json!({"ok":false,"error":"denied or invalid request"}),
        };
        let _ = reply.send(response);
    }
}
type Job = (u32, Value, std::sync::mpsc::Sender<Value>);
/// In-flight connection limits: per non-root UID and overall. Root is exempt so the
/// administrator console can never be locked out by other users, and a UID with no connection
/// in flight is always admitted, so other UIDs together cannot lock it out either.
// ponytail: threads bounded by TOTAL + number of distinct UIDs; fair queues if UIDs become cheap.
const PER_UID: usize = 8;
const TOTAL: usize = 64;
fn accept(listener: UnixListener, jobs: std::sync::mpsc::Sender<Job>) {
    use std::sync::{Arc, Mutex};
    let open: Arc<Mutex<BTreeMap<u32, usize>>> = Arc::default();
    for stream in listener.incoming().flatten() {
        let Ok(peer) = uid(&stream) else {
            continue;
        };
        {
            let mut o = open.lock().unwrap_or_else(|e| e.into_inner());
            let total: usize = o.values().sum();
            let mine = o.get(&peer).copied().unwrap_or(0);
            if peer != 0 && (mine >= PER_UID || total >= TOTAL && mine > 0) {
                continue;
            } // drop: closes the connection
            *o.entry(peer).or_default() += 1;
        }
        let (jobs, open) = (jobs.clone(), open.clone());
        std::thread::spawn(move || {
            let _ = serve_connection(stream, peer, &jobs);
            let mut o = open.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(n) = o.get_mut(&peer) {
                *n -= 1;
                if *n == 0 {
                    o.remove(&peer);
                }
            }
        });
    }
}
fn serve_connection(
    mut stream: UnixStream,
    peer: u32,
    jobs: &std::sync::mpsc::Sender<Job>,
) -> Result<()> {
    let request: Value = serde_json::from_slice(&read_request(&mut stream)?)?;
    if request.get("_internal").is_some() {
        return Err("invalid request".into());
    }
    if peer == GATEWAY_UID
        && matches!(
            request["op"].as_str(),
            Some("session-login" | "session-enroll")
        )
    {
        let response = match password_step(peer, &request, jobs) {
            Ok(v) => json!({"ok":true,"result":v}),
            Err(e) => {
                json!({"ok":false,"error":if e.to_string().starts_with("password must")||e.to_string().starts_with("too many"){e.to_string()}else{"denied or invalid request".into()}})
            }
        };
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        writeln!(stream, "{response}")?;
        return Ok(());
    }
    if request["op"] == "document-extract" {
        // Pure function of the request, no journal access: runs here so parsing never blocks others.
        let response = match sandboxed_extract(&request) {
            Ok(v) => json!({"ok":true,"result":v}),
            Err(e) => json!({"ok":false,"error":format!("document rejected: {e}")}),
        };
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        writeln!(stream, "{response}")?;
        return Ok(());
    }
    let (reply, answer) = std::sync::mpsc::channel();
    let open = request["op"] == "resource-open";
    jobs.send((peer, request, reply))
        .map_err(|_| "broker stopped")?;
    let response = answer.recv_timeout(Duration::from_secs(10))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    if open && response["ok"] == true {
        let r = &response["result"];
        return match open_resource(
            r["resource"].as_str().unwrap_or(""),
            &r["spec"],
            r["mode"].as_str().unwrap_or(""),
        ) {
            Ok(fd) => send_with_fd(&stream, format!("{response}\n").as_bytes(), fd.as_raw_fd()),
            Err(_) => {
                writeln!(
                    stream,
                    "{}",
                    json!({"ok":false,"error":"resource unavailable"})
                )?;
                Ok(())
            }
        };
    }
    writeln!(stream, "{response}")?;
    Ok(())
}
const RESOURCE_LOG: &str = "runtime-resource-access";
/// Opens a governed host resource. Files and devices: no symlink as last component, trusted
/// (root-owned, not writable by others) ancestors, and the expected file type after opening.
fn open_resource(id: &str, spec: &Value, mode: &str) -> Result<std::os::fd::OwnedFd> {
    use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
    let kind = id.split(':').next().unwrap_or("");
    if kind == "tcp" {
        if mode != "write" {
            return Err("tcp requires write".into());
        }
        let address: std::net::SocketAddr =
            spec["address"].as_str().ok_or("invalid address")?.parse()?;
        return Ok(std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2))?.into());
    }
    let path = Path::new(spec["path"].as_str().ok_or("invalid path")?);
    trusted_path(path.parent().ok_or("invalid path")?)?;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(mode == "write")
        .custom_flags(libc::O_NOFOLLOW | libc::O_NOCTTY)
        .open(path)?;
    let t = f.metadata()?.file_type();
    if !(kind == "file" && t.is_file() || kind == "device" && t.is_char_device()) {
        return Err("unexpected file type".into());
    }
    Ok(f.into())
}
/// Sends `data` with one descriptor attached (SCM_RIGHTS); the caller keeps and closes its copy.
fn send_with_fd(stream: &UnixStream, data: &[u8], fd: i32) -> Result<()> {
    let mut iov = libc::iovec {
        iov_base: data.as_ptr() as *mut libc::c_void,
        iov_len: data.len(),
    };
    let mut control = [0u64; 4]; // aligned, larger than CMSG_SPACE(4)
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = unsafe { libc::CMSG_SPACE(4) } as _;
    // SAFETY: msg points at live buffers; CMSG_FIRSTHDR is non-null as controllen >= CMSG_SPACE(4).
    let sent = unsafe {
        let c = libc::CMSG_FIRSTHDR(&msg);
        (*c).cmsg_level = libc::SOL_SOCKET;
        (*c).cmsg_type = libc::SCM_RIGHTS;
        (*c).cmsg_len = libc::CMSG_LEN(4) as _;
        std::ptr::write_unaligned(libc::CMSG_DATA(c).cast::<i32>(), fd);
        libc::sendmsg(stream.as_raw_fd(), &msg, libc::MSG_NOSIGNAL)
    };
    if sent < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    (&*stream).write_all(&data[sent as usize..])?;
    Ok(())
}

const SERVICE_PREFIX: &str = "runtime-service-";
const APP_PREFIX: &str = "runtime-app-";
const OBSERVED_PREFIX: &str = "runtime-observed-";
/// Pseudo-resource: a read grant on it allows `service-observe` and nothing else.
const SERVICES_VIEW: &str = "runtime-services";
fn approval_of(v: &Value) -> Result<String> {
    use sha2::{Digest, Sha256};
    Ok(Sha256::digest(serde_json::to_vec(v)?)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
// Health, not just liveness: an empty frame must be answered within 500 ms.
fn healthy(child: &mut Child) -> bool {
    let (Some(i), Some(o)) = (child.stdin.as_mut(), child.stdout.as_mut()) else {
        return false;
    };
    if i.write_all(&[0; 4]).is_err() {
        return false;
    }
    let mut fd = PollFd {
        fd: o.as_raw_fd(),
        events: POLLIN,
        revents: 0,
    };
    let mut b = [0; 12];
    let ready = unsafe { libc::poll(&mut fd, 1, 500) };
    ready == 1 && o.read_exact(&mut b).is_ok()
}
#[derive(Default)]
struct Services {
    children: BTreeMap<String, Child>,
    config: BTreeMap<String, i64>,
}
impl Drop for Services {
    fn drop(&mut self) {
        for child in self.children.values_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
fn service_key(id: &str) -> Result<String> {
    if !valid_id(id) || id.len() > 100 {
        return Err("invalid service id".into());
    }
    Ok(format!("{SERVICE_PREFIX}{id}"))
}
fn definitions(s: &Store) -> Result<BTreeMap<String, (i64, Value)>> {
    let mut out = BTreeMap::new();
    for full in s.ids(SERVICE_PREFIX)? {
        if let Some(id) = full.strip_prefix(SERVICE_PREFIX) {
            let (r, k, v) = s.get(&service_key(id)?, None)?;
            if k != "data" || s.authority(&service_key(id)?)?.as_deref() != Some(ADMIN) {
                return Err("invalid service authority".into());
            }
            validate_service(&v)?;
            out.insert(id.to_owned(), (r, v));
        }
    }
    for full in s.ids(APP_PREFIX)? {
        if let Some(id) = full.strip_prefix(APP_PREFIX) {
            let (r, k, v) = s.get(&format!("{APP_PREFIX}{id}"), None)?;
            if k != "data" || s.authority(&format!("{APP_PREFIX}{id}"))?.as_deref() != Some(ADMIN) {
                return Err("invalid app authority".into());
            }
            mbos::native_app::validate(&v["manifest"])?;
            if !v["desired"].is_boolean() || out.contains_key(id) {
                return Err("invalid or duplicate app definition".into());
            }
            out.insert(id.to_owned(),(r,json!({"uid":v["manifest"]["uid"],"desired":v["desired"],"requires":v["manifest"]["requires"]})));
        }
    }
    Ok(out)
}
fn validate_service(v: &Value) -> Result<()> {
    // Optional "config": a model data object whose payload sets the worker limits (ASC-08 C).
    if v.get("config")
        .is_some_and(|c| !c.as_str().is_some_and(resource_id))
    {
        return Err("invalid service config".into());
    }
    if v.as_object()
        .is_none_or(|o| o.len() != 3 + usize::from(o.contains_key("config")))
        || !v["desired"].is_boolean()
        || v["uid"]
            .as_u64()
            .is_none_or(|u| !(61000..=61899).contains(&u))
    {
        return Err("invalid service definition".into());
    }
    let mut unique = BTreeSet::new();
    for d in v["requires"].as_array().ok_or("dependencies required")? {
        let d = d.as_str().ok_or("invalid dependency")?;
        service_key(d)?;
        if !unique.insert(d) {
            return Err("duplicate dependency".into());
        }
    }
    Ok(())
}
fn order(defs: &BTreeMap<String, (i64, Value)>) -> Result<Vec<String>> {
    // Bounded topological order, no missing dependencies or cycles.
    if defs.len() > 256 {
        return Err("service count limit".into());
    }
    let mut done = BTreeSet::new();
    let mut result = Vec::new();
    while done.len() < defs.len() {
        let before = done.len();
        for (id, (_, v)) in defs {
            if done.contains(id) {
                continue;
            }
            let deps = v["requires"].as_array().ok_or("invalid dependencies")?;
            for d in deps {
                let target = defs
                    .get(d.as_str().ok_or("invalid dependency")?)
                    .ok_or("missing dependency")?;
                if v["desired"] == true && target.1["desired"] != true {
                    return Err("desired dependency stopped".into());
                }
            }
            if deps
                .iter()
                .all(|d| d.as_str().is_some_and(|d| done.contains(d)))
            {
                done.insert(id.clone());
                result.push(id.clone());
            }
        }
        if done.len() == before {
            return Err("service dependency cycle".into());
        }
    }
    Ok(result)
}
impl Services {
    fn running(&mut self, id: &str) -> Result<bool> {
        if let Some(child) = self.children.get_mut(id) {
            if child.try_wait()?.is_none() && healthy(child) {
                return Ok(true);
            }
        }
        self.stop(id)?;
        Ok(false)
    }
    fn stop(&mut self, id: &str) -> Result<()> {
        self.config.remove(id);
        if let Some(mut child) = self.children.remove(id) {
            if child.try_wait()?.is_none() {
                child.kill()?;
            }
            child.wait()?;
        }
        Ok(())
    }
    fn start(&mut self, id: &str, uid: u32, limits: Option<&Value>) -> Result<()> {
        let parent = std::process::id() as i32;
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.arg("runtime-worker");
        let mem = limits.and_then(|v| v["memory_mib"].as_u64()).unwrap_or(64) * 1024 * 1024;
        let cpu = limits.and_then(|v| v["cpu_seconds"].as_u64()).unwrap_or(10);
        cmd.uid(uid)
            .gid(uid)
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // Linux parent-death signal set after UID/GID change in pre_exec. No new
        // privileges; check parent again to close race with broker termination.
        unsafe {
            cmd.pre_exec(move || {
                if !(limit(libc::RLIMIT_AS, mem)
                    && limit(libc::RLIMIT_CPU, cpu)
                    && limit(libc::RLIMIT_CORE, 0))
                {
                    return Err(std::io::Error::other("resource limit setup failed"));
                }
                if !isolate(parent) {
                    return Err(std::io::Error::other("worker isolation setup failed"));
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn()?;
        let ready = (|| -> Result<()> {
            let out = child
                .stdout
                .as_mut()
                .ok_or("missing worker readiness pipe")?;
            let mut fd = PollFd {
                fd: out.as_raw_fd(),
                events: POLLIN,
                revents: 0,
            };
            if unsafe { libc::poll(&mut fd, 1, 2000) } != 1 {
                return Err("worker readiness timeout".into());
            }
            let mut b = [0];
            out.read_exact(&mut b)?;
            if b != *b"R" {
                return Err("worker isolation not established".into());
            }
            Ok(())
        })();
        if let Err(e) = ready {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        self.children.insert(id.to_owned(), child);
        Ok(())
    }
    // Observed state is written to the journal (runtime-observed-<id>) only when it changes:
    // one source of truth for desired and observed. A failed start is not retried until the
    // definition or its config changes, or the administrator asks (service-reconcile).
    fn reconcile(&mut self, s: &mut Store, retry: bool) -> Result<Value> {
        let defs = definitions(s)?;
        let ordered = order(&defs)?;
        for id in ordered.iter().rev() {
            if defs[id].1["desired"] != true {
                self.stop(id)?;
            }
        }
        let mut observed = BTreeMap::new();
        for id in ordered {
            let (rev, v) = &defs[&id];
            let deps_ready = v["requires"]
                .as_array()
                .ok_or("invalid dependencies")?
                .iter()
                .all(|d| {
                    d.as_str()
                        .and_then(|d| observed.get(d))
                        .is_some_and(|x: &Value| x["observed"] == "running")
                });
            let app_allowed = match s.get(&format!("{APP_PREFIX}{id}"), None) {
                Ok((_, _, a)) => app_grants(s, &a)?,
                Err(_) => true,
            };
            let config = v["config"].as_str().map(|c| s.get(c, None));
            let config_rev = match &config {
                Some(Ok((r, _, _))) => json!(r),
                _ => Value::Null,
            };
            let key = format!("{OBSERVED_PREFIX}{id}");
            let last = s.get(&key, None).ok();
            let same =
                |x: &Value| x["revision"] == json!(rev) && x["config_revision"] == config_rev;
            // Start attempts for this definition and config revision: every attempt is journaled.
            let mut attempts = last
                .as_ref()
                .filter(|l| same(&l.2))
                .and_then(|l| l.2["attempts"].as_u64())
                .unwrap_or(0);
            if self.config.get(&id).is_some_and(|r| json!(r) != config_rev) {
                self.stop(&id)?;
            }
            let state = if v["desired"] != true {
                "stopped"
            } else if !app_allowed {
                self.stop(&id)?;
                "denied"
            } else if !deps_ready || matches!(config, Some(Err(_))) {
                self.stop(&id)?;
                "blocked"
            } else if self.running(&id)? {
                "running"
            } else if !retry
                && last
                    .as_ref()
                    .is_some_and(|l| l.2["observed"] == "failed" && same(&l.2))
            {
                "failed"
            } else {
                let limits = match &config {
                    Some(Ok((_, _, c))) => Some(c.clone()),
                    _ => s
                        .get(&format!("{APP_PREFIX}{id}"), None)
                        .ok()
                        .map(|x| x.2["manifest"]["limits"].clone()),
                };
                attempts += 1;
                match self.start(
                    &id,
                    v["uid"].as_u64().ok_or("invalid UID")? as u32,
                    limits.as_ref(),
                ) {
                    Ok(()) => {
                        if let Some(r) = config_rev.as_i64() {
                            self.config.insert(id.clone(), r);
                        }
                        "running"
                    }
                    Err(_) => "failed",
                }
            };
            let record = json!({"revision":rev,"config_revision":config_rev,"desired":v["desired"],"observed":state,"attempts":attempts});
            if last.as_ref().is_none_or(|l| l.2 != record) {
                s.put(&key, "data", last.map_or(0, |l| l.0), record.clone(), ADMIN)?;
            }
            observed.insert(id, record);
        }
        Ok(json!(observed))
    }
    fn dispatch(&mut self, s: &mut Store, op: &str, req: &Value) -> Result<Value> {
        match op {
            "service-reconcile" => self.reconcile(s, true),
            "service-observe" => {
                // Read from the journal: what was last observed, never the desired state.
                let mut out = BTreeMap::new();
                for id in definitions(s)?.into_keys() {
                    if let Ok((_, _, v)) = s.get(&format!("{OBSERVED_PREFIX}{id}"), None) {
                        out.insert(id, v);
                    }
                }
                Ok(json!(out))
            }
            "service-config-preview" | "service-config-put" => {
                // ASC-08: a configuration change is committed only through a reviewed impact
                // preview: services using it, services depending on those, documents citing it.
                let id = req["id"]
                    .as_str()
                    .filter(|x| resource_id(x))
                    .ok_or("invalid config id")?;
                let expected = req["expected"]
                    .as_i64()
                    .ok_or("expected revision required")?;
                let v = &req["payload"];
                if !v
                    .as_object()
                    .is_some_and(|o| o.values().all(|x| !x.is_array() && !x.is_object()))
                {
                    return Err("flat scalar payload required".into());
                }
                let defs = definitions(s)?;
                let mut affected: BTreeSet<String> = defs
                    .iter()
                    .filter(|(_, (_, d))| d["config"] == id)
                    .map(|(k, _)| k.clone())
                    .collect();
                for dep in order(&defs)? {
                    if defs[&dep].1["requires"]
                        .as_array()
                        .ok_or("invalid dependencies")?
                        .iter()
                        .any(|d| d.as_str().is_some_and(|d| affected.contains(d)))
                    {
                        affected.insert(dep);
                    }
                }
                let documents = s.impact(id)?;
                let head = s.head()?;
                let approval =
                    approval_of(&json!({"head":head,"config":id,"expected":expected,"payload":v}))?;
                if op == "service-config-preview" {
                    return Ok(
                        json!({"head":head,"approval":approval,"services":affected,"documents":documents}),
                    );
                }
                if req["head"] != head || req["approval"] != approval {
                    return Err("stale config preview".into());
                }
                let rev = s.put(id, "data", expected, v.clone(), ADMIN)?;
                Ok(
                    json!({"revision":rev,"services":affected,"documents":documents,"observed":self.reconcile(s,false)?}),
                )
            }
            "service-preview" | "service-put" => {
                let id = req["id"].as_str().ok_or("id required")?;
                let key = service_key(id)?;
                if s.authority(&format!("{APP_PREFIX}{id}"))?.is_some() {
                    return Err("application name conflict".into());
                }
                let expected = req["expected"]
                    .as_i64()
                    .ok_or("expected revision required")?;
                let v = &req["payload"];
                validate_service(v)?;
                let mut defs = definitions(s)?;
                let old = defs.get(id);
                if old.map_or(0, |x| x.0) != expected {
                    return Err("revision conflict".into());
                }
                // Service identity UID is immutable. No two services share a UID.
                if old.is_some_and(|x| x.1["uid"] != v["uid"])
                    || defs
                        .iter()
                        .any(|(i, (_, p))| i != id && p["uid"] == v["uid"])
                {
                    return Err("service UID conflict".into());
                }
                let next = expected.checked_add(1).ok_or("revision overflow")?;
                defs.insert(id.to_owned(), (next, v.clone()));
                let ordered = order(&defs)?;
                let mut affected = BTreeSet::from([id.to_owned()]);
                for dep in &ordered {
                    if defs[dep].1["requires"]
                        .as_array()
                        .ok_or("invalid dependencies")?
                        .iter()
                        .any(|d| d.as_str().is_some_and(|d| affected.contains(d)))
                    {
                        affected.insert(dep.clone());
                    }
                }
                let head = s.head()?;
                let approval =
                    approval_of(&json!({"head":head,"id":id,"expected":expected,"payload":v}))?;
                if op == "service-preview" {
                    return Ok(
                        json!({"head":head,"approval":approval,"affected":affected,"order":ordered}),
                    );
                }
                // Bind execution intent to reviewed head, no stale preview.
                if req["head"] != head || req["approval"] != approval {
                    return Err("stale service preview".into());
                }
                let rev = s.put(&key, "data", expected, v.clone(), ADMIN)?;
                // Durable desired state is committed before effects. Reconcile can
                // be retried if execution fails; no claim that intent equals observed.
                Ok(json!({"revision":rev,"affected":affected,"observed":self.reconcile(s,false)?}))
            }
            _ => Err("denied".into()),
        }
    }
}
/// Document parser sandbox (v0.4 criterion 2). One fresh process per document, UID 61950,
/// launched by the broker from a connection thread (never the journal thread).
const PARSER_UID: u32 = 61950;
const PARSER_SLOTS: usize = 2;
static PARSERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn base64(s: &str) -> Result<Vec<u8>> {
    let digit = |c: u8| -> Result<u32> {
        Ok(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("invalid base64".into()),
        } as u32)
    };
    let s = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for chunk in s.chunks(4) {
        if chunk.len() == 1 {
            return Err("invalid base64".into());
        }
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= digit(*c)? << (18 - 6 * i);
        }
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    Ok(out)
}
fn sandboxed_extract(req: &Value) -> Result<Value> {
    use mbos::extract::{media_type, MAX_INPUT};
    let name = req["name"]
        .as_str()
        .filter(|n| n.len() <= 255 && !n.contains(['/', '\0']))
        .ok_or("invalid file name")?;
    let media = media_type(name).ok_or("unsupported file type")?;
    let raw = base64(req["content"].as_str().ok_or("content required")?)?;
    if raw.len() > MAX_INPUT {
        return Err("original exceeds 1 MiB".into());
    }
    // ponytail: global cap of 2 concurrent parsers (256 MiB each); a queue if this rejects too often.
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            PARSERS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
    if PARSERS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= PARSER_SLOTS {
        PARSERS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        return Err("parser busy".into());
    }
    let _slot = Slot;
    let parent = std::process::id() as i32;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("runtime-parse")
        .uid(PARSER_UID)
        .gid(PARSER_UID)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(move || {
            let mem = 256 * 1024 * 1024;
            if !(limit(libc::RLIMIT_AS, mem)
                && limit(libc::RLIMIT_CPU, 5)
                && limit(libc::RLIMIT_CORE, 0))
            {
                return Err(std::io::Error::other("resource limit setup failed"));
            }
            if !isolate(parent) {
                return Err(std::io::Error::other("parser isolation setup failed"));
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    let mut input = child.stdin.take().ok_or("parser input unavailable")?;
    let frame = [
        &(name.len() as u32).to_le_bytes()[..],
        name.as_bytes(),
        &raw[..],
    ]
    .concat();
    let writer = std::thread::spawn(move || input.write_all(&frame));
    // Bounded: the filter allows no blocking call besides reading its input, and RLIMIT_CPU ends loops.
    let out = child.wait_with_output()?;
    let _ = writer.join();
    if !out.status.success() {
        return Err(format!("parser terminated: {}", out.status).into());
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    if v["uid"] != PARSER_UID {
        return Err("parser did not run as its sandbox UID".into());
    }
    let text = v["text"]
        .as_str()
        .filter(|t| t.len() <= 1024 * 1024)
        .ok_or_else(|| {
            v["error"]
                .as_str()
                .unwrap_or("parser rejected the document")
                .to_owned()
        })?;
    use sha2::{Digest, Sha256};
    Ok(
        json!({"text":text,"filename":name,"media_type":media,"bytes":raw.len(),"sha256":Sha256::digest(&raw).iter().map(|b|format!("{b:02x}")).collect::<String>(),"extractor":"mbos-sandbox-v1","sandbox_uid":PARSER_UID}),
    )
}
/// Syscall number, optionally with one argument check (byte offset in seccomp_data, mask, value).
#[cfg(target_arch = "x86_64")]
type Rule = (u32, Option<(u32, u32, u32)>);
/// Builds and installs a default-kill seccomp filter. Each rule is a syscall number, optionally
/// with one argument check: (byte offset in seccomp_data, mask, required value); mask 0 = no mask.
#[cfg(target_arch = "x86_64")]
fn install_filter(rules: &[Rule]) -> Result<()> {
    const KILL: u32 = 0x8000_0000;
    const ALLOW: u32 = 0x7fff_0000;
    let f = |code, jt, jf, k| libc::sock_filter { code, jt, jf, k };
    let mut p = vec![
        f(0x20, 0, 0, 4),
        f(0x15, 1, 0, 0xc000_003e),
        f(0x06, 0, 0, KILL),
        f(0x20, 0, 0, 0),
        f(0x35, 0, 1, 0x4000_0000),
        f(0x06, 0, 0, KILL),
    ];
    for &(nr, arg) in rules {
        p.push(f(0x20, 0, 0, 0));
        match arg {
            None => {
                p.push(f(0x15, 0, 1, nr));
            }
            Some((offset, mask, value)) => {
                p.push(f(0x15, 0, if mask == 0 { 3 } else { 4 }, nr));
                p.push(f(0x20, 0, 0, offset));
                if mask != 0 {
                    p.push(f(0x54, 0, 0, mask));
                }
                p.push(f(0x15, 0, 1, value));
            }
        }
        p.push(f(0x06, 0, 0, ALLOW));
    }
    p.push(f(0x06, 0, 0, KILL));
    seccomp(&mut p)
}
#[cfg(target_arch = "x86_64")]
fn seccomp(p: &mut [libc::sock_filter]) -> Result<()> {
    let program = libc::sock_fprog {
        len: p.len() as u16,
        filter: p.as_mut_ptr(),
    };
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1 as libc::c_ulong, 0, 0, 0) } != 0
        || unsafe {
            libc::prctl(
                libc::PR_SET_SECCOMP,
                libc::SECCOMP_MODE_FILTER as libc::c_ulong,
                &program as *const libc::sock_fprog,
            )
        } != 0
    {
        return Err("seccomp setup failed".into());
    }
    Ok(())
}
/// read(fd 0), write(fd 1), memory without PROT_EXEC, exit. Nothing else: no files, sockets,
/// processes, clocks or signals. args[0] is at offset 16, args[2] (prot) at 32.
#[cfg(target_arch = "x86_64")]
const PARSER_RULES: [Rule; 12] = [
    (0, Some((16, 0, 0))),
    (1, Some((16, 0, 1))),
    (9, Some((32, 4, 0))),
    (10, Some((32, 4, 0))),
    (11, None),
    (12, None),
    (15, None),
    (25, None),
    (28, None),
    (60, None),
    (231, None),
    (318, None),
];
#[cfg(target_arch = "x86_64")]
use libc::{_exit as sys_exit, read as sys_read, write as sys_write};
/// Child side: the filter is installed before any untrusted byte is read.
#[cfg(target_arch = "x86_64")]
pub fn parser(probe: Option<&str>) -> Result<()> {
    let uid = effective_uid();
    if uid == 0 {
        return Err("parser must be unprivileged".into());
    }
    install_filter(&PARSER_RULES)?;
    // Self-test for the acceptance suite: each forbidden call must kill the process (SIGSYS).
    match probe {
        Some("open") => {
            unsafe { libc::open(c"/etc/passwd".as_ptr(), libc::O_RDONLY) };
        }
        Some("exec-memory") => {
            unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    4096,
                    libc::PROT_EXEC,
                    libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };
        }
        Some("socket") => {
            unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
        }
        Some(_) => return Err("unknown probe".into()),
        None => {}
    }
    if probe.is_some() {
        unsafe { sys_exit(3) }
    } // survived a forbidden call: sandbox broken
    let mut input = Vec::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = unsafe { sys_read(0, buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            unsafe { sys_exit(2) }
        }
        if n == 0 {
            break;
        }
        input.extend_from_slice(&buf[..n as usize]);
        if input.len() > mbos::extract::MAX_INPUT + 4 + 255 {
            unsafe { sys_exit(2) }
        }
    }
    let result = (|| -> Result<String> {
        let len = u32::from_le_bytes(input.get(..4).ok_or("short input")?.try_into()?) as usize;
        let name = std::str::from_utf8(input.get(4..4 + len).ok_or("short input")?)?;
        mbos::extract::extract(name, &input[4 + len..])
    })();
    let out = match result {
        Ok(t) => json!({"text":t,"uid":uid}),
        Err(e) => json!({"error":e.to_string(),"uid":uid}),
    }
    .to_string();
    let mut rest = out.as_bytes();
    while !rest.is_empty() {
        let n = unsafe { sys_write(1, rest.as_ptr().cast(), rest.len()) };
        if n <= 0 {
            unsafe { sys_exit(4) }
        }
        rest = &rest[n as usize..];
    }
    unsafe { sys_exit(0) }
}
#[cfg(not(target_arch = "x86_64"))]
pub fn parser(_: Option<&str>) -> Result<()> {
    Err("parser sandbox requires x86-64 Linux".into())
}
#[cfg(target_arch = "x86_64")]
pub fn worker() -> Result<()> {
    if effective_uid() == 0 {
        return Err("worker must be unprivileged".into());
    }
    // Classic BPF seccomp: architecture checked, default KILL_PROCESS.
    // Permit read(0), write(1), exit, exit_group, rt_sigreturn only.
    // The filter is installed before readiness; no filesystem/network/device/syscall
    // access after readiness. This is a fixed worker, not a general app sandbox.
    let ins = |code, jt, jf, k| libc::sock_filter { code, jt, jf, k };
    let mut filter = [
        ins(0x20, 0, 0, 4),
        ins(0x15, 1, 0, 0xc000003e),
        ins(0x06, 0, 0, 0x80000000),
        ins(0x20, 0, 0, 0),
        ins(0x15, 0, 3, 0),
        ins(0x20, 0, 0, 16),
        ins(0x15, 8, 0, 0),
        ins(0x06, 0, 0, 0x80000000),
        ins(0x15, 0, 3, 1),
        ins(0x20, 0, 0, 16),
        ins(0x15, 4, 0, 1),
        ins(0x06, 0, 0, 0x80000000),
        ins(0x15, 2, 0, 60),
        ins(0x15, 1, 0, 231),
        ins(0x15, 0, 1, 15),
        ins(0x06, 0, 0, 0x7fff0000),
        ins(0x06, 0, 0, 0x80000000),
    ];
    seccomp(&mut filter)?;
    use libc::{_exit, read, write};
    fn raw_read(mut b: &mut [u8]) -> bool {
        while !b.is_empty() {
            let n = unsafe { read(0, b.as_mut_ptr().cast(), b.len()) };
            if n <= 0 {
                return false;
            }
            b = &mut b[n as usize..];
        }
        true
    }
    // Avoid Rust runtime calls after installing the filter.
    unsafe {
        if write(1, b"R".as_ptr().cast(), 1) != 1 {
            _exit(1);
        }
        let mut header = [0u8; 4];
        let mut buf = [0u8; 32768];
        loop {
            if !raw_read(&mut header) {
                _exit(0);
            }
            let len = u32::from_le_bytes(header) as usize;
            if len > buf.len() {
                _exit(2);
            }
            let data = &mut buf[..len];
            if !raw_read(data) {
                _exit(3);
            }
            let mut checksum = 2166136261u32;
            let mut lines = 0u32;
            for byte in data.iter() {
                checksum = (checksum ^ u32::from(*byte)).wrapping_mul(16777619);
                if *byte == b'\n' {
                    lines += 1;
                }
            }
            let mut out = [0u8; 12];
            out[..4].copy_from_slice(&(len as u32).to_le_bytes());
            out[4..8].copy_from_slice(&checksum.to_le_bytes());
            out[8..].copy_from_slice(&lines.to_le_bytes());
            if write(1, out.as_ptr().cast(), out.len()) != out.len() as isize {
                _exit(4);
            }
        }
    }
}
#[cfg(not(target_arch = "x86_64"))]
pub fn worker() -> Result<()> {
    Err("worker sandbox requires x86-64 Linux".into())
}

fn proposal(
    s: &mut Store,
    policy: &Value,
    generation: i64,
    peer: u32,
    op: &str,
    req: &Value,
) -> Result<Value> {
    use sha2::{Digest, Sha256};
    if op == "proposal-submit" {
        let id = req["id"]
            .as_str()
            .filter(|x| resource_id(x))
            .ok_or("denied")?;
        if peer == 0
            || !allowed(policy, peer, id, "read", generation)
            || !allowed(policy, peer, id, "propose", generation)
        {
            return Err("denied".into());
        }
        let (rev, kind, _) = s.get(id, None)?;
        if req["expected"].as_i64() != Some(rev) {
            return Err("denied".into());
        }
        let payload = match kind.as_str() {
            "data" => {
                let v = req["payload"].as_object().ok_or("denied")?;
                if v.keys().any(|k| k.starts_with("_runtime_"))
                    || v.values().any(|v| v.is_array() || v.is_object())
                {
                    return Err("denied".into());
                }
                req["payload"].clone()
            }
            "document" => {
                let text = req["text"].as_str().ok_or("denied")?;
                let mut next = mbos::template_payload(text)?;
                let (_, _, old) = s.get(id, None)?;
                // Author must be authorized for both old and proposed dependencies,
                // to avoid using editing as an oracle for inaccessible resources.
                for doc in [&old, &next] {
                    for r in doc["refs"].as_array().ok_or("denied")? {
                        let dst = r["id"]
                            .as_str()
                            .filter(|x| resource_id(x))
                            .ok_or("denied")?;
                        if !r["rev"].is_null() || !allowed(policy, peer, dst, "read", generation) {
                            return Err("denied".into());
                        }
                        let (_, k, v) = s.get(dst, None)?;
                        let field = r["field"].as_str().ok_or("denied")?;
                        let value = if k == "instance" {
                            v["properties"].get(field.strip_prefix("properties.").ok_or("denied")?)
                        } else if k == "data" {
                            v.get(field)
                        } else {
                            None
                        }
                        .ok_or("denied")?;
                        if value.is_array() || value.is_object() {
                            return Err("denied".into());
                        }
                    }
                }
                for k in ["source_artifact", "source_sha256", "import_plan"] {
                    if let Some(v) = old.get(k) {
                        next[k] = v.clone();
                    }
                }
                next
            }
            _ => return Err("denied".into()),
        };
        let (generation, _, _) = s.get(POLICY, None)?;
        let record = json!({"uid":peer,"target":id,"kind":kind,"expected":rev,"policy_generation":generation,"payload":payload});
        let hash = Sha256::digest(serde_json::to_vec(&record)?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let key = format!("runtime-proposal-{hash}");
        if s.authority(&key)?.is_none() {
            s.put(&key, "data", 0, record, ADMIN)?;
        }
        return Ok(json!({"proposal":hash,"status":"pending"}));
    }
    let hash = req["proposal"]
        .as_str()
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("denied")?;
    let (_, _, record) = s.get(&format!("runtime-proposal-{hash}"), None)?;
    let id = record["target"].as_str().ok_or("denied")?;
    // Without a rule only root approves; with one, only listed approvers who can read the object.
    let rule = policy["approvals"].get(id);
    let listed = |r: &Value| {
        r["approvers"]
            .as_array()
            .is_some_and(|l| l.contains(&json!(peer)))
    };
    if !rule.map_or(peer == 0, listed)
        || peer != 0 && !allowed(policy, peer, id, "read", generation)
    {
        return Err("denied".into());
    }
    let expected = record["expected"].as_i64().ok_or("denied")?;
    let (rev, kind, current) = s.get(id, None)?;
    let proposer = record["uid"].as_u64().ok_or("denied")? as u32;
    let committed = s
        .history(id)?
        .iter()
        .any(|r| r["payload"]["_runtime_proposal"] == hash);
    if committed {
        return Ok(json!({"status":"committed","proposal":hash}));
    }
    let (generation, _, _) = s.get(POLICY, None)?;
    let effective = restrict_app_policy(s, proposer, policy.clone())?;
    let target_kind = record["kind"].as_str().unwrap_or("data");
    let deps_allowed = if target_kind == "document" {
        [&current, &record["payload"]].iter().all(|doc| {
            doc["refs"].as_array().is_some_and(|refs| {
                refs.iter().all(|r| {
                    r["rev"].is_null()
                        && r["id"].as_str().is_some_and(|dst| {
                            allowed(&effective, proposer, dst, "read", generation)
                        })
                })
            })
        })
    } else {
        true
    };
    let valid = matches!(target_kind, "data" | "document")
        && kind == target_kind
        && rev == expected
        && record["policy_generation"] == generation
        && deps_allowed
        && allowed(&effective, proposer, id, "read", generation)
        && allowed(&effective, proposer, id, "propose", generation);
    let approvals_key = format!("runtime-approval-{hash}");
    let (approvals_rev, mut approvers) = match s.get(&approvals_key, None) {
        Ok((r, _, v)) => (r, v["approvers"].as_array().cloned().unwrap_or_default()),
        Err(_) => (0, Vec::new()),
    };
    if op == "proposal-review" {
        return Ok(
            json!({"status":if valid{"pending"}else{"stale"},"proposal":hash,"plan":record,"current":current,"head":s.head()?,"approvals":approvers,"required":rule.map(|r|r["required"].clone())}),
        );
    }
    let mut next = record["payload"].clone();
    next["_runtime_proposal"] = json!(hash);
    let Some(rule) = rule else {
        if !valid || req["head"] != s.head()? {
            return Err("stale proposal".into());
        }
        // The approver (root) is the journal actor; the proposer is in the linked proposal record.
        let next_rev = s.put(id, target_kind, expected, next, &principal(peer))?;
        return Ok(json!({"status":"committed","proposal":hash,"rev":next_rev}));
    };
    // The proposal binds the object revision and the policy generation: any change makes it stale.
    if !valid {
        return Err("stale proposal".into());
    }
    if peer == proposer {
        return Err("denied".into());
    }
    if !approvers.contains(&json!(peer)) {
        approvers.push(json!(peer));
        s.put(
            &approvals_key,
            "data",
            approvals_rev,
            json!({"proposal":hash,"approvers":approvers}),
            ADMIN,
        )?;
    }
    let required = rule["required"].as_u64().ok_or("invalid rule")? as usize;
    if approvers.len() < required {
        return Ok(
            json!({"status":"pending","proposal":hash,"approvals":approvers.len(),"required":required}),
        );
    }
    // Committed by the broker under the policy's rule; who approved is in runtime-approval-HASH.
    let next_rev = s.put(id, target_kind, expected, next, ADMIN)?;
    Ok(json!({"status":"committed","proposal":hash,"rev":next_rev,"approvals":approvers.len()}))
}

pub fn client(socket: &Path, request: &str) -> Result<()> {
    let parsed: Value = serde_json::from_str(request)?;
    let bytes = serde_json::to_vec(&parsed)?;
    if bytes.len() >= MAX {
        return Err("request too large".into());
    }
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(&bytes)?;
    stream.write_all(b"\n")?;
    let mut response = Vec::new();
    stream
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut response)?;
    if response.len() > 2 * 1024 * 1024 {
        return Err("response too large".into());
    }
    let v: Value = serde_json::from_slice(&response)?;
    println!("{}", serde_json::to_string_pretty(&v)?);
    if v["ok"] != true {
        return Err("broker denied request".into());
    }
    Ok(())
}

fn restrict_app_policy(s: &Store, uid: u32, mut p: Value) -> Result<Value> {
    for id in s.ids(APP_PREFIX)? {
        let (_, _, v) = s.get(&id, None)?;
        if v["manifest"]["uid"].as_u64() != Some(uid as u64) {
            continue;
        }
        let caps = v["manifest"]["capabilities"]
            .as_array()
            .ok_or("invalid app manifest")?;
        let grants = p["grants"].as_array_mut().ok_or("invalid policy")?;
        grants.retain(|g| {
            v["desired"] == true
                && caps
                    .iter()
                    .any(|c| c["resource"] == g["id"] && c["operation"] == g["op"])
        });
        break;
    }
    Ok(p)
}
fn app_grants(s: &Store, v: &Value) -> Result<bool> {
    let (generation, p) = policy(s)?;
    let uid = v["manifest"]["uid"].as_u64().ok_or("invalid app UID")? as u32;
    Ok(v["manifest"]["capabilities"]
        .as_array()
        .ok_or("invalid app caps")?
        .iter()
        .all(
            |c| match (c["resource"].as_str(), c["operation"].as_str()) {
                (Some(id), Some(op)) => allowed(&p, uid, id, op, generation),
                _ => false,
            },
        ))
}
impl Services {
    fn app(&mut self, s: &mut Store, op: &str, req: &Value) -> Result<Value> {
        if op == "app-list" {
            let mut out = Vec::new();
            for full in s.ids(APP_PREFIX)? {
                if let Some(id) = full.strip_prefix(APP_PREFIX) {
                    let (rev, _, v) = s.get(&format!("{APP_PREFIX}{id}"), None)?;
                    out.push(json!({"id":id,"rev":rev,"definition":v,"observed":if self.running(id)?{"running"}else{"stopped"}}));
                }
            }
            return Ok(json!(out));
        }
        if !matches!(op, "app-preview" | "app-put") {
            return Err("denied".into());
        }
        let id = req["id"].as_str().ok_or("id required")?;
        service_key(id)?;
        let key = format!("{APP_PREFIX}{id}");
        let v = &req["payload"];
        if v.as_object().is_none_or(|o| o.len() != 2) || !v["desired"].is_boolean() {
            return Err("invalid application definition".into());
        }
        mbos::native_app::validate(&v["manifest"])?;
        if v["desired"] == true && !app_grants(s, v)? {
            return Err("application capabilities not granted".into());
        }
        let expected = req["expected"]
            .as_i64()
            .ok_or("expected revision required")?;
        let mut defs = definitions(s)?;
        if s.authority(&service_key(id)?)?.is_some() {
            return Err("service name conflict".into());
        }
        if defs.get(id).map_or(0, |x| x.0) != expected {
            return Err("revision conflict".into());
        }
        if let Ok((_, _, old)) = s.get(&key, None) {
            if old["manifest"] != v["manifest"] {
                return Err("manifest immutable; install new application identity".into());
            }
        }
        let uid = &v["manifest"]["uid"];
        if defs.iter().any(|(i, (_, p))| i != id && p["uid"] == *uid) {
            return Err("application UID conflict".into());
        }
        let next = expected.checked_add(1).ok_or("revision overflow")?;
        defs.insert(
            id.to_owned(),
            (
                next,
                json!({"uid":uid,"desired":v["desired"],"requires":v["manifest"]["requires"]}),
            ),
        );
        order(&defs)?;
        let head = s.head()?;
        use sha2::{Digest, Sha256};
        let approval = Sha256::digest(serde_json::to_vec(
            &json!({"head":head,"id":id,"expected":expected,"payload":v}),
        )?)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
        if op == "app-preview" {
            return Ok(json!({"head":head,"approval":approval}));
        }
        if req["head"] != head || req["approval"] != approval {
            return Err("stale application preview".into());
        }
        let rev = s.put(&key, "data", expected, v.clone(), ADMIN)?;
        Ok(json!({"revision":rev,"observed":self.reconcile(s,false)?}))
    }
}

impl Services {
    fn compute(&mut self, id: &str, bytes: &[u8]) -> Result<Value> {
        if bytes.len() > 32768 {
            return Err("isolated computation input too large".into());
        }
        let result = (|| -> Result<Value> {
            let c = self.children.get_mut(id).ok_or("worker unavailable")?;
            let input = c.stdin.as_mut().ok_or("worker input unavailable")?;
            let output = c.stdout.as_mut().ok_or("worker output unavailable")?;
            let mut frame = Vec::with_capacity(bytes.len() + 4);
            frame.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            frame.extend_from_slice(bytes);
            // Single outstanding request, poll before each small pipe write.
            let deadline = Instant::now() + Duration::from_secs(2);
            for chunk in frame.chunks(1024) {
                let ms = deadline
                    .checked_duration_since(Instant::now())
                    .ok_or("worker deadline")?
                    .as_millis()
                    .min(2000) as i32;
                let mut fd = PollFd {
                    fd: input.as_raw_fd(),
                    events: POLLOUT,
                    revents: 0,
                };
                if unsafe { libc::poll(&mut fd, 1, ms) } != 1 || fd.revents & POLLOUT == 0 {
                    return Err("worker input timeout".into());
                }
                input.write_all(chunk)?;
            }
            let mut fd = PollFd {
                fd: output.as_raw_fd(),
                events: POLLIN,
                revents: 0,
            };
            let ms = deadline
                .checked_duration_since(Instant::now())
                .ok_or("worker deadline")?
                .as_millis()
                .min(2000) as i32;
            if unsafe { libc::poll(&mut fd, 1, ms) } != 1 || fd.revents & POLLIN == 0 {
                return Err("worker output timeout".into());
            }
            let mut out = [0u8; 12];
            output.read_exact(&mut out)?;
            let n = u32::from_le_bytes(out[..4].try_into()?);
            if n as usize != bytes.len() {
                return Err("worker framing mismatch".into());
            }
            Ok(
                json!({"bytes":n,"checksum":u32::from_le_bytes(out[4..8].try_into()?),"newlines":u32::from_le_bytes(out[8..].try_into()?)}),
            )
        })();
        if result.is_err() {
            self.stop(id)?;
        }
        result
    }
}

// ---- Web users and sessions (ADR-0019) ----
// The gateway (UID 61900) forwards; the broker authenticates. Password hashing runs in the
// connection thread (bounded), the journal thread only compares stored values.
const GATEWAY_UID: u32 = 61900;
const USER_PREFIX: &str = "runtime-user-";
const SESSION_LOG: &str = "runtime-session-log";
const USER_UIDS: std::ops::RangeInclusive<u64> = 62000..=62999;
const IDLE: Duration = Duration::from_secs(30 * 60);
/// MBOS_SESSION_IDLE (seconds) can only shorten the idle timeout; tests use it to observe expiry.
fn idle() -> Duration {
    static I: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *I.get_or_init(|| {
        std::env::var("MBOS_SESSION_IDLE")
            .ok()
            .and_then(|v| v.parse().ok())
            .map_or(IDLE, |x| Duration::from_secs(x).min(IDLE))
    })
}
const ABSOLUTE: Duration = Duration::from_secs(8 * 3600);
const HASH_SLOTS: usize = 2;
static HASHING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct Session {
    uid: u32,
    user: String,
    idle: Instant,
    end: Instant,
}
// Failed logins/enrollments per account and per client address within WINDOW; at the limit the
// key is locked until WINDOW has passed since its first failure. Keyed by name, so unknown
// accounts behave like real ones (no enumeration).
const WINDOW: Duration = Duration::from_secs(15 * 60);
const ACCOUNT_FAILURES: u32 = 10;
const CLIENT_FAILURES: u32 = 20;
const FAILURE_KEYS: usize = 10000;
thread_local! {static FAILURES:std::cell::RefCell<BTreeMap<String,(u32,Instant)>>=const{std::cell::RefCell::new(BTreeMap::new())};}
fn limit_of(key: &str) -> u32 {
    if key.starts_with("user:") {
        ACCOUNT_FAILURES
    } else {
        CLIENT_FAILURES
    }
}
fn is_locked(key: &str) -> bool {
    FAILURES.with(|f| {
        let f = f.borrow();
        // ponytail: fail closed when the table is full of live keys; an LRU if that ever bites.
        f.get(key)
            .is_some_and(|(n, t)| *n >= limit_of(key) && t.elapsed() < WINDOW)
            || f.len() >= FAILURE_KEYS && !f.contains_key(key)
    })
}
fn record_failure(s: &mut Store, user: &str, client: &str) -> Result<()> {
    let known = s
        .get(&format!("{USER_PREFIX}{user}"), None)
        .ok()
        .and_then(|x| x.2["uid"].as_u64());
    if let Some(uid) = known {
        let rev = s.get(SESSION_LOG, None).map_or(0, |x| x.0);
        s.put(
            SESSION_LOG,
            "data",
            rev,
            json!({"event":"failed","user":user,"uid":uid,"client":client}),
            ADMIN,
        )?;
    }
    for key in [format!("user:{user}"), format!("ip:{client}")] {
        let now_locked = FAILURES.with(|f| {
            let mut f = f.borrow_mut();
            f.retain(|_, (_, t)| t.elapsed() < WINDOW);
            if f.len() >= FAILURE_KEYS && !f.contains_key(&key) {
                return false;
            }
            let e = f.entry(key.clone()).or_insert((0, Instant::now()));
            e.0 += 1;
            e.0 == limit_of(&key)
        });
        if now_locked {
            let rev = s.get(SESSION_LOG, None).map_or(0, |x| x.0);
            s.put(
                SESSION_LOG,
                "data",
                rev,
                json!({"event":"locked","key":key}),
                ADMIN,
            )?;
        }
    }
    Ok(())
}
// ponytail: sessions in broker memory (a restart logs everyone out); persist if that hurts.
thread_local! {static SESSIONS:std::cell::RefCell<BTreeMap<String,Session>>=const{std::cell::RefCell::new(BTreeMap::new())};}
fn random_hex(bytes: usize) -> Result<String> {
    let mut b = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}
fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}
fn user_arg(req: &Value) -> Result<&str> {
    req["user"]
        .as_str()
        .filter(|u| u.len() <= 32 && valid_id(u))
        .ok_or_else(|| "invalid user".into())
}
fn log_session(s: &mut Store, event: &str, user: &str, uid: u32) -> Result<()> {
    let rev = s.get(SESSION_LOG, None).map_or(0, |x| x.0);
    s.put(
        SESSION_LOG,
        "data",
        rev,
        json!({"event":event,"user":user,"uid":uid}),
        ADMIN,
    )?;
    Ok(())
}
fn revoke(s: &mut Store, user: &str, uid: u32) -> Result<()> {
    let n = SESSIONS.with(|m| {
        let mut m = m.borrow_mut();
        let before = m.len();
        m.retain(|_, x| x.user != user);
        before - m.len()
    });
    if n > 0 {
        log_session(s, "revoked", user, uid)?;
    }
    Ok(())
}
fn new_session(s: &mut Store, event: &str, user: &str, uid: u32) -> Result<Value> {
    let token = random_hex(32)?;
    let now = Instant::now();
    SESSIONS.with(|m| {
        m.borrow_mut().insert(
            sha256_hex(token.as_bytes()),
            Session {
                uid,
                user: user.to_owned(),
                idle: now + idle(),
                end: now + ABSOLUTE,
            },
        )
    });
    log_session(s, event, user, uid)?;
    Ok(json!({"session":token,"user":user,"uid":uid,"idle_seconds":idle().as_secs()}))
}
/// Administrator console: create, reset (new invite), disable and list web users.
fn users(s: &mut Store, op: &str, req: &Value) -> Result<Value> {
    if op == "user-list" {
        let mut out = Vec::new();
        for id in s.ids(USER_PREFIX)? {
            let (_, _, v) = s.get(&id, None)?;
            let user = id.trim_start_matches(USER_PREFIX);
            let sessions =
                SESSIONS.with(|m| m.borrow().values().filter(|x| x.user == user).count());
            out.push(json!({"user":user,"uid":v["uid"],"enrolled":v["password"].is_string(),"disabled":v["disabled"],"sessions":sessions}));
        }
        return Ok(json!(out));
    }
    let user = user_arg(req)?;
    let id = format!("{USER_PREFIX}{user}");
    let existing = s.get(&id, None).ok();
    if op == "user-create" {
        let uid = req["uid"]
            .as_u64()
            .filter(|u| USER_UIDS.contains(u))
            .ok_or("uid must be in 62000-62999")?;
        if existing.is_some() {
            return Err("user exists".into());
        }
        for other in s.ids(USER_PREFIX)? {
            if s.get(&other, None)?.2["uid"] == json!(uid) {
                return Err("uid in use".into());
            }
        }
        let invite = random_hex(16)?;
        s.put(&id,"data",0,json!({"uid":uid,"invite_sha256":sha256_hex(invite.as_bytes()),"password":null,"disabled":false}),ADMIN)?;
        return Ok(json!({"user":user,"uid":uid,"invite":invite}));
    }
    let (rev, _, mut v) = existing.ok_or("unknown user")?;
    let uid = v["uid"].as_u64().ok_or("invalid user")? as u32;
    let invite = match op {
        "user-reset" => {
            let i = random_hex(16)?;
            v["invite_sha256"] = json!(sha256_hex(i.as_bytes()));
            v["password"] = Value::Null;
            v["disabled"] = json!(false);
            Some(i)
        }
        "user-disable" => {
            v["disabled"] = json!(true);
            v["invite_sha256"] = Value::Null;
            None
        }
        _ => return Err("denied".into()),
    };
    s.put(&id, "data", rev, v, ADMIN)?;
    revoke(s, user, uid)?;
    Ok(json!({"user":user,"uid":uid,"invite":invite}))
}
/// Routes session traffic, then runs the request as the authenticated principal.
/// `_internal` requests come only from `serve_connection` (client requests carrying it are refused).
fn route(s: &mut Store, services: &mut Services, peer: u32, req: &Value) -> Result<Value> {
    let op = req["op"].as_str().ok_or("denied")?;
    if op.starts_with("user-") || op == "login-unblock" {
        if peer != 0 {
            return Err("denied".into());
        }
        if op == "login-unblock" {
            let n = FAILURES.with(|f| std::mem::take(&mut *f.borrow_mut()).len());
            let rev = s.get(SESSION_LOG, None).map_or(0, |x| x.0);
            s.put(
                SESSION_LOG,
                "data",
                rev,
                json!({"event":"unblocked","keys":n}),
                ADMIN,
            )?;
            return Ok(json!({"cleared":n}));
        }
        return users(s, op, req);
    }
    let internal = req.get("_internal").is_some();
    if !op.starts_with("session-") && req.get("session").is_none() {
        return dispatch(s, services, peer, req);
    }
    if peer != GATEWAY_UID {
        return Err("denied".into());
    }
    let user_record = |s: &Store| -> Result<(String, i64, Value)> {
        let u = user_arg(req)?;
        let (r, _, v) = s.get(&format!("{USER_PREFIX}{u}"), None)?;
        Ok((u.to_owned(), r, v))
    };
    match op {
        "session-credential" if internal => {
            let client = req["client"]
                .as_str()
                .filter(|c| c.len() <= 64)
                .ok_or("denied")?;
            if is_locked(&format!("user:{}", user_arg(req)?)) || is_locked(&format!("ip:{client}"))
            {
                return Err("locked".into());
            }
            // An unknown, disabled or unenrolled user gets the dummy hash: same work, same answer.
            let phc = user_record(s)
                .ok()
                .filter(|(_, _, v)| v["disabled"] == false)
                .and_then(|(_, _, v)| v["password"].as_str().map(str::to_owned));
            Ok(json!({"phc":phc.unwrap_or_else(||dummy_phc().to_owned())}))
        }
        "session-failed" if internal => {
            record_failure(
                s,
                user_arg(req)?,
                req["client"]
                    .as_str()
                    .filter(|c| c.len() <= 64)
                    .ok_or("denied")?,
            )?;
            Ok(json!({}))
        }
        "session-open" if internal => {
            let (user, _, v) = user_record(s)?;
            if v["disabled"] != false || v["password"] != req["phc"] {
                return Err("denied".into());
            }
            FAILURES.with(|f| f.borrow_mut().remove(&format!("user:{user}")));
            new_session(
                s,
                "login",
                &user,
                v["uid"].as_u64().ok_or("invalid user")? as u32,
            )
        }
        "session-enroll" if internal => {
            let (user, rev, mut v) = user_record(s)?;
            let invite = req["invite"].as_str().ok_or("denied")?;
            if v["disabled"] != false || v["invite_sha256"] != json!(sha256_hex(invite.as_bytes()))
            {
                return Err("denied".into());
            }
            let uid = v["uid"].as_u64().ok_or("invalid user")? as u32;
            v["password"] = req["phc"].clone();
            v["invite_sha256"] = Value::Null;
            s.put(&format!("{USER_PREFIX}{user}"), "data", rev, v, ADMIN)?;
            revoke(s, &user, uid)?;
            new_session(s, "enrolled", &user, uid)
        }
        "session-logout" => {
            let key = sha256_hex(req["session"].as_str().ok_or("denied")?.as_bytes());
            let gone = SESSIONS
                .with(|m| m.borrow_mut().remove(&key))
                .ok_or("denied")?;
            log_session(s, "logout", &gone.user, gone.uid)?;
            Ok(json!({"status":"logged out"}))
        }
        _ if op.starts_with("session-") || op == "resource-open" => Err("denied".into()),
        _ => {
            let key = sha256_hex(req["session"].as_str().ok_or("denied")?.as_bytes());
            let now = Instant::now();
            let found = SESSIONS.with(|m| {
                let mut m = m.borrow_mut();
                let live = m.get(&key).map(|x| now < x.idle && now < x.end);
                match live {
                    Some(true) => {
                        let x = m.get_mut(&key)?;
                        x.idle = now + idle();
                        Some(Ok((x.uid, x.user.clone())))
                    }
                    Some(false) => m.remove(&key).map(|x| Err((x.uid, x.user))),
                    None => None,
                }
            });
            let (uid, user) = match found {
                Some(Ok(x)) => x,
                Some(Err((uid, user))) => {
                    log_session(s, "expired", &user, uid)?;
                    return Err("denied".into());
                }
                None => return Err("denied".into()),
            };
            let mut inner = req.clone();
            if let Some(o) = inner.as_object_mut() {
                o.remove("session");
            }
            let mut result = dispatch(s, services, uid, &inner)?;
            if op == "identity" {
                result["user"] = json!(user);
            }
            Ok(result)
        }
    }
}
fn dummy_phc() -> &'static str {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DUMMY.get_or_init(|| hash_password(&random_hex(16).unwrap_or_default()).unwrap_or_default())
}
fn hash_password(password: &str) -> Result<String> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    let mut salt = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut salt)?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| e.to_string())?;
    Ok(argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string())
}
fn verify_password(password: &str, phc: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    PasswordHash::new(phc).is_ok_and(|h| {
        argon2::Argon2::default()
            .verify_password(password.as_bytes(), &h)
            .is_ok()
    })
}
/// At most HASH_SLOTS argon2 computations at once (19 MiB each); otherwise refuse.
fn with_hash_slot<T>(f: impl FnOnce() -> T) -> Result<T> {
    use std::sync::atomic::Ordering::SeqCst;
    if HASHING.fetch_add(1, SeqCst) >= HASH_SLOTS {
        HASHING.fetch_sub(1, SeqCst);
        return Err("busy".into());
    }
    let r = f();
    HASHING.fetch_sub(1, SeqCst);
    Ok(r)
}
/// Login and enrollment, run in the connection thread: hash outside the journal thread.
fn password_step(peer: u32, req: &Value, jobs: &std::sync::mpsc::Sender<Job>) -> Result<Value> {
    let ask = |r: Value| -> Result<Value> {
        let (reply, answer) = std::sync::mpsc::channel();
        jobs.send((peer, r, reply)).map_err(|_| "broker stopped")?;
        let v = answer.recv_timeout(Duration::from_secs(10))?;
        if v["ok"] != true {
            return Err("denied".into());
        }
        Ok(v["result"].clone())
    };
    let user = user_arg(req)?;
    // Set by the gateway from the TCP peer (any value from the browser is replaced).
    let client = req["client"]
        .as_str()
        .filter(|c| c.len() <= 64)
        .unwrap_or("-");
    let password = req["password"]
        .as_str()
        .filter(|p| (1..=1024).contains(&p.len()))
        .ok_or("denied")?;
    // Refused before any hashing while the account or the client address is locked.
    let phc = ask(json!({"op":"session-credential","user":user,"client":client,"_internal":true}))
        .map_err(|_| "too many failed attempts or broker busy; try again later")?["phc"]
        .as_str()
        .ok_or("denied")?
        .to_owned();
    let failed = || {
        let _ = ask(json!({"op":"session-failed","user":user,"client":client,"_internal":true}));
    };
    if req["op"] == "session-enroll" {
        if password.chars().count() < 12 {
            return Err("password must have at least 12 characters".into());
        }
        let invite = req["invite"]
            .as_str()
            .filter(|i| i.len() <= 64)
            .ok_or("denied")?;
        let phc = with_hash_slot(|| hash_password(password))??;
        return ask(
            json!({"op":"session-enroll","user":user,"invite":invite,"phc":phc,"_internal":true}),
        )
        .inspect_err(|_| failed());
    }
    if !with_hash_slot(|| verify_password(password, &phc))? {
        failed();
        return Err("denied".into());
    }
    ask(json!({"op":"session-open","user":user,"phc":phc,"_internal":true}))
}
