//! Local-only prototype HTTP transport. No generic command execution or direct DB writes.
use mbos::{Result,Store};
use serde_json::{json,Value};
use std::{collections::BTreeMap,io::{Read,Write},net::TcpListener,time::Duration};
const PAGE:&str=include_str!("../workspace/index.html");
const RUNTIME_PAGE:&str=include_str!("../workspace/runtime.html");
/// Where requests go: the development store, or the secure broker socket (gateway mode).
#[derive(Clone,Copy)]
enum Backend<'a>{Store(&'a str),Broker(&'a str)}
const MAX_BODY:usize=65536;
const MAX_HEADER:usize=16384;

pub fn serve(db:&str,address:&str)->Result<()> {Store::open(db)?;run(Backend::Store(db),address,None)}

/// Runtime web gateway: an ordinary non-root broker client. Started as root, it first drops to
/// `uid`; it never opens the database and can do only what the broker grants that UID.
/// With `tls_dir` the gateway serves HTTPS: cert.pem and key.pem are read (or generated on first
/// use) before dropping privileges, so UID 61900 never holds a readable key file.
pub fn gateway(socket:&str,address:&str,uid:Option<u32>,tls_dir:Option<&str>)->Result<()> {
    let tls=tls_dir.map(tls_config).transpose()?;
    drop_privileges(uid)?;
    std::os::unix::net::UnixStream::connect(socket)?;
    run(Backend::Broker(socket),address,tls)
}
fn tls_config(dir:&str)->Result<std::sync::Arc<rustls::ServerConfig>>{
    use rustls::pki_types::{CertificateDer,PrivateKeyDer,pem::PemObject};
    use std::os::unix::fs::{OpenOptionsExt,PermissionsExt};
    let dir=std::path::Path::new(dir);
    let (cert,key)=(dir.join("cert.pem"),dir.join("key.pem"));
    if !cert.exists()&&!key.exists(){
        // Self-signed, trust on first use: compare the fingerprint printed below with the browser's.
        std::fs::create_dir_all(dir)?;std::fs::set_permissions(dir,std::fs::Permissions::from_mode(0o700))?;
        let c=rcgen::generate_simple_self_signed(vec!["localhost".to_owned(),"127.0.0.1".to_owned()])?;
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&key)?.write_all(c.key_pair.serialize_pem().as_bytes())?;
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&cert)?.write_all(c.cert.pem().as_bytes())?;
    }
    let certs=CertificateDer::pem_file_iter(&cert).map_err(|e|format!("{e:?}"))?.collect::<std::result::Result<Vec<_>,_>>().map_err(|e|format!("{e:?}"))?;
    let key=PrivateKeyDer::from_pem_file(&key).map_err(|e|format!("{e:?}"))?;
    let first=certs.first().ok_or("no certificate in cert.pem")?;
    use sha2::{Digest,Sha256};
    println!("MBOS WEB TLS SHA256 {}",Sha256::digest(first).iter().map(|b|format!("{b:02X}")).collect::<Vec<_>>().join(":"));
    // ring, not aws-lc-rs: no cmake/C++ toolchain in the musl image build. Cost: no post-quantum key exchange.
    #[allow(deprecated)]
    let config=rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()?.with_no_client_auth().with_single_cert(certs,key)?;
    Ok(std::sync::Arc::new(config))
}
#[cfg(target_os="linux")]
fn drop_privileges(uid:Option<u32>)->Result<()>{
    use libc::{geteuid,setgroups,setgid,setuid};
    if unsafe{geteuid()}!=0{return if uid.is_none_or(|u|u==unsafe{geteuid()}){Ok(())}else{Err("cannot change UID without root".into())};}
    let u=uid.filter(|u|*u!=0).ok_or("gateway must run as a non-root UID")?;
    if unsafe{setgroups(0,std::ptr::null())!=0||setgid(u)!=0||setuid(u)!=0||geteuid()!=u}{return Err("privilege drop failed".into());}
    Ok(())
}
#[cfg(not(target_os="linux"))]
fn drop_privileges(uid:Option<u32>)->Result<()>{
    if uid.is_some_and(|u|u!=unsafe{libc::geteuid()}){return Err("UID switching requires Linux".into());}Ok(())
}
fn run(backend:Backend,address:&str,tls:Option<std::sync::Arc<rustls::ServerConfig>>)->Result<()> {
    let addr:std::net::SocketAddr=address.parse()?;
    if !addr.ip().is_loopback() && addr.ip().to_string()!="10.0.2.15" {return Err("Only loopback or the isolated QEMU guest address is supported".into());}
    let mut random=[0u8;32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let token=random.iter().map(|b|format!("{b:02x}")).collect::<String>();
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let agent_token=random.iter().map(|b|format!("{b:02x}")).collect::<String>();
    let listener=TcpListener::bind(addr)?;
    println!("MBOS WEB READY {} TOKEN {}",listener.local_addr()?,token);
    // Agents reach the secure runtime through MCP under their own UID, not the gateway.
    if matches!(backend,Backend::Store(_)){println!("MBOS AGENT TOKEN {agent_token}");}
    std::io::stdout().flush()?;
    // ponytail: one connection at a time, each bounded by 3 s timeouts; threads if pages get slow.
    for mut stream in listener.incoming().flatten(){
        if stream.set_read_timeout(Some(Duration::from_secs(3))).is_err()||stream.set_write_timeout(Some(Duration::from_secs(3))).is_err(){continue;}
        match &tls{
            None=>{let _=handle(&mut stream,"http",backend,&token,&agent_token);}
            Some(config)=>{
                let Ok(conn)=rustls::ServerConnection::new(config.clone()) else{continue;};
                let mut s=rustls::StreamOwned::new(conn,stream);
                if handle(&mut s,"https",backend,&token,&agent_token).is_ok(){s.conn.send_close_notify();let _=s.flush();}
            }
        }
    }
    Ok(())
}

struct Request {method:String,path:String,headers:BTreeMap<String,String>,body:Vec<u8>}
fn request(s:&mut impl Read)->Result<Request>{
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
fn send(s:&mut impl Write,code:u16,kind:&str,body:&str)->std::io::Result<()>{
    let status=match code{200=>"OK",400=>"Bad Request",401=>"Unauthorized",403=>"Forbidden",404=>"Not Found",409=>"Conflict",502=>"Bad Gateway",_=>"Internal Server Error"};
    write!(s,"HTTP/1.1 {code} {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n\r\n",body.len())?;
    s.write_all(body.as_bytes())
}
fn answer(s:&mut impl Write,code:u16,value:Value)->std::io::Result<()>{send(s,code,"application/json; charset=utf-8",&value.to_string())}
fn handle<S:Read+Write>(s:&mut S,scheme:&str,backend:Backend,token:&str,agent_token:&str)->Result<()>{
    let r=match request(s){Ok(r)=>r,Err(_)=>{answer(s,400,json!({"error":"Invalid or oversized request"}))?;return Ok(());}};
    let host=r.headers.get("host").map(String::as_str).unwrap_or("");
    let allowed_host=host.split(':').next().is_some_and(|h|matches!(h,"localhost"|"127.0.0.1"));
    if !allowed_host{answer(s,403,json!({"error":"Local host only"}))?;return Ok(());}
    let (page,api)=match backend{Backend::Store(_)=>(PAGE,"/api/model"),Backend::Broker(_)=>(RUNTIME_PAGE,"/api/runtime")};
    if r.method=="GET" && r.path=="/"{send(s,200,"text/html; charset=utf-8",page)?;return Ok(());}
    if r.method!="POST" || r.path!=api{answer(s,404,json!({"error":"Not found"}))?;return Ok(());}
    if r.headers.get("origin").is_some_and(|o|o!=&format!("{scheme}://{host}")) || r.headers.get("sec-fetch-site").is_some_and(|v|v=="cross-site"){
        answer(s,403,json!({"error":"Cross-origin request denied"}))?;return Ok(());
    }
    let provided=r.headers.get("authorization").and_then(|x|x.strip_prefix("Bearer ")).unwrap_or("");
    let equal=provided.len()==token.len() && provided.bytes().zip(token.bytes()).fold(0u8,|n,(a,b)|n|(a^b))==0;
    let agent=matches!(backend,Backend::Store(_))&&provided.len()==agent_token.len() && provided.bytes().zip(agent_token.bytes()).fold(0u8,|n,(a,b)|n|(a^b))==0;
    // Gateway: a bearer that is not the console token is a session token; the broker verifies it.
    let session=matches!(backend,Backend::Broker(_))&&!equal&&!provided.is_empty();
    if !equal&&!agent&&!session&&!matches!(backend,Backend::Broker(_)){answer(s,401,json!({"error":"Enter the token printed on the MBOS console"}))?;return Ok(());}
    if r.headers.get("content-type").map(String::as_str)!=Some("application/json"){answer(s,400,json!({"error":"JSON required"}))?;return Ok(());}
    if let Backend::Broker(socket)=backend{
        // Forward; the broker authenticates this process's UID, verifies sessions and decides.
        let reply=(||->Result<Value>{
            let mut payload:Value=serde_json::from_slice(&r.body)?;
            let o=payload.as_object_mut().ok_or("JSON object required")?;
            o.remove("session");
            let login=matches!(o.get("op").and_then(Value::as_str),Some("session-login"|"session-enroll"));
            if session&&!login{o.insert("session".into(),json!(provided));}
            if !equal&&!session&&!login{return Ok(json!({"ok":false,"error":"Log in, or enter the token printed on the MBOS console"}));}
            // A descriptor cannot cross HTTP; refuse instead of holding handles in the gateway.
            if payload["op"]=="resource-open"{return Ok(json!({"ok":false,"error":"resource handles are local only"}));}
            let mut b=std::os::unix::net::UnixStream::connect(socket)?;
            b.set_read_timeout(Some(Duration::from_secs(3)))?;
            b.write_all(format!("{payload}\n").as_bytes())?;
            let mut line=String::new();
            std::io::BufRead::read_line(&mut std::io::BufReader::new(b.take(4*1024*1024)),&mut line)?;
            Ok(serde_json::from_str(&line)?)
        })();
        match reply{Ok(v)=>answer(s,200,v)?,Err(_)=>answer(s,502,json!({"error":"Broker unavailable"}))?}
        return Ok(());
    }
    let Backend::Store(db)=backend else{unreachable!()};
    let result=(||->Result<Value>{
        let payload:Value=serde_json::from_slice(&r.body)?;
        if agent&&!matches!(payload["op"].as_str(),Some("semantic-context"|"trace"|"get"|"reconcile"|"coverage"|"import-preview"|"classify"|"list"|"ontologies")){return Err("agent token is read/preview only".into());}
        let mut store=Store::open(db)?;
        mbos::model_api::dispatch(&mut store,&payload,"local")
    })();
    match result{Ok(v)=>answer(s,200,v)?,Err(e)=>{
        let msg=e.to_string();
        let code=if msg.contains("revision conflict"){409}else{400};
        answer(s,code,json!({"error":msg}))?;
    }}
    Ok(())
}

