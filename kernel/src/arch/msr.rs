//! The per-thread segment bases user code sets with `arch_prctl`.
//!
//! `IA32_FS_BASE` holds the user's thread pointer (glibc's TLS); the kernel never uses FS, so the
//! value stays live across syscalls. A context switch reloads it from the next task's
//! `Proc::fs_base` with `set_fs_base`.

use core::arch::asm;

const IA32_FS_BASE: u32 = 0xc000_0100;
const IA32_GS_BASE: u32 = 0xc000_0101;

fn wrmsr(msr: u32, value: u64) {
    // SAFETY: FS_BASE/GS_BASE accept any canonical address; callers check canonicality.
    unsafe {
        asm!("wrmsr", in("ecx") msr, in("eax") value as u32, in("edx") (value >> 32) as u32,
             options(nomem, nostack, preserves_flags));
    }
}

/// Load the user FS base (the thread pointer). `base` must be canonical.
pub fn set_fs_base(base: u64) {
    wrmsr(IA32_FS_BASE, base);
}

/// Load the user GS base. The kernel does not use GS (no `swapgs`), so the user value can live
/// in the MSR directly. `base` must be canonical.
pub fn set_gs_base(base: u64) {
    wrmsr(IA32_GS_BASE, base);
}
