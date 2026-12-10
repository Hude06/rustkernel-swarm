//! process_vm_readv(2), x86-64 syscall 310. Linux: https://man7.org/linux/man-pages/man2/process_vm_readv.2.html
//! Stub: returns -ENOSYS. Its parity item is `process_vm_readv` (ref/sysfuzz/gen/process_vm_readv.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
