//! Minimal in-memory model vertical slice. No durable journal or real IPC yet.
use super::capability::{Grant,Request,Operation,permits};
pub struct Budget{initial:u64,current:u64,rev:u64}
impl Budget{
    pub fn new(value:u64)->Self{Self{initial:value,current:value,rev:1}}
    pub fn update(&mut self,grant:Grant<'_>,request:Request<'_>,generation:u64,expected:u64,value:u64)->bool{
        if request.resource!="budget"||request.operation!=Operation::Write||!permits(grant,request,generation)||expected!=self.rev{return false;}
        let Some(next)=self.rev.checked_add(1) else{return false;};
        self.current=value;self.rev=next;true
    }
    pub fn live(&self)->u64{self.current}
    pub fn pinned(&self)->u64{self.initial}
    pub fn revision(&self)->u64{self.rev}
}
