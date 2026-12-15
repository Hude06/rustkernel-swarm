//! x86-64 CPU setup: the GDT and TSS (`gdt`) and the IDT with exception handlers (`idt`).
//!
//! `init` runs once, early in `kmain`, before anything can fault. Unsafe code stays in here;
//! the rest of the kernel uses the safe functions below.

pub mod gdt;
pub mod idt;
pub mod syscall;

/// Load the GDT, TSS and IDT. Call once, on the boot CPU, before enabling interrupts.
pub fn init() {
    gdt::init();
    idt::init();
    fpu_init();
}

/// Turn on SSE for user programs: CR4.OSFXSR (fxsave/fxrstor and SSE) and
/// CR4.OSXMMEXCPT (SIMD exceptions as #XM); CR0.EM off, CR0.MP on. XSAVE
/// (AVX) stays off, so `fxsave`'s 512 bytes are a task's whole FPU state.
fn fpu_init() {
    // SAFETY: setting architectural control bits on the boot CPU.
    unsafe {
        core::arch::asm!(
            "mov {t}, cr0",
            "and {t}, ~4",
            "or {t}, 2",
            "mov cr0, {t}",
            "mov {t}, cr4",
            "or {t}, 0x600",
            "mov cr4, {t}",
            "fninit",
            t = out(reg) _,
            options(nostack),
        );
    }
}

/// A task's FPU/SSE state in `fxsave` format.
#[repr(C, align(16))]
#[derive(Clone)]
pub struct FpuState(pub [u8; 512]);

impl FpuState {
    /// The state after `fninit` with the default MXCSR (0x1f80), FCW 0x37f.
    pub fn new() -> FpuState {
        let mut s = FpuState([0; 512]);
        s.0[0] = 0x7f;
        s.0[1] = 0x03;
        s.0[24..28].copy_from_slice(&0x1f80u32.to_le_bytes());
        s
    }
    /// Save the CPU's FPU state here.
    pub fn save(&mut self) {
        // SAFETY: `self` is 512 bytes, 16-byte aligned.
        unsafe { core::arch::asm!("fxsave64 [{}]", in(reg) self.0.as_mut_ptr(), options(nostack)) };
    }
    /// Load this state into the CPU.
    pub fn restore(&self) {
        // SAFETY: as in `save`; the image came from `save` or `new`.
        unsafe { core::arch::asm!("fxrstor64 [{}]", in(reg) self.0.as_ptr(), options(nostack)) };
    }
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
