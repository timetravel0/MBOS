//! Bounded ATA PIO for the dedicated QEMU pc primary IDE disk.
use crate::{input, out};
use core::arch::asm;
const STATUS: u16 = 0x1f7;
fn delay() {
    for _ in 0..4 {
        unsafe {
            let _ = input(0x3f6);
        }
    }
}
fn wait(drq: bool) -> Result<(), ()> {
    for _ in 0..1_000_000 {
        let s = unsafe { input(STATUS) };
        if s == 0 || s == 0xff {
            return Err(());
        }
        if s & 0x80 != 0 {
            continue;
        }
        if s & 0x21 != 0 {
            return Err(());
        }
        if (s & 8 != 0) == drq {
            return Ok(());
        }
    }
    Err(())
}
fn select(lba: u32, command: u8) -> Result<(), ()> {
    if lba >= 2048 {
        return Err(());
    }
    unsafe {
        out(0x1f6, 0xe0 | ((lba >> 24) as u8 & 15));
    }
    delay();
    wait(false)?;
    unsafe {
        out(0x1f2, 1);
        out(0x1f3, lba as u8);
        out(0x1f4, (lba >> 8) as u8);
        out(0x1f5, (lba >> 16) as u8);
        out(STATUS, command);
    }
    delay();
    wait(true)
}
pub fn read(lba: u32) -> Result<[u8; 512], ()> {
    select(lba, 0x20)?;
    let mut b = [0u8; 512];
    for chunk in b.chunks_exact_mut(2) {
        let v: u16;
        unsafe {
            asm!("in ax, dx",in("dx")0x1f0u16,out("ax")v,options(nomem,nostack,preserves_flags));
        }
        chunk.copy_from_slice(&v.to_le_bytes());
    }
    delay();
    wait(false)?;
    Ok(b)
}
pub fn write(lba: u32, b: &[u8; 512]) -> Result<(), ()> {
    select(lba, 0x30)?;
    for chunk in b.chunks_exact(2) {
        let v = u16::from_le_bytes([chunk[0], chunk[1]]);
        unsafe {
            asm!("out dx, ax",in("dx")0x1f0u16,in("ax")v,options(nomem,nostack,preserves_flags));
        }
    }
    delay();
    wait(false)?;
    unsafe {
        out(STATUS, 0xe7);
    }
    delay();
    wait(false)
}
