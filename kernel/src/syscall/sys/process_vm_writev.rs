//! process_vm_writev(2), x86-64 syscall 311. Linux: https://man7.org/linux/man-pages/man2/process_vm_writev.2.html
//! Stub: returns -ENOSYS. Its parity item is `process_vm_writev` (ref/sysfuzz/gen/process_vm_writev.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
