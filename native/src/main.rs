#![no_std]
#![no_main]

use core::{arch::{asm,global_asm},fmt::{self,Write},panic::PanicInfo};
global_asm!(include_str!("boot.S"));
#[path="../../src/capability.rs"]
mod capability;
mod model;
use capability::{Grant,Operation,Request,permits};

struct Serial;
impl Serial{
    fn init(){
        unsafe{out(0x3f9,0);out(0x3fb,0x80);out(0x3f8,3);out(0x3f9,0);out(0x3fb,3);out(0x3fa,0xc7);out(0x3fc,3);}
    }
    fn byte(b:u8){
        // Bounded polling. No interrupts or concurrent producers in this prototype.
        for _ in 0..100_000{if unsafe{input(0x3fd)}&0x20!=0{unsafe{out(0x3f8,b)};return;}}
    }
}
impl Write for Serial{
    fn write_str(&mut self,s:&str)->fmt::Result{for b in s.bytes(){if b==b'\n'{Self::byte(b'\r');}Self::byte(b);}Ok(())}
}
unsafe fn out(port:u16,v:u8){asm!("out dx, al",in("dx")port,in("al")v,options(nomem,nostack,preserves_flags))}
unsafe fn input(port:u16)->u8{let v:u8;asm!("in al, dx",in("dx")port,out("al")v,options(nomem,nostack,preserves_flags));v}
fn line(args:fmt::Arguments<'_>){let _=Serial.write_fmt(args);let _=Serial.write_str("\n");}
fn halt()->!{loop{unsafe{asm!("cli; hlt",options(nomem,nostack));}}}
#[panic_handler]
fn panic(_: &PanicInfo<'_>)->!{line(format_args!("MBOS NATIVE PANIC"));halt()}
#[no_mangle]
extern "C" fn rust_main()->!{
    Serial::init();
    line(format_args!("MBOS NATIVE BOOT OK"));
    let grant=Grant{principal:42,resource:"budget",operation:Operation::Write,generation:1};
    let request=Request{principal:42,resource:"budget",operation:Operation::Write,generation:1};
    let mut m=model::Budget::new(50_000);
    assert!(!m.update(grant,Request{principal:43,..request},1,1,99_000));
    assert!(m.update(grant,request,1,1,60_000));
    assert!(!m.update(grant,request,2,2,99_000));
    assert!(!m.update(grant,request,1,1,99_000));
    // Exercise shared capability operations, not just write.
    assert!(!permits(grant,Request{operation:Operation::Read,..request},1));
    assert!(!permits(grant,Request{operation:Operation::Propose,..request},1));
    line(format_args!("LIVE budget={} PINNED contract={} revision={}",m.live(),m.pinned(),m.revision()));
    line(format_args!("MBOS NATIVE MODEL DEMO PASS"));
    line(format_args!("NOTE: RAM-only model, simulated principals, no user mode"));
    // QEMU debug exit for repeatable automated acceptance; otherwise halt.
    unsafe{out(0xf4,0x10);}
    halt()
}
