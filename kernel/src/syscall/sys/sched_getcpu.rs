//! sched_getcpu(2), x86-64 syscall 170. Linux: https://man7.org/linux/man-pages/man3/sched_getcpu.3.html
//!
//! Returns the index of the CPU this task runs on (0 = the boot CPU).

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    crate::arch::smp::this().index as isize
}
