//! sched_getcpu(2), x86-64 syscall 170. Linux:
//! https://man7.org/linux/man-pages/man3/sched_getcpu.3.html
//!
//! Returns the id of the CPU this task is running on. Single CPU for now:
//! always 0 (the boot CPU). Wired to `arch::smp::this().index` once AP
//! bring-up lands.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}
