use std::{io::{BufRead,BufReader,Read,Write},net::TcpStream,process::{Command,Stdio}};
use serde_json::{json,Value};
struct Child(std::process::Child);
impl Drop for Child{fn drop(&mut self){let _=self.0.kill();let _=self.0.wait();}}
fn req(addr:&str,token:&str,p:Value,origin:&str)->(u16,Value){
    let mut s=TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    let body=p.to_string();
    write!(s,"POST /api/model HTTP/1.1\r\nHost: {addr}\r\nOrigin: {origin}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    let mut response=String::new();s.read_to_string(&mut response).unwrap();
    let (header,body)=response.split_once("\r\n\r\n").unwrap();
    (header.split_whitespace().nth(1).unwrap().parse().unwrap(),serde_json::from_str(body).unwrap())
}
#[test]
fn local_workspace_api(){
    let dir=std::env::temp_dir().join(format!("mbos-web-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db=dir.join("db");
    let mut child=Child(Command::new(env!("CARGO_BIN_EXE_mbos")).arg(&db).args(["serve","127.0.0.1:0"]).stdout(Stdio::piped()).spawn().unwrap());
    let mut line=String::new();
    BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let parts=line.split_whitespace().collect::<Vec<_>>();
    assert_eq!(&parts[..3],&["MBOS","WEB","READY"]);
    let (addr,token)=(parts[3],parts[5]);
    let origin=format!("http://{addr}");
    assert_eq!(req(addr,"wrong",json!({"op":"list"}),&origin).0,401);
    assert_eq!(req(addr,token,json!({"op":"list"}),"http://evil.invalid").0,403);
    let call=|p|{let (code,value)=req(addr,token,p,&origin);assert_eq!(code,200,"{value}");value};
    assert_eq!(call(json!({"op":"put","id":"budget","kind":"data","expected":0,"payload":{"amount":50}})),1);
    assert_eq!(call(json!({"op":"template","id":"report","expected":0,"text":"Live {{budget:amount}}, pinned {{budget:amount@1}}"})),1);
    call(json!({"op":"baseline","name":"initial"}));
    assert_eq!(call(json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":60}})),2);
    assert_eq!(call(json!({"op":"resolve","id":"report"}))["rendered"],"Live 60, pinned 50");
    assert_eq!(call(json!({"op":"resolve","id":"report","baseline":"initial"}))["rendered"],"Live 50, pinned 50");
    assert_eq!(req(addr,token,json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":99}}),&origin).0,409);
    assert_eq!(call(json!({"op":"impact","id":"budget"})),json!(["report"]));
    assert!(call(json!({"op":"verify"}))["head"].is_string());
    drop(child);
    std::fs::remove_dir_all(dir).unwrap();
}
