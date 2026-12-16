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

global_asm!(
    r#"
    .section .text
    .irp n, 0,1,2,3,4,5,6,7,9,15,16,18,19,20,22,23,24,25,26,27,28,31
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
    .irp n, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    .quad isr_stub_\n
    .endr
    "#,
    handler = sym exception,
);

extern "C" {
    /// Entry stubs for vectors 0-31, in vector order.
    static isr_stubs: [u64; 32];
    /// Entry stubs for vectors 32-47 (the PIC IRQs), in vector order.
    static irq_stubs: [u64; 16];
}

global_asm!(
    r#"
    .section .text
    .irp n, 32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47
irq_stub_\n:
    push 0
    push \n
    jmp irq_common
    .endr

irq_common:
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
    .global irq_stubs
irq_stubs:
    .irp n, 32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47
    .quad irq_stub_\n
    .endr
    "#,
    handler = sym irq,
);

global_asm!(
    r#"
    .section .text
    .irp n, 128,129
lapic_stub_\n:
    push 0
    push \n
    jmp lapic_common
    .endr

lapic_common:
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
    .global lapic_stubs
lapic_stubs:
    .irp n, 128,129
    .quad lapic_stub_\n
    .endr
    "#,
    handler = sym lapic_irq,
);

extern "C" {
    /// Entry stubs for vectors 128-129 (LAPIC timer, reschedule IPI).
    static lapic_stubs: [u64; 2];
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
        let irqs = &raw const irq_stubs;
        for v in 0..32 {
            let ist = if v as u64 == DOUBLE_FAULT { IST_DOUBLE_FAULT } else { 0 };
            // int3 may be used from user space (debuggers), as on Linux.
            let dpl = if v as u64 == BREAKPOINT { 3 } else { 0 };
            (*idt)[v] = Gate::new((*stubs)[v], ist, dpl);
        }
        for v in 32..48 {
            (*idt)[v] = Gate::new((*irqs)[v - 32], 0, 0);
        }
        // LAPIC timer (128) and reschedule IPI (129).
        let lapics = &raw const lapic_stubs;
        (*idt)[128] = Gate::new((*lapics)[0], 0, 0);
        (*idt)[129] = Gate::new((*lapics)[1], 0, 0);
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

extern "C" fn exception(f: &mut Frame) {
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

/// The PIC IRQ handler: end the interrupt and run the scheduler tick. Only
/// IRQ0 (the PIT) is unmasked, so every IRQ is a timer tick on the boot CPU.
extern "C" fn irq(f: &mut Frame) {
    super::timer::eoi();
    super::smp::pit_tick();
    // QEMU pushes CS/SS = 0x33/0x2b (the two TSS GDT slots) into the ring-3
    // interrupt frame on the first interrupt after a fresh entry into user
    // mode, and `iretq` to a zero descriptor #GPs. Normalize a user frame to
    // the real user segments (same fix the page-fault path applies).
    if f.cs & 3 == 3 {
        f.cs = USER_CS as u64;
        f.ss = USER_DS as u64;
    } else {
        // A timer IRQ that lands while the interrupted context is in kernel
        // mode can carry the TSS slot pair (cs=8/ss=0x18) in its frame;
        // `iretq` to that mix #GPs. Force the real kernel pair.
        f.cs = KERNEL_CS as u64;
        f.ss = KERNEL_DS as u64;
    }
    if crate::task::current_pid() == 0 {
        return; // no task yet (boot self-tests)
    }
    crate::task::timer_tick(0);
    if f.cs & 3 == 3 {
        crate::signal::deliver::deliver_isr(f);
    }
}

/// The LAPIC vectors: 128 is this CPU's timer tick, 129 a reschedule IPI.
/// Both normalize a ring-3 frame the way the PIC handler does.
extern "C" fn lapic_irq(f: &mut Frame) {
    if f.cs & 3 == 3 {
        f.cs = USER_CS as u64;
        f.ss = USER_DS as u64;
    } else {
        f.cs = KERNEL_CS as u64;
        f.ss = KERNEL_DS as u64;
    }
    match f.vector {
        128 => super::smp::timer_irq(),
        _ => super::smp::ipi_irq(),
    }
    if f.cs & 3 == 3 && f.vector == 128 {
        crate::signal::deliver::deliver_isr(f);
    }
}
