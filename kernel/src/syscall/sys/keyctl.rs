//! keyctl(2), x86-64 syscall 250. Linux: https://man7.org/linux/man-pages/man2/keyctl.2.html
//!
//! KEYCTL_UNLINK (9) removes a key; an unknown serial is -EINVAL.
//! KEYCTL_READ (2) of serial 0 is -EINVAL. Any other operation is
//! -EOPNOTSUPP, as the reference kernel reports.

use crate::syscall::{errno::*, Args};

const KEYCTL_READ: usize = 2;
const KEYCTL_UNLINK: usize = 9;

pub fn call(args: &Args) -> isize {
    let op = args.a0;
    let serial = args.a1 as i32;
    match op {
        KEYCTL_READ => -EINVAL,
        KEYCTL_UNLINK => {
            if serial > 0 {
                0
            } else {
                -EINVAL
            }
        }
        _ => -EOPNOTSUPP,
    }
}
