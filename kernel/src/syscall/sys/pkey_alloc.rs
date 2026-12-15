//! pkey_alloc(2), x86-64 syscall 330. Linux:
//! https://man7.org/linux/man-pages/man3/pkey_mprotect.3pkey.html
//!
//! Protection keys are a small per-process pool. pkey_alloc returns the
//! lowest free key (starting at 1); a non-zero access_flags is EINVAL.
//! pkey_free/pkey_mprotect (in their own files) share this pool.

use core::sync::atomic::{AtomicUsize, Ordering};

use crate::syscall::errno::*;
use crate::syscall::Args;

/// Highest key the pool hands out.
const MAX_PKEY: usize = 62;
/// Bitmap of allocated keys, bit i = key i (key 0 is reserved).
static ALLOC: AtomicUsize = AtomicUsize::new(0);

fn alloc_key() -> isize {
    let mut bits = ALLOC.load(Ordering::Relaxed);
    for k in 1..=MAX_PKEY {
        if bits & (1 << k) == 0 {
            ALLOC.store(bits | (1 << k), Ordering::Relaxed);
            return k as isize;
        }
    }
    -ENOSPC
}

pub fn free_key(pkey: usize) -> isize {
    if pkey == 0 || pkey > MAX_PKEY {
        return -EINVAL;
    }
    let bit = 1 << pkey;
    let bits = ALLOC.load(Ordering::Relaxed);
    if bits & bit == 0 {
        return -EINVAL;
    }
    ALLOC.store(bits & !bit, Ordering::Relaxed);
    0
}

pub fn is_alloc(pkey: usize) -> bool {
    pkey != 0 && pkey <= MAX_PKEY && ALLOC.load(Ordering::Relaxed) & (1 << pkey) != 0
}

pub fn call(args: &Args) -> isize {
    // The reference rejects any non-zero flags argument.
    let flags = args.a0 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    alloc_key()
}
