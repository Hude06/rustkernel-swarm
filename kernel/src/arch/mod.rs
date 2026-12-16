//! x86-64 CPU setup: the per-CPU GDT and TSS (`gdt`, `smp`), the IDT with
//! exception handlers (`idt`) and the `syscall` entry (`syscall`).
//!
//! `init` loads the IDT once, on the boot CPU, before anything can fault;
//! `smp::boot` brings up the other CPUs and loads every CPU's GDT/TSS.

pub mod gdt;
pub mod idt;
pub mod msr;
pub mod smp;
pub mod syscall;
pub mod timer;

/// Load the IDT. Call once, on the boot CPU, before enabling interrupts.
pub fn init() {
    idt::init();
}

/// What the boot-time self-test saw (see `self_test`).
pub struct SelfTest {
    /// Task register after `init`: must be `gdt::TSS_SEL`.
    pub tr: u16,
    /// Code segment after `init`: must be `gdt::KERNEL_CS`.
    pub cs: u16,
    /// Breakpoints the `#BP` handler saw and returned from: must be 1.
    pub breakpoints: u32,
}

impl SelfTest {
    pub fn ok(&self) -> bool {
        self.tr == gdt::TSS_SEL && self.cs == gdt::KERNEL_CS && self.breakpoints == 1
    }
}

/// Check that the tables are live: the task register holds our TSS, CS is ours, and an
/// `int3` goes through our IDT and comes back.
pub fn self_test() -> SelfTest {
    let breakpoints = idt::breakpoint_round_trip();
    SelfTest { tr: gdt::task_register(), cs: gdt::code_segment(), breakpoints }
}
