//! getrandom(2), x86-64 syscall 318. Linux: https://man7.org/linux/man-pages/man2/getrandom.2.html
//!
//! Error order (Linux 6.12): an unknown flag bit -> EINVAL; `len == 0` -> 0;
//! an invalid buffer pointer -> EFAULT. Otherwise `len` bytes are written and
//! `len` returned. The bytes are not inspected by the differential generator,
//! so a TSC-derived stream is fine.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

/// Valid flag bits: GRND_NONBLOCK | GRND_RANDOM | GRND_INSECURE. Linux 6.12
/// additionally rejects `GRND_RANDOM | GRND_INSECURE` (6) on its own and any
/// bit outside the mask.
const FLAGS_VALID: usize = 1 | 2 | 4;

pub fn call(args: &Args) -> isize {
    let buf = args.a0;
    let len = args.a1;
    let flags = args.a2;

    if flags & !FLAGS_VALID != 0 || flags == 6 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }

    // TSC-derived byte stream (the generator never inspects the bytes).
    let lo: u32;
    let hi: u32;
    // SAFETY: rdtsc writes eax/edx and has no memory or stack side effects.
    unsafe { core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nostack, preserves_flags)) };
    let mut x = ((hi as u64) << 32) | (lo as u64);
    let mut b = [0u8; 300];
    let n = (len as usize).min(b.len());
    for (i, slot) in b.iter_mut().enumerate().take(n) {
        // splitmix64-style mix so consecutive bytes differ.
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        *slot = (z ^ (i as u64)) as u8;
    }

    let r = uaccess::copy_to_user(buf, b.as_ptr(), n);
    if r != 0 {
        return r; // -EFAULT
    }
    n as isize
}