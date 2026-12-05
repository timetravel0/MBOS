//! Fixed append-only budget journal. CRC is accidental-corruption detection,
//! not authentication. Malformed nonempty records fail closed.
use crate::disk;
const MAGIC:&[u8;8]=b"MBOSN001";
const MAX:u64=64;
#[derive(Clone,Copy)]
pub struct State{pub revision:u64,pub value:u64,pub initial:u64}
fn crc(b:&[u8])->u32{
    let mut c=!0u32;
    for &x in b{c^=u32::from(x);for _ in 0..8{c=(c>>1)^(0xedb88320&0u32.wrapping_sub(c&1));}}
    !c
}
fn num(b:&[u8],i:usize)->u64{u64::from_le_bytes(b[i..i+8].try_into().unwrap())}
fn encode(s:State,actor:u64)->[u8;512]{
    let mut b=[0u8;512];b[..8].copy_from_slice(MAGIC);
    for (i,n) in [(8,s.revision),(16,s.value),(24,s.initial),(32,actor)]{b[i..i+8].copy_from_slice(&n.to_le_bytes());}
    let c=crc(&b[..508]);b[508..].copy_from_slice(&c.to_le_bytes());b
}
fn persist(slot:u32,state:State,actor:u64)->Result<(),()>{
    if disk::read(slot)?.iter().any(|&x|x!=0){return Err(());}
    let b=encode(state,actor);disk::write(slot,&b)?;
    if disk::read(slot)?!=b{return Err(());}
    Ok(())
}
pub fn recover()->Result<State,()>{
    let mut state=State{revision:0,value:0,initial:0};let mut gap=false;
    for i in 0..MAX{
        let b=disk::read(i as u32)?;
        if b.iter().all(|&x|x==0){gap=true;continue;}
        if gap||&b[..8]!=MAGIC||crc(&b[..508])!=u32::from_le_bytes(b[508..].try_into().unwrap()){return Err(());}
        let next=State{revision:num(&b,8),value:num(&b,16),initial:num(&b,24)};
        let actor_ok=if state.revision==0{next.initial==50000&&next.value==50000&&num(&b,32)==0}else{next.initial==state.initial&&num(&b,32)==1&&crate::metamodel::writable(1,1,next.value)};
        if next.revision!=state.revision+1||!actor_ok||b[40..508].iter().any(|&x|x!=0){return Err(());}
        state=next;
    }
    if state.revision==0{
        state=State{revision:1,value:50000,initial:50000};
        persist(0,state,0)?;
    }
    Ok(state)
}
pub fn append(s:State,expected:u64,value:u64,actor:u64)->Result<State,()>{
    if expected!=s.revision||s.revision>=MAX||actor!=1||!crate::metamodel::writable(1,actor as u32,value){return Err(());}
    let next=State{revision:s.revision+1,value,initial:s.initial};
    persist(s.revision as u32,next,actor)?;
    Ok(next)
}

pub fn historical(state:State,revision:u64)->Result<u64,()>{
    if revision==0||revision>state.revision{return Err(());}
    let b=disk::read((revision-1) as u32)?;
    if &b[..8]!=MAGIC||num(&b,8)!=revision||num(&b,24)!=state.initial||crc(&b[..508])!=u32::from_le_bytes(b[508..].try_into().unwrap()){return Err(());}
    Ok(num(&b,16))
}
