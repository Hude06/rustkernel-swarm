//! Global descriptor table and task state segment.
//!
//! Layout (selectors): 0x08 kernel code, 0x10 kernel data, 0x18 user data, 0x20 user code,
//! 0x28 TSS (two slots). User data sits right below user code so `sysret` can load both from
//! one STAR value: with STAR[63:48] = 0x10 | 3, SS = 0x18 | 3 and CS = 0x20 | 3.
//!
//! The TSS gives the CPU a ring-0 stack (`rsp0`) for every ring 3 to ring 0 transition, and
//! a separate stack (IST 1) for double faults, so a kernel stack overflow still reports.

use core::arch::asm;
use core::mem::size_of;

pub const KERNEL_CS: u16 = 0x08;
pub const KERNEL_DS: u16 = 0x10;
// User selectors: used once user mode exists (syscall/sysret, the first iretq to ring 3).
#[allow(dead_code)]
pub const USER_DS: u16 = 0x18 | 3;
#[allow(dead_code)]
pub const USER_CS: u16 = 0x20 | 3;
pub const TSS_SEL: u16 = 0x28;

/// IST slot for the double-fault handler (1-based, as the IDT encodes it).
pub const IST_DOUBLE_FAULT: u8 = 1;

/// 64 KiB: syscalls run on the ring-0 stack too (see arch/syscall.rs), and
/// path walks, BTreeMap updates and formatting nest deeper than 16 KiB allows.
const STACK_SIZE: usize = 64 * 1024;

#[repr(C, align(16))]
struct Stack([u8; STACK_SIZE]);

/// Ring-0 stack for entries from ring 3 (TSS.rsp0). Per-task kernel stacks replace it later.
static mut RING0_STACK: Stack = Stack([0; STACK_SIZE]);
/// Stack the CPU switches to for a double fault (TSS.ist[0]).
static mut DOUBLE_FAULT_STACK: Stack = Stack([0; STACK_SIZE]);

/// The 64-bit TSS (Intel SDM vol. 3, 8.7). Fields after the first are 4-byte aligned only.
#[repr(C, packed(4))]
struct Tss {
    _reserved0: u32,
    rsp: [u64; 3],
    _reserved1: u64,
    ist: [u64; 7],
    _reserved2: u64,
    _reserved3: u16,
    iomap_base: u16,
}

const _: () = assert!(size_of::<Tss>() == 104);

static mut TSS: Tss = Tss {
    _reserved0: 0,
    rsp: [0; 3],
    _reserved1: 0,
    ist: [0; 7],
    _reserved2: 0,
    _reserved3: 0,
    // No I/O permission bitmap: the base points past the end of the segment.
    iomap_base: size_of::<Tss>() as u16,
};

/// Code and data descriptors: present, S=1. Code segments are 64-bit (L set,
/// D/B clear); data segments set D/B. G is set for both.
const fn segment(dpl: u64, code: bool) -> u64 {
    let ty = if code { 0b1010 } else { 0b0010 }; // execute/read, or read/write
    // flags nibble (bits 52-55): AVL, L, D/B, G. A 64-bit code segment sets L
    // (bit 53) and clears D/B (bit 54); a data segment sets D/B. G is always set.
    let flags = if code { 0b1010 } else { 0b1100 };
    0xffff | (1 << 47) | (dpl << 45) | (1 << 44) | (ty << 40) | (0xf << 48) | (flags << 52)
}

static mut GDT: [u64; 7] = [
    0,
    segment(0, true),  // 0x08 kernel code (64-bit)
    segment(0, false), // 0x10 kernel data
    segment(3, false), // 0x18 user data
    segment(3, true),  // 0x20 user code (64-bit: L set)
    0,                 // 0x28 TSS, low half (filled in by init)
    0,                 //      TSS, high half
];

#[repr(C, packed)]
struct DescriptorPointer {
    limit: u16,
    base: u64,
}

fn stack_top(s: *const Stack) -> u64 {
    s as u64 + STACK_SIZE as u64
}

/// Top of the ring-0 stack (TSS.rsp0): where `syscall_entry` switches to,
/// since `syscall`, unlike an interrupt from ring 3, does not load RSP.
pub fn ring0_stack_top() -> u64 {
    stack_top(&raw const RING0_STACK)
}

/// The two GDT slots of a 64-bit available-TSS descriptor.
fn tss_descriptor(base: u64, limit: u64) -> [u64; 2] {
    let low = (limit & 0xffff)
        | ((base & 0xff_ffff) << 16)
        | (0x89 << 40) // present, DPL 0, type 9 (available 64-bit TSS)
        | (((limit >> 16) & 0xf) << 48)
        | (((base >> 24) & 0xff) << 56);
    [low, base >> 32]
}

pub(super) fn init() {
    // SAFETY: runs once on the boot CPU before interrupts are enabled, so nothing else
    // touches TSS or GDT; the CPU reads them through the pointers loaded below, which stay
    // valid because they are statics.
    unsafe {
        let tss = &raw mut TSS;
        (*tss).rsp[0] = stack_top(&raw const RING0_STACK);
        (*tss).ist[IST_DOUBLE_FAULT as usize - 1] = stack_top(&raw const DOUBLE_FAULT_STACK);

        let gdt = &raw mut GDT;
        let [lo, hi] = tss_descriptor(tss as u64, size_of::<Tss>() as u64 - 1);
        (*gdt)[TSS_SEL as usize / 8] = lo;
        (*gdt)[TSS_SEL as usize / 8 + 1] = hi;

        let ptr = DescriptorPointer { limit: (size_of::<[u64; 7]>() - 1) as u16, base: gdt as u64 };
        asm!("lgdt [{}]", in(reg) &ptr, options(readonly, nostack, preserves_flags));
        // Reload CS with a far return to the next instruction, then the data segments.
        asm!(
            "push {cs}",
            "lea {tmp}, [rip + 2f]",
            "push {tmp}",
            "retfq",
            "2:",
            cs = in(reg) KERNEL_CS as u64,
            tmp = lateout(reg) _,
            options(preserves_flags),
        );
        asm!(
            "mov ds, {0:x}",
            "mov es, {0:x}",
            "mov ss, {0:x}",
            in(reg) KERNEL_DS,
            options(nostack, preserves_flags),
        );
        asm!("ltr {0:x}", in(reg) TSS_SEL, options(nostack, preserves_flags));
    }
}

/// The task register (selector of the loaded TSS).
pub fn task_register() -> u16 {
    let tr: u16;
    // SAFETY: `str` only reads the task register.
    unsafe { asm!("str {0:x}", out(reg) tr, options(nomem, nostack, preserves_flags)) };
    tr
}

/// The current code segment selector.
pub fn code_segment() -> u16 {
    let cs: u16;
    // SAFETY: reading CS has no side effects.
    unsafe { asm!("mov {0:x}, cs", out(reg) cs, options(nomem, nostack, preserves_flags)) };
    cs
}


/// Set TSS.rsp0, the stack the CPU switches to on an interrupt or exception
/// from ring 3 (the running task's kernel stack top).
pub fn set_rsp0(top: u64) {
    // SAFETY: single CPU, interrupts off in the kernel; the CPU reads rsp0 only
    // on a ring 3 -> ring 0 transition, which cannot happen during this store.
    unsafe {
        let tss = &raw mut TSS;
        core::ptr::write_unaligned(&raw mut (*tss).rsp[0], top);
    }
}
