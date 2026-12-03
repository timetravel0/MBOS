use mbos::{Result, Store};
use serde_json::{json, Value};

fn run()->Result<()> {
    let a:Vec<String>=std::env::args().skip(1).collect();
    let arg=|i:usize| a.get(i).map(String::as_str).ok_or("missing argument");
    let mut store=Store::open(arg(0)?)?;
    // ponytail: declared identity, not authenticated; replace with OS user or keys when R-010 needs real security.
    let actor=std::env::var("MBOS_ACTOR").unwrap_or_else(|_|"local".into());
    let actor=actor.as_str();
    let output=match arg(1)? {
        "put"=>json!(store.put(arg(2)?,arg(3)?,arg(4)?.parse()?,serde_json::from_str::<Value>(arg(5)?)?,actor)?),
        "get"=>json!(store.get(arg(2)?,a.get(3).map(|s|s.parse()).transpose()?)?),
        "history"=>json!(store.history(arg(2)?)?),
        "resolve"=>store.resolve_at(arg(2)?,a.get(3).map(String::as_str))?,
        "impact"=>json!(store.impact(arg(2)?)?),
        "restore"=>json!(store.restore(arg(2)?,arg(3)?.parse()?,arg(4)?.parse()?,actor)?),
        "baseline"=>store.baseline(arg(2)?,actor)?,
        "transfer"=>json!(store.transfer(arg(2)?,arg(3)?.parse()?,arg(4)?,actor)?),
        "authority"=>json!(store.authority(arg(2)?)?.ok_or("unknown object")?),
        "verify"=>store.verify()?,
        "head"=>json!(store.head()?),
        "render"=>store.render(std::path::Path::new(arg(2)?),a.get(3).map(String::as_str))?,
        "replay"=>json!(store.replay(&mut Store::open(arg(2)?)?)?),
        _=>return Err("unknown command: put/get/history/resolve/impact/restore/transfer/authority/baseline/replay/verify/head/render".into()),
    };
    println!("{}",serde_json::to_string_pretty(&output)?);Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("mbos: {e}");std::process::exit(1);}}
