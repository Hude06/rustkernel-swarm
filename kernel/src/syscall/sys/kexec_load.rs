//! kexec_load(2), x86-64 syscall 246. Linux: https://man7.org/linux/man-pages/man2/kexec_load.2.html
//! Stub: returns -ENOSYS. Its parity item is `kexec_load` (ref/sysfuzz/gen/kexec_load.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
