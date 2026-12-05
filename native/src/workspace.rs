//! Kernel graphics/input device primitives. Layout lives in the fixed Ring-3 client.
use crate::{input,out};
use core::arch::asm;
const W:usize=640;
const H:usize=480;
static mut BANK:u16=0xffff;
fn reg(index:u16,value:u16){unsafe{
    asm!("out dx, ax",in("dx")0x1ceu16,in("ax")index,options(nomem,nostack,preserves_flags));
    asm!("out dx, ax",in("dx")0x1cfu16,in("ax")value,options(nomem,nostack,preserves_flags));
}}
fn get(index:u16)->u16{unsafe{
    asm!("out dx, ax",in("dx")0x1ceu16,in("ax")index,options(nomem,nostack,preserves_flags));
    let v:u16;asm!("in ax, dx",in("dx")0x1cfu16,out("ax")v,options(nomem,nostack,preserves_flags));v
}}
pub fn init()->bool{
    if !(0xb0c0..=0xb0c5).contains(&get(0)){return false;}
    reg(4,0);reg(1,W as u16);reg(2,H as u16);reg(3,8);reg(4,1);
    if get(1)!=W as u16||get(2)!=H as u16||get(3)!=8{return false;}
    let palette=[[5,8,13],[10,15,23],[16,23,33],[43,52,63],[22,44,62],[15,50,39],[57,38,13],[55,20,20]];
    unsafe{out(0x3c8,0);for rgb in palette{for c in rgb{out(0x3c9,c);}}}
    true
}
fn span(mut offset:usize,mut len:usize,color:u8){
    while len>0{
        let bank=(offset>>16) as u16;
        let within=offset&0xffff;
        let count=len.min(65536-within);
        unsafe{
            if core::ptr::addr_of!(BANK).read()!=bank{
                reg(5,bank);core::ptr::addr_of_mut!(BANK).write(bank);
            }
            for i in 0..count{(0xa0000 as *mut u8).add(within+i).write_volatile(color);}
        }
        offset+=count;len-=count;
    }
}
pub fn rect(x:usize,y:usize,w:usize,h:usize,color:u8)->bool{
    if color>7||w==0||h==0||x>=W||y>=H||w>W-x||h>H-y{return false;}
    for row in y..y+h{span(row*W+x,w,color);}
    true
}
fn glyph(c:u8)->[u8;7]{
    match c{
        b'0'=>[14,17,19,21,25,17,14],
        b'1'=>[4,12,4,4,4,4,14],
        b'2'=>[14,17,1,2,4,8,31],
        b'3'=>[30,1,1,14,1,1,30],
        b'4'=>[2,6,10,18,31,2,2],
        b'5'=>[31,16,16,30,1,1,30],
        b'6'=>[14,16,16,30,17,17,14],
        b'7'=>[31,1,2,4,8,8,8],
        b'8'=>[14,17,17,14,17,17,14],
        b'9'=>[14,17,17,15,1,1,14],
        b'A'=>[14,17,17,31,17,17,17],
        b'B'=>[30,17,17,30,17,17,30],
        b'C'=>[15,16,16,16,16,16,15],
        b'D'=>[30,17,17,17,17,17,30],
        b'E'=>[31,16,16,30,16,16,31],
        b'F'=>[31,16,16,30,16,16,16],
        b'G'=>[15,16,16,23,17,17,15],
        b'H'=>[17,17,17,31,17,17,17],
        b'I'=>[31,4,4,4,4,4,31],
        b'J'=>[7,2,2,2,18,18,12],
        b'K'=>[17,18,20,24,20,18,17],
        b'L'=>[16,16,16,16,16,16,31],
        b'M'=>[17,27,21,21,17,17,17],
        b'N'=>[17,25,21,19,17,17,17],
        b'O'=>[14,17,17,17,17,17,14],
        b'P'=>[30,17,17,30,16,16,16],
        b'Q'=>[14,17,17,17,21,18,13],
        b'R'=>[30,17,17,30,20,18,17],
        b'S'=>[15,16,16,14,1,1,30],
        b'T'=>[31,4,4,4,4,4,4],
        b'U'=>[17,17,17,17,17,17,14],
        b'V'=>[17,17,17,17,17,10,4],
        b'W'=>[17,17,17,21,21,27,17],
        b'X'=>[17,17,10,4,10,17,17],
        b'Y'=>[17,17,10,4,4,4,4],
        b'Z'=>[31,1,2,4,8,16,31],
        b'-'=>[0,0,0,31,0,0,0],
        b'+'=>[0,4,4,31,4,4,0],
        b':'=>[0,4,4,0,4,4,0],
        b'/'=>[1,1,2,4,8,16,16],
        b'['=>[14,8,8,8,8,8,14],
        b']'=>[14,2,2,2,2,2,14],
        b'>'=>[16,8,4,2,4,8,16],
        _=>[0;7]
    }
}
pub fn text(x:usize,y:usize,bytes:&[u8],color:u8)->bool{
    if color>7||x>=W||y>H-14||bytes.len()>64||bytes.len()*12>W-x{return false;}
    for (i,&c) in bytes.iter().enumerate(){
        let g=glyph(c);
        for (j,bits) in g.iter().enumerate(){
            for k in 0..5{if bits&(1<<(4-k))!=0{let _=rect(x+i*12+k*2,y+j*2,2,2,color);}}
        }
    }
    true
}
pub fn number(x:usize,y:usize,mut v:u64,color:u8)->bool{
    let mut b=[b'0';20];let mut i=b.len();
    loop{i-=1;b[i]=b'0'+(v%10) as u8;v/=10;if v==0{break;}}
    text(x,y,&b[i..],color)
}
// PS/2 translated set-1 scancodes. No IRQ delivery; fixed single-task profile.
pub fn key()->u64{
    loop{
        let status=unsafe{input(0x64)};
        if status&1==0{core::hint::spin_loop();continue;}
        let code=unsafe{input(0x60)};
        if status&0x20!=0||code&0x80!=0{continue;}
        match code{0x0d|0x4e=>return 1,0x0c|0x4a=>return 2,0x19=>return 3,0x1c=>return 4,0x01=>return 5,0x10=>return 6,0x0f=>return 7,0x23=>return 8,_=>{}}
    }
}
