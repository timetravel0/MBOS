#![no_std]
#![no_main]
extern crate alloc;
use alloc::vec::Vec;
use vibe_rt::{channel::Channel, process::{self,Command}, time::{Duration,Instant}, println};
use mbos_probe as model;
use model::capability::{Grant,Operation};
use model::{Session,decode_edit,next_revision};
vibe_rt::entry!(main);

const ID:u64=8;
const SESSION:Session=Session{principal:1,generation:1};
const GRANT:Grant<'static>=Grant{principal:1,resource:"0000000000000008",operation:Operation::Write,generation:1};

fn read(ch:&Channel)->Result<Vec<u8>,vibe_rt::Error>{
    let mut bytes=Vec::new();let mut handles=Vec::new();
    ch.recv(&mut bytes,&mut handles,Some(Instant::after(Duration::from_secs(5))))?;
    if !handles.is_empty(){return Err(vibe_rt::Error::INVALID);}
    Ok(bytes)
}
fn send(ch:&Channel,bytes:&[u8])->Result<(),vibe_rt::Error>{
    ch.write(bytes,&mut Vec::new())
}
fn worker()->Result<(),vibe_rt::Error>{
    let h=process::take_startup_handle(0).ok_or(vibe_rt::Error::INVALID)?;
    let ch=Channel::from_handle(h);
    let mut revision=0;
    let mut active=1;
    // Fixed scenario only: the parent owns the peer endpoint. No registry,
    // no global service, no persistence, no client identity fields.
    for n in 0..6{
        let bytes=read(&ch)?;
        if n==5{active=2;}
        let outcome=decode_edit(&bytes).and_then(|e|next_revision(e,ID,revision,SESSION,GRANT,active));
        let response=match outcome{
            Ok(next)=>{revision=next;next},
            Err(model::Error::Conflict)=>u64::MAX-1,
            Err(model::Error::Denied)=>u64::MAX-2,
            Err(_)=>u64::MAX,
        };
        send(&ch,&response.to_le_bytes())?;
    }
    Ok(())
}
fn parent()->Result<(),vibe_rt::Error>{
    let (client,server)=Channel::create()?;
    let child=Command::new("/bin/mbos-probe").arg("worker").handle(server.into_handle()).spawn()?;
    let result=(||{
        for (id,expected,text,want) in [
            (ID,0u64,b"First note".as_slice(),1),
            (ID,1,b"Updated note".as_slice(),2),
            (ID,1,b"Stale".as_slice(),u64::MAX-1),
            (9,2,b"Wrong object".as_slice(),u64::MAX),
            (ID,2,&[255],u64::MAX),
            (ID,2,b"Revoked".as_slice(),u64::MAX-2),
        ]{
            let mut msg=Vec::new();msg.extend(id.to_le_bytes());msg.extend(expected.to_le_bytes());msg.extend(text);
            send(&client,&msg)?;
            let reply=read(&client)?;
            if reply.as_slice()!=want.to_le_bytes(){return Err(vibe_rt::Error::BAD_STATE);}
        }
        if child.wait_deadline(Some(Instant::after(Duration::from_secs(5))))?!=0{return Err(vibe_rt::Error::BAD_STATE);}
        Ok(())
    })();
    if result.is_err(){let _=child.kill();}
    result
}
fn main()->i32{
    if process::args().nth(1)==Some("worker"){return if worker().is_ok(){0}else{1};}
    match parent(){
        Ok(())=>{println!("MBOS ARM64 IPC PASS");0}
        Err(e)=>{println!("MBOS ARM64 IPC FAIL {:?}",e);1}
    }
}
