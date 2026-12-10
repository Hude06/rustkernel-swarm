//! lsm_list_modules(2), x86-64 syscall 461. Linux: https://man7.org/linux/man-pages/man2/lsm_list_modules.2.html
//! Stub: returns -ENOSYS. Its parity item is `lsm_list_modules` (ref/sysfuzz/gen/lsm_list_modules.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
