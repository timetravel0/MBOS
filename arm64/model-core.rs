#![no_std]
//! Portable MBOS document transition contract. No storage, transport or identity provider.
#[path="../src/capability.rs"]
pub mod capability;

use capability::{Grant,Operation,Request,permits};

pub const MAX_TEXT:usize=4096;
/// Canonical resource name, scoped to one object, not the document type.
pub fn resource(id:u64)->[u8;16]{
    let mut name=[b'0';16];
    for (i,b) in name.iter_mut().enumerate(){
        *b=b"0123456789abcdef"[((id>>(60-4*i))&15) as usize];
    }
    name
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Malformed,Denied,Conflict,Exhausted}

/// Identity is supplied by trusted transport, never decoded from a client message.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Session{pub principal:u32,pub generation:u64}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Edit<'a>{pub id:u64,pub expected:u64,pub text:&'a str}

/// Wire: little-endian object ID and expected revision, followed by UTF-8.
pub fn decode_edit(bytes:&[u8])->Result<Edit<'_>,Error>{
    if !(16..=16+MAX_TEXT).contains(&bytes.len()){return Err(Error::Malformed);}
    let id=u64::from_le_bytes(bytes[..8].try_into().map_err(|_|Error::Malformed)?);
    let expected=u64::from_le_bytes(bytes[8..16].try_into().map_err(|_|Error::Malformed)?);
    let text=core::str::from_utf8(&bytes[16..]).map_err(|_|Error::Malformed)?;
    if id==0{return Err(Error::Malformed);}
    Ok(Edit{id,expected,text})
}

/// Called by the authoritative service before durable append. The caller must
/// serialize validation and commit, and obtain grant/session from trusted handles.
/// A successful return is a proposed revision, not a durable write.
pub fn next_revision(edit:Edit<'_>,id:u64,current:u64,session:Session,grant:Grant<'_>,active:u64)->Result<u64,Error>{
    let name=resource(id);
    let name=core::str::from_utf8(&name).map_err(|_|Error::Malformed)?;
    if !permits(grant,Request{principal:session.principal,resource:name,operation:Operation::Write,generation:session.generation},active){
        return Err(Error::Denied);
    }
    if edit.id==0||edit.id!=id||edit.text.len()>MAX_TEXT{return Err(Error::Malformed);}
    if edit.expected!=current{return Err(Error::Conflict);}
    current.checked_add(1).ok_or(Error::Exhausted)
}

#[cfg(test)]
mod tests{
    extern crate std;
    use super::*;
    use std::vec::Vec;
    const SESSION:Session=Session{principal:1,generation:7};
    const GRANT:Grant<'static>=Grant{principal:1,resource:"0000000000000008",operation:Operation::Write,generation:7};
    fn wire(id:u64,rev:u64,text:&[u8])->Vec<u8>{
        let mut out=Vec::new();out.extend(id.to_le_bytes());out.extend(rev.to_le_bytes());out.extend(text);out
    }
    #[test] fn create_and_edit_utf8(){
        let b=wire(8,0,"Caffè — note".as_bytes());
        let e=decode_edit(&b).unwrap();
        assert_eq!(e.text,"Caffè — note");
        assert_eq!(next_revision(e,8,0,SESSION,GRANT,7),Ok(1));
        let b=wire(8,1,b"updated");
        assert_eq!(next_revision(decode_edit(&b).unwrap(),8,1,SESSION,GRANT,7),Ok(2));
    }
    #[test] fn stale_edit_and_wrong_object(){
        let b=wire(8,1,b"text");let e=decode_edit(&b).unwrap();
        assert_eq!(next_revision(e,8,2,SESSION,GRANT,7),Err(Error::Conflict));
        assert_eq!(next_revision(e,9,1,SESSION,GRANT,7),Err(Error::Denied));
    }
    #[test] fn wrong_principal_operation_and_revocation(){
        let b=wire(8,1,b"text");let e=decode_edit(&b).unwrap();
        for (s,g,a) in [(Session{principal:2,..SESSION},GRANT,7),(SESSION,Grant{operation:Operation::Read,..GRANT},7),(SESSION,GRANT,8),(SESSION,Grant{resource:"other",..GRANT},7)]{
            assert_eq!(next_revision(e,8,1,s,g,a),Err(Error::Denied));
        }
    }
    #[test] fn malformed_input_and_limits(){
        for b in [wire(0,0,b""),wire(8,0,&[255]),wire(8,0,&[b'x';MAX_TEXT+1]),Vec::new()]{
            assert_eq!(decode_edit(&b),Err(Error::Malformed));
        }
        let b=wire(8,u64::MAX,b"");
        assert_eq!(next_revision(decode_edit(&b).unwrap(),8,u64::MAX,SESSION,GRANT,7),Err(Error::Exhausted));
    }
}
