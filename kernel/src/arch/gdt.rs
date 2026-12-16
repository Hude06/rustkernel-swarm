//! Per-CPU global descriptor table and task state segment.
//!
//! Layout (selectors, identical on every CPU): 0x08 kernel code, 0x10 kernel
//! data, 0x18 user data, 0x20 user code, 0x28 TSS. User data sits right below
//! user code so `sysret` can load both from one STAR value: with
//! STAR[63:48] = 0x10 | 3, SS = 0x18 | 3 and CS = 0x20 | 3.
//!
//! Each CPU owns a `Cpu` slot (arch/smp.rs) holding its GDT, TSS, ring-0
//! stack and double-fault stack; `load_for` builds and loads them. The TSS
//! gives the CPU a ring-0 stack (`rsp0`) for every ring 3 → ring 0 transition,
//! and a separate stack (IST 1) for double faults.

use core::arch::asm;
use core::mem::size_of;

use super::smp::Cpu;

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

/// The 64-bit TSS (Intel SDM vol. 3, 8.7). Fields after the first are
/// 4-byte aligned only. One per CPU, inside the CPU's `Cpu` slot.
#[repr(C, packed(4))]
pub struct Tss {
    pub _reserved0: u32,
    pub rsp: [u64; 3],
    pub _reserved1: u64,
    pub ist: [u64; 7],
    pub _reserved2: u64,
    pub _reserved3: u16,
    pub iomap_base: u16,
}

const _: () = assert!(size_of::<Tss>() == 104);

impl Tss {
    /// The power-on value: no stacks, no I/O bitmap (base past the end).
    pub const EMPTY: Tss = Tss {
        _reserved0: 0,
        rsp: [0; 3],
        _reserved1: 0,
        ist: [0; 7],
        _reserved2: 0,
        _reserved3: 0,
        iomap_base: size_of::<Tss>() as u16,
    };
}

/// Code and data descriptors: present, S=1. Code segments are 64-bit (L set,
/// D/B clear); data segments set D/B. G is set for both.
const fn segment(dpl: u64, code: bool) -> u64 {
    let ty = if code { 0b1010 } else { 0b0010 }; // execute/read, or read/write
    // flags nibble (bits 52-55): AVL, L, D/B, G. A 64-bit code segment sets L
    // (bit 53) and clears D/B (bit 54); a data segment sets D/B. G is always set.
    let flags = if code { 0b1010 } else { 0b1100 };
    0xffff | (1 << 47) | (dpl << 45) | (1 << 44) | (ty << 40) | (0xf << 48) | (flags << 52)
}

/// The GDT template every CPU loads (the TSS slots are filled per CPU).
const GDT_TEMPLATE: [u64; 7] = [
    0,
    segment(0, true),  // 0x08 kernel code (64-bit)
    segment(0, false), // 0x10 kernel data
    segment(3, false), // 0x18 user data
    segment(3, true),  // 0x20 user code (64-bit: L set)
    0,                  // 0x28 TSS, low half (filled in by load_for)
    0,                  //      TSS, high half
];

/// The two GDT slots of a 64-bit available-TSS descriptor.
fn tss_descriptor(base: u64, limit: u64) -> [u64; 2] {
    let low = (limit & 0xffff)
        | ((base & 0xff_ffff) << 16)
        | (0x89 << 40) // present, DPL 0, type 9 (available 64-bit TSS)
        | (((limit >> 16) & 0xf) << 48)
        | (((base >> 24) & 0xff) << 56);
    [low, base >> 32]
}

#[repr(C, packed)]
struct DescriptorPointer {
    limit: u16,
    base: u64,
}

/// Build and load this CPU's GDT/TSS: rsp0 = the CPU's ring-0 stack, IST 1 =
/// its double-fault stack. Call once per CPU, before that CPU takes
/// interrupts or enters ring 3.
pub fn load_for(cpu: &mut Cpu) {
    // SAFETY: runs with this CPU's interrupts off, before any task; the
    // tables live in the CPU's own Cpu slot, which stays valid.
    unsafe {
        cpu.tss = Tss::EMPTY;
        cpu.tss.rsp[0] = cpu.ring0.as_ptr() as u64 + cpu.ring0.len() as u64;
        cpu.tss.ist[IST_DOUBLE_FAULT as usize - 1] =
            cpu.dfstack.as_ptr() as u64 + cpu.dfstack.len() as u64;
        cpu.gdt = GDT_TEMPLATE;
        let [lo, hi] = tss_descriptor(&raw const cpu.tss as u64, size_of::<Tss>() as u64 - 1);
        cpu.gdt[TSS_SEL as usize / 8] = lo;
        cpu.gdt[TSS_SEL as usize / 8 + 1] = hi;
        let ptr = DescriptorPointer { limit: (size_of::<[u64; 7]>() - 1) as u16, base: cpu.gdt.as_ptr() as u64 };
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

/// Top of this CPU's ring-0 stack (TSS.rsp0): where `syscall_entry`
/// switches to, since `syscall`, unlike an interrupt from ring 3, does not
/// load RSP.
pub fn ring0_stack_top() -> u64 {
    let cpu = super::smp::this();
    cpu.ring0.as_ptr() as u64 + cpu.ring0.len() as u64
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

/// Set this CPU's TSS.rsp0, the stack the CPU switches to on an interrupt or
/// exception from ring 3 (the running task's kernel stack top).
pub fn set_rsp0(top: u64) {
    // SAFETY: the CPU reads rsp0 only on a ring 3 -> ring 0 transition, which
    // cannot happen during this store (this CPU's IF is off in the kernel).
    unsafe {
        let cpu = super::smp::this();
        core::ptr::write_unaligned(&raw mut cpu.tss.rsp[0], top);
    }
}