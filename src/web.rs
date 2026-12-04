//! Local-only prototype HTTP transport. No generic command execution or direct DB writes.
use mbos::{Result,Store};
use serde_json::{json,Value};
use std::{collections::BTreeMap,io::{Read,Write},net::{TcpListener,TcpStream},time::Duration};
const PAGE:&str=include_str!("../workspace/index.html");
const MAX_BODY:usize=65536;
const MAX_HEADER:usize=16384;

pub fn serve(db:&str,address:&str)->Result<()> {
    let addr:std::net::SocketAddr=address.parse()?;
    if !addr.ip().is_loopback() && addr.ip().to_string()!="10.0.2.15" {return Err("Only loopback or the isolated QEMU guest address is supported".into());}
    Store::open(db)?;
    let mut random=[0u8;32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let token=random.iter().map(|b|format!("{b:02x}")).collect::<String>();
    let listener=TcpListener::bind(addr)?;
    println!("MBOS WEB READY {} TOKEN {}",listener.local_addr()?,token);
    std::io::stdout().flush()?;
    for mut stream in listener.incoming().flatten(){
        let _=handle(&mut stream,db,&token);
    }
    Ok(())
}

struct Request {method:String,path:String,headers:BTreeMap<String,String>,body:Vec<u8>}
fn request(s:&mut TcpStream)->Result<Request>{
    let mut header=Vec::new();
    while !header.ends_with(b"\r\n\r\n") {
        if header.len()>=MAX_HEADER{return Err("headers too large".into());}
        let mut byte=[0u8;1];s.read_exact(&mut byte)?;header.push(byte[0]);
    }
    let raw=std::str::from_utf8(&header)?;
    let mut lines=raw.split("\r\n");
    let parts=lines.next().ok_or("missing request")?.split_whitespace().collect::<Vec<_>>();
    if parts.len()!=3 || !matches!(parts[2],"HTTP/1.1"|"HTTP/1.0"){return Err("invalid request line".into());}
    let mut headers=BTreeMap::new();
    for line in lines.filter(|l|!l.is_empty()){
        let (k,v)=line.split_once(':').ok_or("invalid header")?;
        if headers.insert(k.to_ascii_lowercase(),v.trim().to_owned()).is_some(){return Err("duplicate header".into());}
    }
    if headers.contains_key("transfer-encoding"){return Err("chunked requests unsupported".into());}
    let size=headers.get("content-length").map(|v|v.parse::<usize>()).transpose()?.unwrap_or(0);
    if size>MAX_BODY{return Err("request too large".into());}
    let mut body=vec![0;size];s.read_exact(&mut body)?;
    Ok(Request{method:parts[0].into(),path:parts[1].into(),headers,body})
}
fn send(s:&mut TcpStream,code:u16,kind:&str,body:&str)->std::io::Result<()>{
    let status=match code{200=>"OK",400=>"Bad Request",401=>"Unauthorized",403=>"Forbidden",404=>"Not Found",409=>"Conflict",_=>"Internal Server Error"};
    write!(s,"HTTP/1.1 {code} {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n\r\n",body.len())?;
    s.write_all(body.as_bytes())
}
fn answer(s:&mut TcpStream,code:u16,value:Value)->std::io::Result<()>{send(s,code,"application/json; charset=utf-8",&value.to_string())}
fn handle(s:&mut TcpStream,db:&str,token:&str)->Result<()>{
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    s.set_write_timeout(Some(Duration::from_secs(3)))?;
    let r=match request(s){Ok(r)=>r,Err(_)=>{answer(s,400,json!({"error":"Invalid or oversized request"}))?;return Ok(());}};
    let host=r.headers.get("host").map(String::as_str).unwrap_or("");
    let allowed_host=host.split(':').next().is_some_and(|h|matches!(h,"localhost"|"127.0.0.1"));
    if !allowed_host{answer(s,403,json!({"error":"Local host only"}))?;return Ok(());}
    if r.method=="GET" && r.path=="/"{send(s,200,"text/html; charset=utf-8",PAGE)?;return Ok(());}
    if r.method!="POST" || r.path!="/api/model"{answer(s,404,json!({"error":"Not found"}))?;return Ok(());}
    if r.headers.get("origin").is_some_and(|o|o!=&format!("http://{host}")) || r.headers.get("sec-fetch-site").is_some_and(|v|v=="cross-site"){
        answer(s,403,json!({"error":"Cross-origin request denied"}))?;return Ok(());
    }
    let provided=r.headers.get("authorization").and_then(|x|x.strip_prefix("Bearer ")).unwrap_or("");
    let equal=provided.len()==token.len() && provided.bytes().zip(token.bytes()).fold(0u8,|n,(a,b)|n|(a^b))==0;
    if !equal{answer(s,401,json!({"error":"Enter the token printed on the MBOS console"}))?;return Ok(());}
    if r.headers.get("content-type").map(String::as_str)!=Some("application/json"){answer(s,400,json!({"error":"JSON required"}))?;return Ok(());}
    let result=(||->Result<Value>{
        let payload:Value=serde_json::from_slice(&r.body)?;
        let mut store=Store::open(db)?;
        dispatch(&mut store,&payload)
    })();
    match result{Ok(v)=>answer(s,200,v)?,Err(e)=>{
        let msg=e.to_string();
        let code=if msg.contains("revision conflict"){409}else{400};
        answer(s,code,json!({"error":msg}))?;
    }}
    Ok(())
}

fn dispatch(s:&mut Store,p:&Value)->Result<Value>{
    let str_arg=|key:&str|p[key].as_str().ok_or_else(||format!("Missing {key}"));
    let rev=||p["expected"].as_i64().ok_or("Missing expected revision");
    // Single local actor. The browser never chooses actor identity.
    let actor="local";
    Ok(match str_arg("op")?{
        "list"=>s.list()?,
        "get"=>json!(s.get(str_arg("id")?,p["revision"].as_i64())?),
        "put"=>json!(s.put(str_arg("id")?,str_arg("kind")?,rev()?,p["payload"].clone(),actor)?),
        "template"=>json!(s.put(str_arg("id")?,"document",rev()?,mbos::template_payload(str_arg("text")?)?,actor)?),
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
