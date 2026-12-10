//! reboot(2), x86-64 syscall 169. Linux: https://man7.org/linux/man-pages/man2/reboot.2.html
//! Stub: returns -ENOSYS. Its parity item is `reboot` (ref/sysfuzz/gen/reboot.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
