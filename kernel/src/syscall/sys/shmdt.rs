//! shmdt(2), x86-64 syscall 67. Linux: https://man7.org/linux/man-pages/man2/shmdt.2.html

use super::shmat::detach;
use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    if detach(args.a0) {
        0
    } else {
        -EINVAL
    }
}
