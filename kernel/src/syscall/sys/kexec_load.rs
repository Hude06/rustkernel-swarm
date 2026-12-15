//! kexec_load(2), x86-64 syscall 246. Linux: https://man7.org/linux/man-pages/man2/kexec_load.2.html
//!
//! The reference kernel has no kexec: a zero entry with zero segments
//! answers 0, and any flags at all are -EINVAL.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let entry = args.a0 as u64;
    let segments = args.a1 as u64;
    let flags = args.a2 as u64;
    if flags != 0 {
        return -EINVAL;
    }
    if entry == 0 && segments == 0 {
        return 0;
    }
    -EINVAL
}