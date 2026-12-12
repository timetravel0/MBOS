//! Kernel graphics/input device primitives. Layout lives in the fixed Ring-3 client.
use crate::{input, out};
use core::arch::asm;
const W: usize = 640;
const H: usize = 480;
static mut BANK: u16 = 0xffff;
fn reg(index: u16, value: u16) {
    unsafe {
        asm!("out dx, ax",in("dx")0x1ceu16,in("ax")index,options(nomem,nostack,preserves_flags));
        asm!("out dx, ax",in("dx")0x1cfu16,in("ax")value,options(nomem,nostack,preserves_flags));
    }
}
fn get(index: u16) -> u16 {
    unsafe {
        asm!("out dx, ax",in("dx")0x1ceu16,in("ax")index,options(nomem,nostack,preserves_flags));
        let v: u16;
        asm!("in ax, dx",in("dx")0x1cfu16,out("ax")v,options(nomem,nostack,preserves_flags));
        v
    }
}
pub fn init() -> bool {
    if !(0xb0c0..=0xb0c5).contains(&get(0)) {
        return false;
    }
    reg(4, 0);
    reg(1, W as u16);
    reg(2, H as u16);
    reg(3, 8);
    reg(4, 1);
    if get(1) != W as u16 || get(2) != H as u16 || get(3) != 8 {
        return false;
    }
    let palette = [
        [5, 8, 13],
        [10, 15, 23],
        [16, 23, 33],
        [55, 58, 62],
        [22, 44, 62],
        [15, 50, 39],
        [57, 38, 13],
        [55, 20, 20],
    ];
    unsafe {
        out(0x3c8, 0);
        for rgb in palette {
            for c in rgb {
                out(0x3c9, c);
            }
        }
    }
    mouse_init()
}
fn span(mut offset: usize, mut len: usize, color: u8) {
    while len > 0 {
        let bank = (offset >> 16) as u16;
        let within = offset & 0xffff;
        let count = len.min(65536 - within);
        unsafe {
            if core::ptr::addr_of!(BANK).read() != bank {
                reg(5, bank);
                core::ptr::addr_of_mut!(BANK).write(bank);
            }
            for i in 0..count {
                (0xa0000 as *mut u8).add(within + i).write_volatile(color);
            }
        }
        offset += count;
        len -= count;
    }
}
pub fn rect(x: usize, y: usize, w: usize, h: usize, color: u8) -> bool {
    if color > 7 || w == 0 || h == 0 || x >= W || y >= H || w > W - x || h > H - y {
        return false;
    }
    for row in y..y + h {
        span(row * W + x, w, color);
    }
    true
}
fn glyph(c: u8) -> [u8; 7] {
    match c {
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [15, 16, 16, 16, 16, 16, 15],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [15, 16, 16, 23, 17, 17, 15],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [31, 4, 4, 4, 4, 4, 31],
        b'J' => [7, 2, 2, 2, 18, 18, 12],
        b'K' => [17, 18, 20, 24, 20, 18, 17],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 21, 19, 17, 17, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'Q' => [14, 17, 17, 17, 21, 18, 13],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 27, 17],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'+' => [0, 4, 4, 31, 4, 4, 0],
        b':' => [0, 4, 4, 0, 4, 4, 0],
        b'/' => [1, 1, 2, 4, 8, 16, 16],
        b'[' => [14, 8, 8, 8, 8, 8, 14],
        b']' => [14, 2, 2, 2, 2, 2, 14],
        b'>' => [16, 8, 4, 2, 4, 8, 16],
        _ => [0; 7],
    }
}
pub fn text(x: usize, y: usize, bytes: &[u8], color: u8) -> bool {
    if color > 7 || x >= W || y > H - 14 || bytes.len() > 64 || bytes.len() * 12 > W - x {
        return false;
    }
    for (i, &c) in bytes.iter().enumerate() {
        let g = glyph(c);
        for (j, bits) in g.iter().enumerate() {
            for k in 0..5 {
                if bits & (1 << (4 - k)) != 0 {
                    let _ = rect(x + i * 12 + k * 2, y + j * 2, 2, 2, color);
                }
            }
        }
    }
    true
}
pub fn number(x: usize, y: usize, mut v: u64, color: u8) -> bool {
    let mut b = [b'0'; 20];
    let mut i = b.len();
    loop {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    text(x, y, &b[i..], color)
}

// One fixed desktop session. Two independent movable windows (model and
// projection/history inspector), focus and close/minimize in trusted UI state.
// Window positions are transient, not model facts.
#[derive(Clone, Copy)]
pub struct Window {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub visible: bool,
}
static mut WINDOWS: [Window; 2] = [
    Window {
        x: 12,
        y: 66,
        w: 172,
        h: 354,
        visible: true,
    },
    Window {
        x: 198,
        y: 66,
        w: 430,
        h: 354,
        visible: true,
    },
];
static mut FOCUS: usize = 1;
static mut VIEW: u64 = 0;
static mut EDITING: bool = false;
static mut MOUSE_X: i32 = 320;
static mut MOUSE_Y: i32 = 240;
static mut BUTTON: bool = false;
static mut DRAG: Option<(usize, i32, i32, bool)> = None;
static mut RESTORE: [Option<Window>; 2] = [None, None];
static mut PACKET: [u8; 3] = [0; 3];
static mut PACKET_N: usize = 0;
static mut SAVED: [u8; 144] = [0; 144];
static mut CURSOR: bool = false;
const WIDTHS: [i32; 2] = [172, 430];
const HEIGHTS: [i32; 2] = [354, 354];
fn ibf() -> bool {
    for _ in 0..100000 {
        if unsafe { input(0x64) } & 2 == 0 {
            return true;
        }
    }
    false
}
fn obf() -> bool {
    for _ in 0..100000 {
        if unsafe { input(0x64) } & 1 != 0 {
            return true;
        }
    }
    false
}
fn command(c: u8) -> bool {
    if !ibf() {
        return false;
    }
    unsafe {
        out(0x64, c);
    }
    true
}
fn data(c: u8) -> bool {
    if !ibf() {
        return false;
    }
    unsafe {
        out(0x60, c);
    }
    true
}
fn aux(c: u8) -> bool {
    if !command(0xd4) || !data(c) {
        return false;
    }
    for _ in 0..100000 {
        let s = unsafe { input(0x64) };
        if s & 1 != 0 {
            let b = unsafe { input(0x60) };
            if s & 0x20 != 0 {
                return b == 0xfa;
            }
        }
    }
    false
}
fn mouse_init() -> bool {
    // Disable keyboard and auxiliary IRQs (polling only); enable both clocks.
    if !command(0xad) || !command(0xa7) {
        return false;
    }
    for _ in 0..64 {
        if unsafe { input(0x64) } & 1 == 0 {
            break;
        }
        unsafe {
            let _ = input(0x60);
        }
    }
    if !command(0xa8) || !command(0x20) || !obf() {
        return false;
    }
    let config = unsafe { input(0x60) };
    if !command(0x60) || !data(config & !0x23) {
        return false;
    }
    if !aux(0xf6) || !aux(0xf4) || !command(0xae) {
        return false;
    }
    crate::line(format_args!("MBOS PS2 MOUSE READY"));
    true
}
fn pixel(x: usize, y: usize) -> u8 {
    let offset = y * W + x;
    let bank = (offset >> 16) as u16;
    unsafe {
        if core::ptr::addr_of!(BANK).read() != bank {
            reg(5, bank);
            core::ptr::addr_of_mut!(BANK).write(bank);
        }
        (0xa0000 as *const u8).add(offset & 65535).read_volatile()
    }
}
pub fn hide_cursor() {
    unsafe {
        if !core::ptr::addr_of!(CURSOR).read() {
            return;
        }
        let x = core::ptr::addr_of!(MOUSE_X).read() as usize;
        let y = core::ptr::addr_of!(MOUSE_Y).read() as usize;
        let saved = core::ptr::addr_of!(SAVED).cast::<u8>();
        for j in 0..12 {
            for i in 0..12 {
                if x + i < W && y + j < H {
                    span((y + j) * W + x + i, 1, saved.add(j * 12 + i).read());
                }
            }
        }
        core::ptr::addr_of_mut!(CURSOR).write(false);
    }
}
pub fn show_cursor() {
    hide_cursor();
    unsafe {
        let x = core::ptr::addr_of!(MOUSE_X).read() as usize;
        let y = core::ptr::addr_of!(MOUSE_Y).read() as usize;
        let saved = core::ptr::addr_of_mut!(SAVED).cast::<u8>();
        for j in 0..12 {
            for i in 0..12 {
                if x + i < W && y + j < H {
                    saved.add(j * 12 + i).write(pixel(x + i, y + j));
                    if i <= j / 2 {
                        span(
                            (y + j) * W + x + i,
                            1,
                            if i == 0 || i == j / 2 || j == 11 {
                                0
                            } else {
                                3
                            },
                        );
                    }
                }
            }
        }
        core::ptr::addr_of_mut!(CURSOR).write(true);
    }
}
pub fn window(n: usize) -> u64 {
    if n > 1 {
        return u64::MAX;
    }
    unsafe {
        let a = core::ptr::addr_of!(WINDOWS).cast::<Window>().add(n).read();
        u64::from(a.x)
            | (u64::from(a.y) << 10)
            | (u64::from(a.visible) << 20)
            | (u64::from(core::ptr::addr_of!(FOCUS).read() == n) << 21)
            | (u64::from(a.w) << 22)
            | (u64::from(a.h) << 32)
    }
}
pub fn focus() -> u64 {
    unsafe { core::ptr::addr_of!(FOCUS).read() as u64 }
}
pub fn view(v: u64) {
    if v < 4 {
        unsafe {
            core::ptr::addr_of_mut!(VIEW).write(v);
            if v != 0 {
                core::ptr::addr_of_mut!(EDITING).write(false);
            }
        }
    }
}
pub fn editing() -> bool {
    unsafe { core::ptr::addr_of!(EDITING).read() }
}
pub fn stop_edit() {
    unsafe {
        core::ptr::addr_of_mut!(EDITING).write(false);
    }
}
fn mouse_packet(a: u8, b: u8, c: u8) -> Option<u64> {
    hide_cursor();
    unsafe {
        let x = core::ptr::addr_of!(MOUSE_X).read();
        let y = core::ptr::addr_of!(MOUSE_Y).read();
        let dx = if a & 0x40 != 0 {
            0
        } else {
            i32::from(b) - if a & 0x10 != 0 { 256 } else { 0 }
        };
        let dy = if a & 0x80 != 0 {
            0
        } else {
            i32::from(c) - if a & 0x20 != 0 { 256 } else { 0 }
        };
        let x = (x + dx).clamp(0, 639);
        let y = (y - dy).clamp(0, 479);
        core::ptr::addr_of_mut!(MOUSE_X).write(x);
        core::ptr::addr_of_mut!(MOUSE_Y).write(y);
        let down = a & 1 != 0;
        let was = core::ptr::addr_of!(BUTTON).read();
        core::ptr::addr_of_mut!(BUTTON).write(down);
        let windows = core::ptr::addr_of_mut!(WINDOWS).cast::<Window>();
        if !down {
            core::ptr::addr_of_mut!(DRAG).write(None);
        }
        if down {
            if let Some((n, ox, oy, resize)) = core::ptr::addr_of!(DRAG).read() {
                let mut w = windows.add(n).read();
                if resize {
                    w.w = (x - i32::from(w.x) + ox).clamp(WIDTHS[n], 640 - i32::from(w.x)) as u16;
                    w.h = (y - i32::from(w.y) + oy).clamp(HEIGHTS[n], 454 - i32::from(w.y)) as u16;
                } else {
                    w.x = (x - ox).clamp(0, 640 - i32::from(w.w)) as u16;
                    w.y = (y - oy).clamp(52, 454 - i32::from(w.h)) as u16;
                }
                windows.add(n).write(w);
                if resize {
                    crate::line(format_args!(
                        "MBOS WINDOW RESIZE id={n} w={} h={}",
                        w.w, w.h
                    ));
                } else {
                    crate::line(format_args!("MBOS WINDOW MOVE id={n} x={} y={}", w.x, w.y));
                }
                return Some(9);
            }
        }
        if down && !was {
            core::ptr::addr_of_mut!(EDITING).write(false);
            // Desktop taskbar buttons restore minimized windows.
            if y >= 454 {
                let n = if x < 170 {
                    0
                } else if x < 350 {
                    1
                } else {
                    show_cursor();
                    return None;
                };
                let mut w = windows.add(n).read();
                w.visible = true;
                windows.add(n).write(w);
                core::ptr::addr_of_mut!(FOCUS).write(n);
                crate::line(format_args!("MBOS WINDOW RESTORE id={n}"));
                return Some(9);
            }
            let top = core::ptr::addr_of!(FOCUS).read();
            for n in [top, 1 - top] {
                let mut w = windows.add(n).read();
                let rx = x - i32::from(w.x);
                let ry = y - i32::from(w.y);
                if !w.visible || rx < 0 || ry < 0 || rx >= i32::from(w.w) || ry >= i32::from(w.h) {
                    continue;
                }
                core::ptr::addr_of_mut!(FOCUS).write(n);
                let restore = core::ptr::addr_of_mut!(RESTORE)
                    .cast::<Option<Window>>()
                    .add(n);
                if ry < 24 {
                    if rx >= i32::from(w.w) - 24 {
                        w.visible = false;
                        windows.add(n).write(w);
                        crate::line(format_args!("MBOS WINDOW CLOSE id={n}"));
                    } else if rx >= i32::from(w.w) - 48 {
                        if let Some(old) = restore.read() {
                            windows.add(n).write(old);
                            restore.write(None);
                            crate::line(format_args!("MBOS WINDOW UNMAXIMIZE id={n}"));
                        } else {
                            restore.write(Some(w));
                            windows.add(n).write(Window {
                                x: 0,
                                y: 52,
                                w: 640,
                                h: 402,
                                visible: true,
                            });
                            crate::line(format_args!("MBOS WINDOW MAXIMIZE id={n}"));
                        }
                    } else if restore.read().is_none() {
                        core::ptr::addr_of_mut!(DRAG).write(Some((n, rx, ry, false)));
                    }
                    return Some(9);
                }
                if restore.read().is_none()
                    && rx >= i32::from(w.w) - 12
                    && ry >= i32::from(w.h) - 12
                {
                    core::ptr::addr_of_mut!(DRAG).write(Some((
                        n,
                        i32::from(w.w) - rx,
                        i32::from(w.h) - ry,
                        true,
                    )));
                    return Some(9);
                }
                if n == 0 {
                    for (i, row) in [42, 76, 110, 144].iter().enumerate() {
                        if ry >= *row && ry < *row + 28 {
                            let mut other = windows.add(1).read();
                            other.visible = true;
                            windows.add(1).write(other);
                            core::ptr::addr_of_mut!(FOCUS).write(1);
                            crate::line(format_args!("MBOS MOUSE VIEW {i}"));
                            return Some(10 + i as u64);
                        }
                    }
                } else if core::ptr::addr_of!(VIEW).read() == 0
                    && ry >= 230
                    && ry < 256
                    && rx >= 180
                    && rx < 414
                {
                    core::ptr::addr_of_mut!(EDITING).write(true);
                    return Some(14);
                } else if core::ptr::addr_of!(VIEW).read() == 3 && ry >= 316 && ry < 342 {
                    if (10..65).contains(&rx) {
                        return Some(2);
                    }
                    if (70..125).contains(&rx) {
                        return Some(1);
                    }
                } else if core::ptr::addr_of!(VIEW).read() == 0 && ry >= 316 && ry < 342 {
                    // Button positions are the client ABI. Hit testing is against
                    // actual focused visible geometry, not a user-provided action.
                    for (start, end, event) in [
                        (10, 65, 2),
                        (70, 125, 1),
                        (130, 245, 3),
                        (250, 345, 4),
                        (350, 420, 5),
                    ] {
                        if rx >= start && rx < end {
                            crate::line(format_args!("MBOS MOUSE ACTION {event}"));
                            return Some(event);
                        }
                    }
                }
                return Some(9);
            }
        }
    }
    show_cursor();
    None
}
// Keyboard and PS/2 mouse share the polling queue. Cursor motion is handled
// locally; meaningful window actions are returned to the fixed Ring-3 client.
pub fn key() -> u64 {
    show_cursor();
    loop {
        let status = unsafe { input(0x64) };
        if status & 1 == 0 {
            core::hint::spin_loop();
            continue;
        }
        let code = unsafe { input(0x60) };
        if status & 0x20 != 0 {
            unsafe {
                let n = core::ptr::addr_of!(PACKET_N).read();
                if n == 0 && code & 8 == 0 {
                    continue;
                }
                let p = core::ptr::addr_of_mut!(PACKET).cast::<u8>();
                p.add(n).write(code);
                if n < 2 {
                    core::ptr::addr_of_mut!(PACKET_N).write(n + 1);
                    continue;
                }
                core::ptr::addr_of_mut!(PACKET_N).write(0);
                if let Some(event) = mouse_packet(p.read(), p.add(1).read(), p.add(2).read()) {
                    return event;
                }
            }
            continue;
        }
        if code & 0x80 != 0 {
            continue;
        }
        if editing() {
            let event = match code {
                0x02..=0x0a => 30 + u64::from(code - 1),
                0x0b => 30,
                0x0e => 40,
                0x1c => 41,
                0x01 => 5,
                _ => continue,
            };
            hide_cursor();
            return event;
        }
        let event = match code {
            0x0d | 0x4e => 1,
            0x0c | 0x4a => 2,
            0x19 => 3,
            0x1c => 4,
            0x01 => 5,
            0x10 => 6,
            0x0f => 7,
            0x23 => 8,
            _ => continue,
        };
        hide_cursor();
        return event;
    }
}
