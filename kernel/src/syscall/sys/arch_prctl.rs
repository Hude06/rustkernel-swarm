//! arch_prctl(2), x86-64 syscall 158. Linux: https://man7.org/linux/man-pages/man2/arch_prctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `arch_prctl` (ref/sysfuzz/gen/arch_prctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
