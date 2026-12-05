//! Native VGA text-mode workspace. Only kernel code accesses display and input.
//! Drafts are transient; the journal remains the sole authoritative model.
use crate::{input,out,journal::State};
const BG:u8=0x17;
const BAR:u8=0x1f;
const CARD:u8=0x70;
const ACCENT:u8=0x1b;
const WARN:u8=0x6f;
fn put(x:usize,y:usize,c:u8,color:u8){
    if x<80&&y<25{
        unsafe{(0xb8000 as *mut u16).add(y*80+x).write_volatile(u16::from(c)|(u16::from(color)<<8));}
    }
}
fn text(x:usize,y:usize,s:&str,color:u8){for (i,b) in s.bytes().enumerate(){put(x+i,y,b,color);}}
fn fill(x:usize,y:usize,w:usize,h:usize,color:u8){for j in y..(y+h).min(25){for i in x..(x+w).min(80){put(i,j,b' ',color);}}}
fn number(x:usize,y:usize,mut v:u64,color:u8){
    let mut b=[b'0';20];let mut i=b.len();
    loop{i-=1;b[i]=b'0'+(v%10) as u8;v/=10;if v==0{break;}}
    for (j,&c) in b[i..].iter().enumerate(){put(x+j,y,c,color);}
}
pub fn draw(state:State,draft:u64,preview:Option<(u64,u64)>,status:u64){
    unsafe{out(0x3d4,0x0a);out(0x3d5,0x20);}
    fill(0,0,80,25,BG);fill(0,0,80,2,BAR);
    text(2,0,"MBOS NATIVE   /   MODEL WORKSPACE",BAR);
    text(2,1,"ONE SOURCE OF TRUTH     |     LOCAL OFFLINE SESSION",ACCENT);
    fill(1,3,22,19,CARD);
    text(3,4,"OBJECTS",CARD);text(3,6,"> budget",CARD);
    text(3,8,"  report [LIVE]",CARD);text(3,10,"  contract [PINNED]",CARD);
    text(3,14,"AUTHORITY",CARD);text(3,16," Task 1: READ/WRITE",CARD);
    text(25,3,"BUDGET  /  EUR",ACCENT);
    text(25,5,"Current value:",BG);number(43,5,state.value,BAR);
    text(25,6,"Revision:",BG);number(43,6,state.revision,BAR);
    text(25,8,"RELATIONSHIPS",ACCENT);
    text(25,10,"Report   [LIVE]     EUR",BG);number(51,10,state.value,BAR);
    text(25,11,"Contract [PINNED]   EUR",BG);number(51,11,state.initial,BAR);
    text(25,12,"Pinned revision 1",BG);
    text(25,14,"EDIT / IMPACT PREVIEW",ACCENT);
    text(25,15,"Draft EUR:",BG);number(43,15,draft,BAR);
    if let Some((base,value))=preview{
        fill(24,16,55,5,WARN);
        text(25,16,"REVIEW REQUIRED - no change committed",WARN);
        text(25,17,"Report becomes EUR",WARN);number(46,17,value,WARN);
        text(25,18,"Contract unchanged EUR",WARN);number(51,18,state.initial,WARN);
        text(25,19,"Based on revision",WARN);number(46,19,base,WARN);
    }else{text(25,17,"Press P to review impact before committing.",BG);}
    let message=match status{1=>"COMMITTED - journal flushed and read back",2=>"PREVIEW REQUIRED / STALE / INVALID",3=>"CANCELLED - journal unchanged",_=>"READY"};
    text(2,22,message,ACCENT);
    fill(0,23,80,2,BAR);
    text(1,23,"+/- 1000   P Preview   Enter Commit   Esc Cancel   Q Exit",BAR);
    text(1,24,"Model data is never written directly by the application.",BAR);
}
// PS/2 translated set-1 scancodes. No IRQ delivery; fixed single-task profile.
pub fn key()->u64{
    loop{
        let status=unsafe{input(0x64)};
        if status&1==0{core::hint::spin_loop();continue;}
        let code=unsafe{input(0x60)};
        if status&0x20!=0||code&0x80!=0{continue;}
        match code{0x0d|0x4e=>return 1,0x0c|0x4a=>return 2,0x19=>return 3,0x1c=>return 4,0x01=>return 5,0x10=>return 6,_=>{}}
    }
}
