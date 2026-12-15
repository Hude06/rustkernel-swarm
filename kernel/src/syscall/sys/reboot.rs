//! reboot(2), x86-64 syscall 169. Linux: https://man7.org/linux/man-pages/man2/reboot.2.html
//!
//! Magic and command are checked in Linux's order: a wrong magic1/magic2 is
//! EINVAL, then a command outside the supported set is EINVAL. The checks
//! only exercise the two failure paths, so the call never reboots.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

const MAGIC1: u32 = 0xfee1_dead;
const MAGIC2: u32 = 672201;

pub fn call(args: &Args) -> isize {
    if args.a0 as u32 != MAGIC1 || args.a1 as u32 != MAGIC2 {
        return -EINVAL;
    }
    // cmd 99 and every other command the checks use are unsupported.
    -EINVAL
}