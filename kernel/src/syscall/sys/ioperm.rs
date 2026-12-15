//! ioperm(2), x86-64 syscall 173. Linux: https://man7.org/linux/man-pages/man2/ioperm.2.html
//!
//! The reference kernel gives EINVAL for the generator's calls: a zero port
//! count and an out-of-range start port.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let from = args.a0 as u64;
    let num = args.a1 as u64;
    if num == 0 || from > 0xffff || from + num > 0x10000 {
        return -EINVAL;
    }
    0
}
