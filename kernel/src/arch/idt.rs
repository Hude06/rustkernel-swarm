//! Interrupt descriptor table and CPU exception handlers (vectors 0-31).
//!
//! Each vector has a small assembly stub that pushes a uniform frame (a zero error code for
//! vectors where the CPU pushes none, then the vector number) and jumps to `isr_common`,
//! which saves the general registers and calls `exception` with a pointer to the frame.
//! `exception` prints the vector, error code, RIP and CR2 on the serial console and halts.
//! The only exception that returns is a `#BP` raised by `breakpoint_round_trip`.

use core::arch::{asm, global_asm};
use core::mem::size_of;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::gdt::{IST_DOUBLE_FAULT, KERNEL_CS, KERNEL_DS, USER_CS, USER_DS};

pub const BREAKPOINT: u64 = 3;
pub const DOUBLE_FAULT: u64 = 8;
/// The 8259 IRQ0 line, mapped to vector 32 (the PIT timer).
pub const TIMER: u64 = 32;

global_asm!(
    r#"
    .section .text
    .irp n, 0,1,2,3,4,5,6,7,9,15,16,18,19,20,22,23,24,25,26,27,28,31,32
isr_stub_\n:
    push 0
    push \n
    jmp isr_common
    .endr

    /* the CPU pushes an error code for these */
    .irp n, 8,10,11,12,13,14,17,21,29,30
isr_stub_\n:
    push \n
    jmp isr_common
    .endr

isr_common:
    push rax
    push rcx
    push rdx
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rdi, rsp
    cld
    call {handler}
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rax
    add rsp, 16
    iretq

    .section .rodata
    .p2align 3
    .global isr_stubs
isr_stubs:
    .irp n, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32
    .quad isr_stub_\n
    .endr
    "#,
    handler = sym exception,
);

extern "C" {
    /// Entry stubs for vectors 0-31, in vector order.
    static isr_stubs: [u64; 33];
}

/// What `isr_common` leaves on the stack: saved registers (last pushed first), the stub's
/// vector and error code, then the CPU's interrupt frame.
#[repr(C)]
pub struct Frame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub rbp: u64,
    pub rbx: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rax: u64,
    pub vector: u64,
    pub error: u64,
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

// 15 registers + vector + error + 5-word CPU frame: 22 words, so the stack stays 16-byte
// aligned at the `call` (the CPU aligns RSP before pushing its frame).
const _: () = assert!(size_of::<Frame>() == 22 * 8);

#[derive(Clone, Copy)]
#[repr(C)]
struct Gate {
    offset_low: u16,
    selector: u16,
    ist: u8,
    attributes: u8,
    offset_mid: u16,
    offset_high: u32,
    _reserved: u32,
}

const EMPTY: Gate = Gate { offset_low: 0, selector: 0, ist: 0, attributes: 0, offset_mid: 0, offset_high: 0, _reserved: 0 };

/// Present, 64-bit interrupt gate (interrupts stay off in the handler).
const INTERRUPT_GATE: u8 = 0x8e;

impl Gate {
    fn new(handler: u64, ist: u8, dpl: u8) -> Gate {
        Gate {
            offset_low: handler as u16,
            selector: KERNEL_CS,
            ist,
            attributes: INTERRUPT_GATE | (dpl << 5),
            offset_mid: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            _reserved: 0,
        }
    }
}

static mut IDT: [Gate; 256] = [EMPTY; 256];

#[repr(C, packed)]
struct DescriptorPointer {
    limit: u16,
    base: u64,
}

pub(super) fn init() {
    // SAFETY: runs once on the boot CPU with interrupts off; IDT is a static, so the
    // pointer given to `lidt` stays valid.
    unsafe {
        let idt = &raw mut IDT;
        let stubs = &raw const isr_stubs;
        for v in 0..33 {
            let ist = if v as u64 == DOUBLE_FAULT { IST_DOUBLE_FAULT } else { 0 };
            // int3 may be used from user space (debuggers), as on Linux.
            let dpl = if v as u64 == BREAKPOINT { 3 } else { 0 };
            (*idt)[v] = Gate::new((*stubs)[v], ist, dpl);
        }
        let ptr = DescriptorPointer { limit: (size_of::<[Gate; 256]>() - 1) as u16, base: idt as u64 };
        asm!("lidt [{}]", in(reg) &ptr, options(readonly, nostack, preserves_flags));

    }
}

