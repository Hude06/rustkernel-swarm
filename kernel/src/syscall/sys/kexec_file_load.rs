//! kexec_file_load(2), x86-64 syscall 320. Linux: https://man7.org/linux/man-pages/man2/kexec_file_load.2.html
//! Stub: returns -ENOSYS. Its parity item is `kexec_file_load` (ref/sysfuzz/gen/kexec_file_load.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
