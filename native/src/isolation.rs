//! Fixed ring-3 probe, not a general process manager.
use core::{arch::{asm,global_asm},ptr::{addr_of,addr_of_mut,write_unaligned}};
use crate::{line,halt,out};
global_asm!(include_str!("user.S"));
extern "C"{
    static mut gdt:u64;
    static user_forbidden:u8;
    static user_after_fault:u8;
    fn enter_user()->!;
    fn syscall_entry();
    fn page_fault_entry();
    fn general_fault_entry();
}
#[repr(align(16))]
struct Aligned<const N:usize>([u8;N]);
static mut TSS:Aligned<104>=Aligned([0;104]);
static mut TRAP_STACK:Aligned<16384>=Aligned([0;16384]);
#[repr(C,packed)]
struct Idtr{limit:u16,base:u64}
#[repr(C)]
#[derive(Clone,Copy)]
struct Gate{low:u16,selector:u16,ist:u8,flags:u8,mid:u16,high:u32,zero:u32}
const EMPTY:Gate=Gate{low:0,selector:0,ist:0,flags:0,mid:0,high:0,zero:0};
static mut IDT:[Gate;256]=[EMPTY;256];
static mut VALUE:u64=50000;
static mut FAULT:bool=false;
static mut UPDATED:bool=false;
fn gate(handler:usize,flags:u8)->Gate{
    Gate{low:handler as u16,selector:8,ist:0,flags,mid:(handler>>16) as u16,high:(handler>>32) as u32,zero:0}
}
pub fn run()->!{
    unsafe{
        let t=addr_of_mut!(TSS.0).cast::<u8>();
        let stack=addr_of_mut!(TRAP_STACK.0) as u64+16384;
        write_unaligned(t.add(4).cast::<u64>(),stack);
        write_unaligned(t.add(102).cast::<u16>(),104);
        let base=t as u64;
        let descriptor=103u64|((base&0xffffff)<<16)|(0x89u64<<40)|(((base>>24)&0xff)<<56);
        let gp=addr_of_mut!(gdt);
        gp.add(5).write(descriptor);gp.add(6).write(base>>32);
        asm!("ltr ax",in("ax")0x28u16,options(nostack,preserves_flags));
        let idt=addr_of_mut!(IDT).cast::<Gate>();
        idt.add(13).write(gate(general_fault_entry as *const () as usize,0x8e));
        idt.add(14).write(gate(page_fault_entry as *const () as usize,0x8e));
        idt.add(128).write(gate(syscall_entry as *const () as usize,0xee));
        let ptr=Idtr{limit:(core::mem::size_of::<[Gate;256]>()-1) as u16,base:idt as u64};
        asm!("lidt [{}]",in(reg)&ptr,options(readonly,nostack,preserves_flags));
        enter_user()
    }
}
#[no_mangle]
extern "C" fn rust_syscall(op:u64,arg:u64,frame:*const u64)->u64{
    unsafe{
        if frame.add(1).read()&3!=3{halt();}
        match op{
            1=>addr_of!(VALUE).read(),
            2 if !addr_of!(UPDATED).read()&&arg==60000=>{
                addr_of_mut!(VALUE).write(arg);addr_of_mut!(UPDATED).write(true);0
            }
            3 if addr_of!(FAULT).read()&&addr_of!(UPDATED).read()=>{
                line(format_args!("MBOS RING3 MODEL SYSCALL PASS"));
                out(0xf4,0x10);halt()
            }
            255=>{line(format_args!("MBOS USER PROBE FAIL"));halt()}
            _=>u64::MAX
        }
    }
}
#[no_mangle]
extern "C" fn rust_page_fault(frame:*mut u64,address:u64){
    unsafe{
        let error=frame.read();
        let rip=frame.add(1).read();
        let cs=frame.add(2).read();
        if cs&3!=3||error&7!=5||address!=0x100000||rip!=addr_of!(user_forbidden) as u64||addr_of!(FAULT).read(){
            line(format_args!("UNEXPECTED PAGE FAULT addr={address:x} error={error:x}"));halt();
        }
        addr_of_mut!(FAULT).write(true);
        frame.add(1).write(addr_of!(user_after_fault) as u64);
        line(format_args!("MBOS SUPERVISOR MEMORY DENIED"));
    }
}
#[no_mangle]
extern "C" fn rust_bad_fault()->!{line(format_args!("MBOS GENERAL PROTECTION FAULT"));halt()}