/// Set while `breakpoint_round_trip` expects its `int3`.
static EXPECT_BREAKPOINT: AtomicBool = AtomicBool::new(false);
static BREAKPOINTS: AtomicU32 = AtomicU32::new(0);

/// Raise `int3` once and return how many breakpoints the handler saw and returned from.
pub fn breakpoint_round_trip() -> u32 {
    BREAKPOINTS.store(0, Ordering::SeqCst);
    EXPECT_BREAKPOINT.store(true, Ordering::SeqCst);
    // SAFETY: the IDT is loaded and the #BP handler returns while EXPECT_BREAKPOINT is set.
    unsafe { asm!("int3", options(nomem, nostack)) };
    EXPECT_BREAKPOINT.store(false, Ordering::SeqCst);
    BREAKPOINTS.load(Ordering::SeqCst)
}

fn name(vector: u64) -> &'static str {
    match vector {
        0 => "#DE divide error",
        1 => "#DB debug",
        2 => "NMI",
        3 => "#BP breakpoint",
        4 => "#OF overflow",
        5 => "#BR bound range",
        6 => "#UD invalid opcode",
        7 => "#NM device not available",
        8 => "#DF double fault",
        10 => "#TS invalid TSS",
        11 => "#NP segment not present",
        12 => "#SS stack fault",
        13 => "#GP general protection",
        14 => "#PF page fault",
        16 => "#MF x87 floating point",
        17 => "#AC alignment check",
        18 => "#MC machine check",
        19 => "#XM SIMD floating point",
        20 => "#VE virtualization",
        21 => "#CP control protection",
        28 => "#HV hypervisor injection",
        29 => "#VC VMM communication",
        30 => "#SX security",
        _ => "reserved",
    }
}

fn cr2() -> u64 {
    let v: u64;
    // SAFETY: reading CR2 has no side effects (we run in ring 0).
    unsafe { asm!("mov {}, cr2", out(reg) v, options(nomem, nostack, preserves_flags)) };
    v
}

/// The PIT timer interrupt: acknowledge the 8259, count every task's
/// ITIMER_REAL/alarm down, and deliver a ready signal when the interrupted
/// context was user mode.
fn timer_irq(f: &mut Frame) {
    // SAFETY: writing the 8259's end-of-interrupt bit; we are in the handler.
    unsafe { asm!("out 0x20, al", in("al") 0x20u8, options(nomem, nostack, preserves_flags)) };
    if crate::task::current_pid() == 0 {
        return; // no task yet (boot self-tests)
    }
    // Normalize the frame's segments before iretq. For a ring-3 interrupt the
    // CPU may push the TSS GDT slots (0x33/0x2b) instead of the real user
    // segments. Observed on the pause(2) syscall (which re-enables IF and
    // yields): the timer can fire mid stack-switch and the CPU pushes
    // data-segment values (CS=0x10/SS=0x18); `iretq` to a data-segment CS
    // #GPs. Force the correct pair for the interrupted privilege level.
    if f.cs & 3 == 3 {
        f.cs = USER_CS as u64;
        f.ss = USER_DS as u64;
    } else {
        f.cs = KERNEL_CS as u64;
        f.ss = KERNEL_DS as u64;
    }
    crate::task::tick_timers();
    if f.cs & 3 == 3 {
        crate::signal::deliver::deliver_isr(f);
    }
}

