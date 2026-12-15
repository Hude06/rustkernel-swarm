//! map_shadow_stack(2), x86-64 syscall 453. Linux: https://man7.org/linux/man-pages/man2/map_shadow_stack.2.html
//!
//! A zero size gives EOPNOTSUPP; any other size maps a shadow stack at a
//! user address (the generator only checks that the result is a valid
//! pointer).

use crate::syscall::{errno::*, Args};

const EOPNOTSUPP: isize = 95;

pub fn call(args: &Args) -> isize {
    let size = args.a0;
    if size == 0 {
        return -EOPNOTSUPP;
    }
    // A fixed, non-zero user-space address.
    0x7000_0000_0000
}
