//! First local reference monitor. Linux UID is the principal; no caller-selected actor.
//! Only the broker owns the protected database. Root and broker UID are trusted.
use mbos::{Result,Store};
use serde_json::{json,Value};
use std::io::{BufRead,BufReader,Read,Write};
use std::os::unix::{fs::{MetadataExt,PermissionsExt},net::{UnixListener,UnixStream},io::AsRawFd};
use std::path::Path;
use std::time::Duration;
use std::collections::BTreeSet;

const POLICY:&str="runtime-policy";
const ADMIN:&str="runtime-admin";
const MAX:usize=65536;
#[repr(C)]
struct Peer {pid:i32,uid:u32,gid:u32}
unsafe extern "C" {
    fn getsockopt(fd:i32,level:i32,name:i32,value:*mut std::ffi::c_void,len:*mut u32)->i32;
    fn geteuid()->u32;
    fn umask(mask:u32)->u32;
    fn flock(fd:i32,operation:i32)->i32;
}
fn uid(stream:&UnixStream)->Result<u32>{
    let mut peer=Peer{pid:0,uid:0,gid:0};
    let mut len=std::mem::size_of::<Peer>() as u32;
    // Linux SOL_SOCKET=1, SO_PEERCRED=17. Kernel fills exactly struct ucred.
    // The fd is borrowed for this call and both output buffers are valid.
    let rc=unsafe{getsockopt(stream.as_raw_fd(),1,17,(&mut peer as *mut Peer).cast(),&mut len)};
    if rc!=0||len as usize!=std::mem::size_of::<Peer>(){return Err("peer credentials unavailable".into());}
    Ok(peer.uid)
}
fn effective_uid()->u32{unsafe{geteuid()}}
fn private_dir(path:&Path)->Result<()>{
    let m=std::fs::symlink_metadata(path)?;
    if !m.is_dir()||m.uid()!=effective_uid()||m.mode()&0o077!=0{return Err("storage directory must be owned by broker UID, mode 0700".into());}
    Ok(())
}
fn check_file(path:&Path)->Result<()>{
    match std::fs::symlink_metadata(path){
        Ok(m) if m.is_file()&&m.uid()==effective_uid()&&m.mode()&0o077==0&&m.nlink()==1=>Ok(()),
        Ok(_)=>Err("unsafe database file".into()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e.into()),
    }
}
fn valid_id(id:&str)->bool{
    (1..=128).contains(&id.len())&&!id.starts_with('.')&&id.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'))
}
fn resource_id(id:&str)->bool{valid_id(id)&&id!=POLICY&&!id.starts_with("runtime-")}
fn validate_policy(p:&Value)->Result<()>{
    let entries=p["grants"].as_array().ok_or("grants array required")?;
    if p.as_object().is_none_or(|o|o.len()!=1)||entries.len()>10000{return Err("invalid policy".into());}
    let mut seen=BTreeSet::new();
    for g in entries{
        let uid=g["uid"].as_u64().filter(|x|*x>0&&*x<=u32::MAX as u64).ok_or("invalid principal UID")?;
        let id=g["id"].as_str().filter(|x|resource_id(x)).ok_or("invalid resource id")?;
        let op=g["op"].as_str().filter(|x|matches!(*x,"read"|"write")).ok_or("invalid capability")?;
        if g.as_object().is_none_or(|o|o.len()!=3)||!seen.insert((uid,id,op)){return Err("invalid or duplicate grant".into());}
    }
    Ok(())
}
fn policy(s:&Store)->Result<(i64,Value)>{
    let (rev,kind,p)=s.get(POLICY,None)?;
    if kind!="data"||s.authority(POLICY)?.as_deref()!=Some(ADMIN){return Err("invalid policy authority".into());}
    validate_policy(&p)?;Ok((rev,p))
}
fn allowed(p:&Value,uid:u32,id:&str,op:&str)->bool{
    p["grants"].as_array().is_some_and(|a|a.iter().any(|g|g["uid"].as_u64()==Some(uid as u64)&&g["id"]==id&&g["op"]==op))
}
fn dispatch(s:&mut Store,peer:u32,req:&Value)->Result<Value>{
    let op=req["op"].as_str().ok_or("denied")?;
    let (generation,p)=policy(s)?;
    let admin=peer==0;
    if op=="policy"{
        if !admin{return Err("denied".into());}
        return Ok(json!({"generation":generation,"policy":p}));
    }
    if op=="policy-replace"{
        if !admin{return Err("denied".into());}
        validate_policy(&req["policy"])?;
        for g in req["policy"]["grants"].as_array().ok_or("invalid policy")?{
            let id=g["id"].as_str().ok_or("invalid id")?;
            if s.get(id,None)?.1!="data"{return Err("only scalar data resources supported".into());}
        }
        let rev=s.put(POLICY,"data",req["expected"].as_i64().ok_or("expected generation required")?,req["policy"].clone(),ADMIN)?;
        return Ok(json!({"generation":rev}));
    }
    let id=req["id"].as_str().filter(|x|resource_id(x)).ok_or("denied")?;
    match op{
        "read"=>{
            if !admin&&!allowed(&p,peer,id,"read"){return Err("denied".into());}
            let (rev,kind,payload)=s.get(id,None).map_err(|_|"denied")?;
            if kind!="data"{return Err("denied".into());}
            Ok(json!({"id":id,"rev":rev,"payload":payload,"generation":generation}))
        }
        "create"|"write"=>{
            if op=="create"&&!admin{return Err("denied".into());}
            if !admin&&(!allowed(&p,peer,id,"write")||!allowed(&p,peer,id,"read")){return Err("denied".into());}
            let expected=req["expected"].as_i64().ok_or("expected revision required")?;
            if (op=="create"&&expected!=0)||(op=="write"&&expected<=0){return Err("invalid expected revision".into());}
            if op=="write"&&s.get(id,None).map_err(|_|"denied")?.1!="data"{return Err("denied".into());}
            let v=&req["payload"];
            if !v.is_object()||v.as_object().is_some_and(|o|o.values().any(|x|x.is_array()||x.is_object())){return Err("flat scalar payload required".into());}
            // Broker remains authoritative; authenticated UID is recorded inside the
            // privileged journal payload as metadata, not trusted client input.
            let mut payload=v.clone();
            if payload.get("_runtime_uid").is_some(){return Err("reserved property".into());}
            payload["_runtime_uid"]=json!(peer);
            let rev=s.put(id,"data",expected,payload,ADMIN)?;
            Ok(json!({"rev":rev,"generation":generation}))
        }
        _=>Err("denied".into()),
    }
}
fn handle(mut stream:UnixStream,s:&mut Store)->Result<()>{
    let principal=uid(&stream)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut line=Vec::new();
    // Bound a single request; no long-lived handles, policy checked on each call.
    let n=BufReader::new(&stream).take((MAX+1) as u64).read_until(b'\n',&mut line)?;
    if n==0||n>MAX||line.last()!=Some(&b'\n'){return Err("invalid request".into());}
    let result:Result<Value>=(||{let v=serde_json::from_slice::<Value>(&line)?;dispatch(s,principal,&v)})();
    let response=match result{Ok(v)=>json!({"ok":true,"result":v}),Err(_)=>json!({"ok":false,"error":"denied or invalid request"})};
    writeln!(stream,"{response}")?;Ok(())
}
pub fn serve(db:&Path,socket:&Path)->Result<()>{
    if effective_uid()!=0{return Err("initial runtime requires root broker; use isolated VM".into());}
    // Single-threaded startup, before any files are created.
    unsafe{umask(0o077);}
    let dir=db.parent().ok_or("storage parent required")?;
    private_dir(dir)?;
    check_file(db)?;
    let lock_path=dir.join(".broker.lock");
    check_file(&lock_path)?;
    let lock=std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(lock_path)?;
    // LOCK_EX | LOCK_NB, held for broker lifetime.
    if unsafe{flock(lock.as_raw_fd(),6)}!=0{return Err("runtime already active".into());}
    for suffix in ["-wal","-shm","-journal"]{
        let mut name=db.as_os_str().to_os_string();name.push(suffix);check_file(Path::new(&name))?;
    }
    let sockdir=socket.parent().ok_or("socket parent required")?;
    let m=std::fs::symlink_metadata(sockdir)?;
    if !m.is_dir()||m.uid()!=0||m.mode()&0o022!=0{return Err("socket directory must be root owned and not group/world writable".into());}
    if socket.exists(){return Err("socket already exists; remove only after stopping prior broker".into());}
    let mut s=Store::open(db)?;
    std::fs::set_permissions(db,std::fs::Permissions::from_mode(0o600))?;
    s.verify()?;
    match s.get(POLICY,None){
        Ok(_)=>{policy(&s)?;}
        Err(_)=>{if !s.list()?.as_array().is_some_and(Vec::is_empty){return Err("runtime requires fresh dedicated database".into());}s.put(POLICY,"data",0,json!({"grants":[]}),ADMIN)?;}
    }
    let listener=UnixListener::bind(socket)?;
    std::fs::set_permissions(socket,std::fs::Permissions::from_mode(0o666))?;
    println!("MBOS RUNTIME READY");std::io::stdout().flush()?;
    for stream in listener.incoming(){let stream=stream?;let _=handle(stream,&mut s);}
    Ok(())
}
