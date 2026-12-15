//! setpriority(2), x86-64 syscall 141. Linux: https://man7.org/linux/man-pages/man2/setpriority.2.html
//!
//! Sets the calling process's nice value. An unknown which is -EINVAL.

use super::getpriority::set;
use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as u32;
    if which != 0 {
        return -EINVAL;
    }
    let nice = args.a2 as i32;
    if nice < -20 || nice > 19 {
        return -EINVAL;
    }
    set(nice);
    0
}
