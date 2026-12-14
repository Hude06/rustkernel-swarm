//! exit_group(2), x86-64 syscall 231. Linux: https://man7.org/linux/man-pages/man2/exit_group.2.html
//!
//! With a single task, ending the group ends the machine: stop the VM through
//! the isa-debug-exit device (as `crate::halt` does). Process tables and
//! reaping come with the task module.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    crate::halt()
}
