//! Fixed ring-3 probe, not a general process manager.
use crate::{halt, line, out};
use core::{
    arch::{asm, global_asm},
    ptr::{addr_of, addr_of_mut, write_unaligned},
};
global_asm!(concat!(
    include_str!("user.S"),
    include_str!("ui_toolkit.S"),
    include_str!("desktop.S"),
    include_str!("report_app.S")
));
extern "C" {
    static mut gdt: u64;
    static user_forbidden: u8;
    static user_after_fault: u8;
    static user_b: u8;
    static user_other_stack: u8;
    static user_b_after_fault: u8;
    static mut user_stack_pt: u64;
    #[cfg(feature = "workspace")]
    static mut user_code_pt: u64;
    #[cfg(feature = "workspace")]
    static report_entry: u8;
    #[cfg(not(feature = "workspace"))]
    fn enter_user() -> !;
    #[cfg(feature = "workspace")]
    fn enter_workspace() -> !;
    fn syscall_entry();
    #[cfg(feature = "workspace")]
    fn timer_entry();
    fn page_fault_entry();
    fn general_fault_entry();
}
#[repr(align(16))]
struct Aligned<const N: usize>([u8; N]);
static mut TSS: Aligned<104> = Aligned([0; 104]);
static mut TRAP_STACK: Aligned<16384> = Aligned([0; 16384]);
#[repr(C, packed)]
struct Idtr {
    limit: u16,
    base: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Gate {
    low: u16,
    selector: u16,
    ist: u8,
    flags: u8,
    mid: u16,
    high: u32,
    zero: u32,
}
const EMPTY: Gate = Gate {
    low: 0,
    selector: 0,
    ist: 0,
    flags: 0,
    mid: 0,
    high: 0,
    zero: 0,
};
static mut IDT: [Gate; 256] = [EMPTY; 256];
static mut STATE: crate::journal::State = crate::journal::State {
    revision: 0,
    value: 0,
    initial: 0,
};
static mut FAULT: bool = false;
#[cfg(feature = "workspace")]
static mut DRAFT: u64 = 0;
#[cfg(feature = "workspace")]
static mut PREVIEW: Option<(u64, u64)> = None;
#[cfg(feature = "workspace")]
static mut STATUS: u64 = 0;
#[cfg(feature = "workspace")]
static mut PENDING_KEY: Option<u64> = None;

static mut TASK: u32 = 1;
static mut GENERATION: u64 = 1;
static mut MAILBOX: Option<u64> = None;
static mut SECOND_FAULT: bool = false;
fn allowed(task: u32, handle: u64, op: u64, generation: u64) -> bool {
    use crate::capability::{permits, Grant, Operation, Request};
    let (owner, resource, right, epoch) = match (handle, op) {
        (1, 1) => (1, crate::metamodel::OBJECTS[0].name, Operation::Read, 1),
        (1, 2) => (1, crate::metamodel::OBJECTS[0].name, Operation::Write, 1),
        (2, 4) => (1, "mailbox", Operation::Write, 1),
        (3, 1) => (2, crate::metamodel::OBJECTS[1].name, Operation::Read, 2),
        (4, 5) => (2, "mailbox", Operation::Read, 2),
        _ => return false,
    };
    permits(
        Grant {
            principal: owner,
            resource,
            operation: right,
            generation: epoch,
        },
        Request {
            principal: task,
            resource,
            operation: right,
            generation,
        },
        generation,
    )
}
fn gate(handler: usize, flags: u8) -> Gate {
    Gate {
        low: handler as u16,
        selector: 8,
        ist: 0,
        flags,
        mid: (handler >> 16) as u16,
        high: (handler >> 32) as u32,
        zero: 0,
    }
}
pub fn run() -> ! {
    let state = crate::journal::recover().expect("journal recovery failed");
    crate::metamodel::verify(state).expect("metamodel validation failed");
    line(format_args!(
        "MBOS JOURNAL RECOVERED revision={} budget={} pinned={}",
        state.revision, state.value, state.initial
    ));
    unsafe {
        addr_of_mut!(STATE).write(state);
        let t = addr_of_mut!(TSS.0).cast::<u8>();
        let stack = addr_of_mut!(TRAP_STACK.0) as u64 + 16384;
        write_unaligned(t.add(4).cast::<u64>(), stack);
        write_unaligned(t.add(102).cast::<u16>(), 104);
        let base = t as u64;
        let descriptor =
            103u64 | ((base & 0xffffff) << 16) | (0x89u64 << 40) | (((base >> 24) & 0xff) << 56);
        let gp = addr_of_mut!(gdt);
        gp.add(5).write(descriptor);
        gp.add(6).write(base >> 32);
        asm!("ltr ax",in("ax")0x28u16,options(nostack,preserves_flags));
        let idt = addr_of_mut!(IDT).cast::<Gate>();
        idt.add(13)
            .write(gate(general_fault_entry as *const () as usize, 0x8e));
        idt.add(14)
            .write(gate(page_fault_entry as *const () as usize, 0x8e));
        idt.add(128)
            .write(gate(syscall_entry as *const () as usize, 0xee));
        #[cfg(feature = "workspace")]
        {
            idt.add(32)
                .write(gate(timer_entry as *const () as usize, 0x8e));
            timer_init();
        }
        let ptr = Idtr {
            limit: (core::mem::size_of::<[Gate; 256]>() - 1) as u16,
            base: idt as u64,
        };
        asm!("lidt [{}]",in(reg)&ptr,options(readonly,nostack,preserves_flags));
        core::ptr::write_bytes(0x400000 as *mut u8, 0, 4096);
        #[cfg(feature = "workspace")]
        {
            if !crate::workspace::init() {
                line(format_args!("MBOS VBE INIT FAILED"));
                out(0xf4, 0x11);
                halt();
            }
            addr_of_mut!(DRAFT).write(state.value);
            enter_workspace()
        }
        #[cfg(not(feature = "workspace"))]
        enter_user()
    }
}
#[no_mangle]
extern "C" fn rust_syscall(op: u64, handle: u64, arg: u64, frame: *mut u64) -> u64 {
    unsafe {
        if frame.add(1).read() & 3 != 3 {
            halt();
        }
        let task = addr_of!(TASK).read();
        let generation = addr_of!(GENERATION).read();
        let state = addr_of!(STATE).read();
        #[cfg(feature = "workspace")]
        if op == 31 && task == 2 {
            return addr_of!(SLICES).read();
        }
        #[cfg(feature = "workspace")]
        if (28..=30).contains(&op) {
            return switch_app(task, op, arg, frame, state);
        }
        #[cfg(feature = "workspace")]
        if (16..=27).contains(&op) {
            return workspace_call(task, handle, op, arg, state, generation);
        }
        // In the workspace profile, old test-only mutation/switch calls are denied.
        #[cfg(feature = "workspace")]
        if matches!(op, 2..=6) {
            return u64::MAX;
        }
        match op {
            #[cfg(not(feature = "workspace"))]
            32 if allowed(task, handle, 2, generation) && arg >> 44 == 0 => {
                let id = (arg >> 30) & 63;
                let kind = (arg >> 36) & 3;
                let previous = (arg >> 38) & 63;
                match crate::journal::put_extra(
                    state,
                    id,
                    kind,
                    previous,
                    arg & 0x3fffffff,
                    u64::from(task),
                ) {
                    Ok(next) => {
                        addr_of_mut!(STATE).write(next);
                        next.revision
                    }
                    Err(()) => u64::MAX,
                }
            }
            #[cfg(not(feature = "workspace"))]
            33 if task == 1 && allowed(task, handle, 1, generation) => {
                match crate::journal::get_extra(state, arg) {
                    Ok(Some((rev, kind, value))) => value | (kind << 30) | (rev << 32),
                    _ => u64::MAX,
                }
            }
            1 if allowed(task, handle, op, generation) => {
                crate::metamodel::resolve(state, if handle == 3 { 2 } else { 1 })
                    .unwrap_or(u64::MAX)
            }
            2 if allowed(task, handle, op, generation) && state.revision == 1 && arg == 60000 => {
                match crate::journal::append(state, 1, arg, task as u64) {
                    Ok(next) => {
                        addr_of_mut!(STATE).write(next);
                        line(format_args!(
                            "MBOS JOURNAL COMMITTED revision={}",
                            next.revision
                        ));
                        0
                    }
                    Err(()) => {
                        line(format_args!("MBOS JOURNAL WRITE FAILED"));
                        out(0xf4, 0x11);
                        halt()
                    }
                }
            }
            4 if allowed(task, handle, op, generation) && addr_of!(MAILBOX).read().is_none() => {
                addr_of_mut!(MAILBOX).write(Some(arg));
                0
            }
            5 if allowed(task, handle, op, generation) => {
                let value = addr_of!(MAILBOX).read();
                addr_of_mut!(MAILBOX).write(None);
                value.unwrap_or(u64::MAX)
            }
            3 if task == 1
                && addr_of!(FAULT).read()
                && state.revision == 5
                && state.value == 60000 =>
            {
                addr_of_mut!(user_stack_pt).write_volatile(0x8000000000401007);
                asm!("invlpg [{}]",in(reg)0x400000usize,options(nostack,preserves_flags));
                core::ptr::write_bytes(0x400000 as *mut u8, 0, 4096);
                addr_of_mut!(TASK).write(2);
                addr_of_mut!(GENERATION).write(2);
                frame.write(addr_of!(user_b) as u64);
                frame.add(2).write(2);
                frame.add(3).write(0x401000);
                line(format_args!("MBOS RING3 MODEL SYSCALL PASS"));
                u64::MAX - 1
            }
            6 if task == 2
                && addr_of!(SECOND_FAULT).read()
                && addr_of!(MAILBOX).read().is_none()
                && state.value == 60000 =>
            {
                line(format_args!("MBOS HANDLE + MAILBOX + PRIVATE STACK PASS"));
                line(format_args!(
                    "LIVE budget={} PINNED contract={} revision={}",
                    state.value, state.initial, state.revision
                ));
                out(0xf4, 0x10);
                halt()
            }
            255 => {
                line(format_args!("MBOS USER PROBE FAIL task={task}"));
                halt()
            }
            _ => u64::MAX,
        }
    }
}
#[no_mangle]
extern "C" fn rust_page_fault(frame: *mut u64, address: u64) {
    unsafe {
        let error = frame.read();
        let rip = frame.add(1).read();
        let cs = frame.add(2).read();
        if cs & 3 == 3
            && addr_of!(TASK).read() == 1
            && error & 7 == 5
            && address == 0x100000
            && rip == addr_of!(user_forbidden) as u64
            && !addr_of!(FAULT).read()
        {
            addr_of_mut!(FAULT).write(true);
            frame.add(1).write(addr_of!(user_after_fault) as u64);
            line(format_args!("MBOS SUPERVISOR MEMORY DENIED"));
            return;
        }
        if cs & 3 == 3
            && addr_of!(TASK).read() == 2
            && error & 7 == 4
            && address == 0x401000
            && rip == addr_of!(user_other_stack) as u64
            && !addr_of!(SECOND_FAULT).read()
        {
            addr_of_mut!(SECOND_FAULT).write(true);
            frame.add(1).write(addr_of!(user_b_after_fault) as u64);
            line(format_args!("MBOS UNMAPPED STACK DENIED"));
            return;
        }
        line(format_args!(
            "UNEXPECTED PAGE FAULT addr={address:x} error={error:x} rip={rip:x}"
        ));
        halt();
    }
}
#[no_mangle]
extern "C" fn rust_bad_fault() -> ! {
    line(format_args!("MBOS GENERAL PROTECTION FAULT"));
    halt()
}

#[cfg(feature = "workspace")]
fn workspace_call(
    task: u32,
    handle: u64,
    op: u64,
    arg: u64,
    state: crate::journal::State,
    generation: u64,
) -> u64 {
    if task != 1 || !allowed(task, 1, 1, generation) {
        return u64::MAX;
    }
    unsafe {
        if op == 17 {
            let event = crate::workspace::key();
            addr_of_mut!(PENDING_KEY).write(Some(event));
            return event;
        }
        if op == 19 {
            return match arg {
                0 => crate::metamodel::resolve(state, 1).unwrap_or(u64::MAX),
                1 => crate::metamodel::resolve(state, 3).unwrap_or(u64::MAX),
                2 => state.revision,
                3 => addr_of!(DRAFT).read(),
                4 => u64::from(addr_of!(PREVIEW).read().is_some()),
                5 => addr_of!(STATUS).read(),
                6 => u64::from(crate::workspace::editing()),
                _ => u64::MAX,
            };
        }
        if op == 20 {
            if arg >> 43 != 0 {
                return u64::MAX;
            }
            let ok = crate::workspace::rect(
                (arg & 1023) as usize,
                ((arg >> 10) & 1023) as usize,
                ((arg >> 20) & 1023) as usize,
                ((arg >> 30) & 1023) as usize,
                ((arg >> 40) & 7) as u8,
            );
            return if ok { 0 } else { u64::MAX };
        }
        if op == 21 || op == 22 {
            if handle >> 23 != 0 {
                return u64::MAX;
            }
            let x = (handle & 1023) as usize;
            let y = ((handle >> 10) & 1023) as usize;
            let color = ((handle >> 20) & 7) as u8;
            let ok = if op == 22 {
                crate::workspace::number(x, y, arg, color)
            } else {
                if !(0x200000..0x202000).contains(&arg) {
                    return u64::MAX;
                }
                let limit = (0x202000 - arg).min(65) as usize;
                let b = core::slice::from_raw_parts(arg as *const u8, limit);
                let Some(n) = b.iter().position(|&v| v == 0) else {
                    return u64::MAX;
                };
                crate::workspace::text(x, y, &b[..n], color)
            };
            return if ok { 0 } else { u64::MAX };
        }
        if op == 24 {
            return crate::workspace::window(arg as usize);
        }
        if op == 25 {
            return crate::workspace::focus();
        }
        if op == 26 {
            crate::workspace::hide_cursor();
            crate::workspace::view(arg);
            return 0;
        }
        if op == 27 {
            crate::workspace::show_cursor();
            return 0;
        }
        if op == 23 {
            return crate::journal::historical(state, arg).unwrap_or(u64::MAX);
        }
        if op == 18 {
            if !allowed(task, handle, 2, generation) {
                return u64::MAX;
            }
            if addr_of!(PENDING_KEY).read() != Some(arg) {
                return u64::MAX;
            }
            addr_of_mut!(PENDING_KEY).write(None);
            let draft = addr_of!(DRAFT).read();
            match arg {
                14 => {
                    addr_of_mut!(PREVIEW).write(None);
                    addr_of_mut!(STATUS).write(0);
                    addr_of_mut!(DRAFT).write(0);
                }
                30..=39 => {
                    if !crate::workspace::editing() {
                        return u64::MAX;
                    }
                    let next = draft.saturating_mul(10).saturating_add(arg - 30);
                    if next > 999_999_999 {
                        addr_of_mut!(STATUS).write(2);
                    } else {
                        addr_of_mut!(DRAFT).write(next);
                        addr_of_mut!(STATUS).write(0);
                    }
                    addr_of_mut!(PREVIEW).write(None);
                }
                40 => {
                    if !crate::workspace::editing() {
                        return u64::MAX;
                    }
                    addr_of_mut!(DRAFT).write(draft / 10);
                    addr_of_mut!(PREVIEW).write(None);
                }
                41 => {
                    crate::workspace::stop_edit();
                    line(format_args!("MBOS WORKSPACE DRAFT INPUT {}", draft));
                }
                1 | 2 => {
                    let next = if arg == 1 {
                        draft.saturating_add(1000).min(999_999_000)
                    } else {
                        draft.saturating_sub(1000)
                    };
                    addr_of_mut!(DRAFT).write(next);
                    addr_of_mut!(PREVIEW).write(None);
                    addr_of_mut!(STATUS).write(0);
                }
                3 => {
                    if draft == state.value {
                        addr_of_mut!(STATUS).write(2);
                    } else {
                        addr_of_mut!(PREVIEW).write(Some((state.revision, draft)));
                        addr_of_mut!(STATUS).write(0);
                        line(format_args!(
                            "MBOS WORKSPACE PREVIEW base={} draft={}",
                            state.revision, draft
                        ));
                        line(format_args!(
                            "MBOS IMPACT live_mask={}",
                            crate::metamodel::impact(1)
                        ));
                    }
                }
                4 => {
                    if addr_of!(PREVIEW).read() == Some((state.revision, draft))
                        && draft != state.value
                    {
                        match crate::journal::append(state, state.revision, draft, task as u64) {
                            Ok(next) => {
                                addr_of_mut!(STATE).write(next);
                                addr_of_mut!(PREVIEW).write(None);
                                addr_of_mut!(STATUS).write(1);
                                line(format_args!(
                                    "MBOS WORKSPACE COMMITTED revision={} live={} pinned={}",
                                    next.revision, next.value, next.initial
                                ));
                            }
                            Err(()) => {
                                line(format_args!("MBOS WORKSPACE JOURNAL FAILURE"));
                                out(0xf4, 0x11);
                                halt()
                            }
                        }
                    } else {
                        addr_of_mut!(STATUS).write(2);
                        line(format_args!("MBOS WORKSPACE COMMIT DENIED"));
                    }
                }
                5 => {
                    crate::workspace::stop_edit();
                    addr_of_mut!(DRAFT).write(state.value);
                    addr_of_mut!(PREVIEW).write(None);
                    addr_of_mut!(STATUS).write(3);
                }
                6 => {
                    line(format_args!("MBOS WORKSPACE EXIT"));
                    out(0xf4, 0x10);
                    halt()
                }
                _ => return u64::MAX,
            }
        }
        let current = addr_of!(STATE).read();
        if op == 16 {
            line(format_args!(
                "MBOS WORKSPACE READY revision={} live={} pinned={}",
                current.revision, current.value, current.initial
            ));
        }
        0
    }
}

// Full integer register frame: 15 GPRs + 5 IRET words.
#[cfg(feature = "workspace")]
static mut CONTEXTS: [[u64; 20]; 2] = [[0; 20]; 2];
#[cfg(feature = "workspace")]
static mut REPORT_ACTIVE: bool = false;
#[cfg(feature = "workspace")]
static mut SLICES: u64 = 0;
#[cfg(feature = "workspace")]
unsafe fn timer_init() {
    // Remap legacy PIC, mask every hardware IRQ. Only IRQ0 is used.
    for (port, value) in [
        (0x20, 0x11),
        (0xa0, 0x11),
        (0x21, 0x20),
        (0xa1, 0x28),
        (0x21, 4),
        (0xa1, 2),
        (0x21, 1),
        (0xa1, 1),
        (0x21, 0xff),
        (0xa1, 0xff),
    ] {
        out(port, value);
    }
}
#[cfg(feature = "workspace")]
unsafe fn timer_arm() {
    // PIT channel 0 mode 0, approximately 10 ms. Worker RFLAGS.IF=1.
    out(0x43, 0x30);
    out(0x40, 0x9c);
    out(0x40, 0x2e);
    out(0x21, 0xfe);
}
#[cfg(feature = "workspace")]
unsafe fn swap_context(task: u32, frame: *mut u64, start: bool) {
    let saved = frame.sub(15).cast::<[u64; 20]>();
    let contexts = addr_of_mut!(CONTEXTS).cast::<[u64; 20]>();
    contexts.add((task - 1) as usize).write(saved.read());
    if start {
        let mut initial = [0; 20];
        initial[15..].copy_from_slice(&[
            addr_of!(report_entry) as u64,
            0x23,
            0x202,
            0x401000,
            0x1b,
        ]);
        contexts.add(1).write(initial);
    }
    let next = 3 - task;
    let pt = addr_of_mut!(user_code_pt);
    pt.write_volatile(if next == 1 { 0x200005 } else { 0 });
    pt.add(1)
        .write_volatile(if next == 1 { 0x201005 } else { 0 });
    pt.add(2)
        .write_volatile(if next == 2 { 0x202005 } else { 0 });
    addr_of_mut!(user_stack_pt).write_volatile(if next == 1 {
        0x8000000000400007
    } else {
        0x8000000000401007
    });
    for va in [0x200000usize, 0x201000, 0x202000, 0x400000] {
        asm!("invlpg [{}]",in(reg)va,options(nostack,preserves_flags));
    }
    if start {
        core::ptr::write_bytes(0x400000 as *mut u8, 0, 4096);
    }
    addr_of_mut!(TASK).write(next);
    addr_of_mut!(GENERATION).write(u64::from(next));
    addr_of_mut!(PENDING_KEY).write(None);
    saved.write(contexts.add((next - 1) as usize).read());
    if next == 2 {
        timer_arm();
    } else {
        out(0x21, 0xff);
    }
}
#[cfg(feature = "workspace")]
unsafe fn switch_app(
    task: u32,
    op: u64,
    arg: u64,
    frame: *mut u64,
    state: crate::journal::State,
) -> u64 {
    let active = addr_of!(REPORT_ACTIVE).read();
    let start = task == 1 && op == 28 && !active;
    let resume = task == 1 && op == 30 && active;
    let yield_report = task == 2 && op == 30 && active;
    let exit = task == 2 && op == 29 && active && arg == state.value;
    if !(start || resume || yield_report || exit) {
        return u64::MAX;
    }
    // The suspended syscall eventually returns zero.
    frame.sub(15).write(0);
    if start {
        addr_of_mut!(REPORT_ACTIVE).write(true);
        addr_of_mut!(SLICES).write(0);
        line(format_args!("MBOS APP START report principal=2"));
    } else if yield_report {
        line(format_args!("MBOS APP YIELD report"));
    } else if resume {
        line(format_args!("MBOS APP RESUME report"));
    }
    swap_context(task, frame, start);
    if exit {
        addr_of_mut!(REPORT_ACTIVE).write(false);
        addr_of_mut!(CONTEXTS)
            .cast::<[u64; 20]>()
            .add(1)
            .write([0; 20]);
        line(format_args!(
            "MBOS APP EXIT report live={} write_denied",
            arg
        ));
        // Desktop resume syscall returns 1 on completion.
        frame.sub(15).write(1);
    }
    u64::MAX - 2
}
#[no_mangle]
extern "C" fn rust_timer(frame: *mut u64) {
    unsafe {
        out(0x20, 0x20);
        #[cfg(feature = "workspace")]
        {
            if frame.add(1).read() & 3 != 3
                || addr_of!(TASK).read() != 2
                || !addr_of!(REPORT_ACTIVE).read()
            {
                halt();
            }
            let n = addr_of!(SLICES).read() + 1;
            addr_of_mut!(SLICES).write(n);
            swap_context(2, frame, false);
            line(format_args!("MBOS APP PREEMPT report slice={n}"));
            if n >= 16 {
                addr_of_mut!(REPORT_ACTIVE).write(false);
                addr_of_mut!(CONTEXTS)
                    .cast::<[u64; 20]>()
                    .add(1)
                    .write([0; 20]);
                frame.sub(15).write(1);
                line(format_args!("MBOS APP BUDGET EXHAUSTED"));
            }
        }
        #[cfg(not(feature = "workspace"))]
        {
            let _ = frame;
            halt();
        }
    }
}