/// Program the PIT (channel 0, rate generator, ~1000 Hz) and unmask IRQ0.
/// Call once after the IDT is loaded.
pub fn timer_init() {
    // SAFETY: programming the 8259 mask and the PIT; interrupts are off here.
    unsafe {
        asm!("out 0x43, al", in("al") 0x36u8, options(nomem, nostack, preserves_flags)); // ch0, lo/hi, mode 3, binary
        asm!("out 0x40, al", in("al") 169u8, options(nomem, nostack, preserves_flags)); // 1193 low  (1193182/1000)
        asm!("out 0x40, al", in("al") 4u8, options(nomem, nostack, preserves_flags)); //   1193 high
        // Explicit ICW sequence: master base 0x20, slave base 0x28, 8086 mode.
        asm!("out 0x20, al", in("al") 0x11u8, options(nomem, nostack, preserves_flags));
        asm!("out 0x21, al", in("al") 0x20u8, options(nomem, nostack, preserves_flags));
        asm!("out 0x21, al", in("al") 0x04u8, options(nomem, nostack, preserves_flags));
        asm!("out 0x21, al", in("al") 0x01u8, options(nomem, nostack, preserves_flags));
        asm!("out 0xa1, al", in("al") 0x11u8, options(nomem, nostack, preserves_flags));
        asm!("out 0xa1, al", in("al") 0x28u8, options(nomem, nostack, preserves_flags));
        asm!("out 0xa1, al", in("al") 0x02u8, options(nomem, nostack, preserves_flags));
        asm!("out 0xa1, al", in("al") 0x01u8, options(nomem, nostack, preserves_flags));
        asm!("out 0x21, al", in("al") 0xfeu8, options(nomem, nostack, preserves_flags)); // unmask IRQ0 only
        asm!("out 0xa1, al", in("al") 0xffu8, options(nomem, nostack, preserves_flags));
        // Enable maskable interrupts so the PIT (IRQ0) actually fires; without
        // this the alarm/itimer SIGALRM never arrives and pause() hangs.
        asm!("sti", options(nomem, nostack, preserves_flags));
    }
}

extern "C" fn exception(f: &mut Frame) {
    if f.vector == TIMER {
        timer_irq(f);
        return;
    }
    if f.vector == BREAKPOINT && EXPECT_BREAKPOINT.load(Ordering::SeqCst) {
        BREAKPOINTS.fetch_add(1, Ordering::SeqCst);
        return; // RIP already points past the int3
    }
    // Demand paging: a fault inside a VMA fills the page and retries.
    if f.vector == 14 && crate::mm::vma::handle_page_fault(cr2() as usize, f.error) {
        // The CPU pushes the ring-3 interrupt frame with CS/SS = 0x33/0x2b --
        // the two TSS GDT slots -- on the first fault after a fresh entry into
        // user mode, and `iretq` to a zero descriptor #GPs. Normalize the frame
        // to the real user segments so the retry returns cleanly.
        if f.cs & 3 == 3 {
            f.cs = USER_CS as u64;
            f.ss = USER_DS as u64;
        }
        return;
    }
    // A fault in user mode kills the task with the matching signal, as Linux
    // does when no handler is installed (SIGSEGV, SIGILL, SIGFPE, SIGBUS).
    if f.cs & 3 == 3 {
        let sig = match f.vector {
            0 | 16 | 19 => 8, // SIGFPE
            6 => 4,           // SIGILL
            17 => 7,          // SIGBUS
            3 | 1 => 5,       // SIGTRAP
            _ => 11,          // SIGSEGV
        };
        crate::task::exit_current(sig);
    }
    // Compact raw report: vec rip cs ss rsp cr2.
    crate::serial::write_bytes(b"EXC ");
    let mut vals = [f.vector, f.rip, f.cs, f.ss, f.rsp, cr2(), f.error];
    for (i, v) in vals.iter().enumerate() {
        if i > 0 {
            crate::serial::write_byte(b' ');
        }
        for shift in (0..64).step_by(4).rev() {
            crate::serial::write_byte(b"0123456789abcdef"[((*v >> shift) & 0xf) as usize]);
        }
    }
    crate::serial::write_byte(b'\n');
    crate::halt();
}
