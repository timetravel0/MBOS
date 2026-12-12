#[cfg(target_os = "linux")]
mod runtime;
mod web;
use mbos::{Result, Store};
use serde_json::{json, Value};

fn run() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| a.get(i).map(String::as_str).ok_or("missing argument");
    if a.is_empty() || matches!(a.first().map(String::as_str), Some("--help" | "help")) {
        println!("MBOS core: mbos DATABASE COMMAND; commands: list, baselines, create, set, document, text, template, edit-template, read, link, get, history, resolve, impact, baseline, restore, transfer, authority, verify, head, render, replay, serve ADDRESS. Secure runtime web gateway: mbos BROKER_SOCKET gateway ADDRESS [UID [TLS_DIR [PUBLIC_HOST]]]. See docs/USAGE.md for arguments.");
        return Ok(());
    }
    // Host-side extraction without a sandbox, for development and cross-checks.
    if arg(0)? == "extract" {
        let p = arg(1)?;
        print!("{}", mbos::extract::extract(p, &std::fs::read(p)?)?);
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if arg(0)? == "runtime-call" {
        return runtime::client(std::path::Path::new(arg(1)?), arg(2)?);
    }
    #[cfg(target_os = "linux")]
    if arg(0)? == "runtime-worker" {
        return runtime::worker();
    }
    #[cfg(target_os = "linux")]
    if arg(0)? == "runtime-parse" {
        return runtime::parser(a.get(1).map(String::as_str));
    }
    #[cfg(target_os = "linux")]
    if arg(1)? == "runtime-serve" {
        return runtime::serve(std::path::Path::new(arg(0)?), std::path::Path::new(arg(2)?));
    }
    if arg(1)? == "serve" {
        return web::serve(arg(0)?, arg(2)?);
    }
    if arg(1)? == "gateway" {
        return web::gateway(
            arg(0)?,
            arg(2)?,
            a.get(3).map(|u| u.parse()).transpose()?,
            a.get(4).map(String::as_str).filter(|d| !d.is_empty()),
            a.get(5).map(String::as_str),
        );
    }
    let mut store = Store::open(arg(0)?)?;
    // ponytail: declared identity, not authenticated; replace with OS user or keys when R-010 needs real security.
    let actor = std::env::var("MBOS_ACTOR").unwrap_or_else(|_| "local".into());
    let actor = actor.as_str();
    let output = match arg(1)? {
        "fs-list" => {
            for name in store.model_files()? {
                println!("{name}");
            }
            return Ok(());
        }
        "fs-read" => {
            print!("{}", store.model_file(arg(2)?)?);
            return Ok(());
        }
        "classify" => store.classify(arg(2)?, a.get(3).map(String::as_str))?,
        "compose" => {
            mbos::analysis::compose(&serde_json::from_str(&std::fs::read_to_string(arg(2)?)?)?)?
        }
        "what-if" => store.what_if(
            arg(2)?,
            arg(3)?.parse()?,
            serde_json::from_str(&std::fs::read_to_string(arg(4)?)?)?,
            actor,
        )?,
        "coverage" => store.coverage(
            &serde_json::from_str(&std::fs::read_to_string(arg(2)?)?)?,
            a.get(3).map(String::as_str),
        )?,
        "reconcile" => {
            store.reconcile(&serde_json::from_str(&std::fs::read_to_string(arg(2)?)?)?)?
        }
        "semantic-context" => store.semantic_context()?,
        "trace" => store.trace(arg(2)?, a.get(3).map(String::as_str), 1000)?,
        "import-preview" | "import-commit" => {
            let p: Value = serde_json::from_str(&std::fs::read_to_string(arg(2)?)?)?;
            store.semantic_import(
                &p,
                actor,
                if arg(1)? == "import-commit" {
                    Some(arg(3)?)
                } else {
                    None
                },
            )?
        }
        "ontologies" => store.ontologies()?,
        "ontology" => json!(store.put(
            arg(2)?,
            "ontology",
            arg(3)?.parse()?,
            serde_json::from_str(&std::fs::read_to_string(arg(4)?)?)?,
            actor
        )?),
        "instance" => json!(store.put(
            arg(2)?,
            "instance",
            arg(3)?.parse()?,
            serde_json::from_str(&std::fs::read_to_string(arg(4)?)?)?,
            actor
        )?),
        "list" => store.list()?,
        "status" => {
            json!({"schema":mbos::SCHEMA,"objects":store.list()?.as_array().map_or(0,Vec::len),"baselines":store.list_baselines()?.as_array().map_or(0,Vec::len),"head":store.head()?,"actor":actor})
        }
        "baselines" => store.list_baselines()?,
        "create" => json!(store.put(arg(2)?, "data", 0, json!({}), actor)?),
        "set" => {
            let id = arg(2)?;
            let (rev, kind, mut payload) = store.get(id, None)?;
            if kind != "data" {
                return Err("set requires a data object".into());
            }
            let field = arg(3)?;
            if field.is_empty() {
                return Err("field must not be empty".into());
            }
            let raw = arg(4)?;
            let value = serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!(raw));
            payload[field] = value;
            json!(store.put(id, &kind, rev, payload, actor)?)
        }
        "template" => json!(store.put(
            arg(2)?,
            "document",
            0,
            mbos::template_payload(arg(3)?)?,
            actor
        )?),
        "edit-template" => {
            let id = arg(2)?;
            let (rev, kind, payload) = store.get(id, None)?;
            if kind != "document" || payload["template"] != json!(true) {
                return Err("edit-template requires a template document".into());
            }
            let mut next = mbos::template_payload(arg(3)?)?;
            for k in ["source_artifact", "source_sha256", "import_plan"] {
                if let Some(v) = payload.get(k) {
                    next[k] = v.clone();
                }
            }
            json!(store.put(id, &kind, rev, next, actor)?)
        }
        "read" => {
            let doc = store.resolve_at(arg(2)?, a.get(3).map(String::as_str))?;
            println!(
                "{}",
                doc["rendered"]
                    .as_str()
                    .or_else(|| doc["text"].as_str())
                    .ok_or("missing text")?
            );
            return Ok(());
        }
        "document" => json!(store.put(
            arg(2)?,
            "document",
            0,
            json!({"text":arg(3)?,"refs":[]}),
            actor
        )?),
        "link" => {
            let id = arg(2)?;
            let (rev, kind, mut payload) = store.get(id, None)?;
            if kind != "document" {
                return Err("link requires a document".into());
            }
            if payload["template"] == json!(true) {
                return Err("use edit-template to change template references".into());
            }
            let pin = match a.get(5).map(String::as_str) {
                None | Some("live") => None,
                Some(n) => Some(n.parse::<i64>()?),
            };
            let reference = json!({"id":arg(3)?,"field":arg(4)?,"rev":pin});
            let refs = payload["refs"].as_array_mut().ok_or("invalid document")?;
            if refs.contains(&reference) {
                return Err("reference already exists".into());
            }
            refs.push(reference);
            json!(store.put(id, &kind, rev, payload, actor)?)
        }
        "text" => {
            let id = arg(2)?;
            let (rev, kind, mut payload) = store.get(id, None)?;
            if kind != "document" {
                return Err("text requires a document".into());
            }
            if payload["template"] == json!(true) {
                return Err("use edit-template".into());
            }
            payload["text"] = json!(arg(3)?);
            json!(store.put(id, &kind, rev, payload, actor)?)
        }
        "put" => json!(store.put(
            arg(2)?,
            arg(3)?,
            arg(4)?.parse()?,
            serde_json::from_str::<Value>(arg(5)?)?,
            actor
        )?),
        "get" => json!(store.get(arg(2)?, a.get(3).map(|s| s.parse()).transpose()?)?),
        "history" => json!(store.history(arg(2)?)?),
        "resolve" => store.resolve_at(arg(2)?, a.get(3).map(String::as_str))?,
        "impact" => json!(store.impact(arg(2)?)?),
        "restore" => json!(store.restore(arg(2)?, arg(3)?.parse()?, arg(4)?.parse()?, actor)?),
        "baseline" => store.baseline(arg(2)?, actor)?,
        "transfer" => json!(store.transfer(arg(2)?, arg(3)?.parse()?, arg(4)?, actor)?),
        "authority" => json!(store.authority(arg(2)?)?.ok_or("unknown object")?),
        "verify" => store.verify()?,
        "head" => json!(store.head()?),
        "render" => store.render(std::path::Path::new(arg(2)?), a.get(3).map(String::as_str))?,
        "replay" => json!(store.replay(&mut Store::open(arg(2)?)?)?),
        _ => return Err("unknown command; run mbos --help for commands".into()),
    };
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("mbos: {e}");
        std::process::exit(1);
    }
}
