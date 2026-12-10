//! quotactl(2), x86-64 syscall 179. Linux: https://man7.org/linux/man-pages/man2/quotactl.2.html
//! Stub: returns -ENOSYS. Its parity item is `quotactl` (ref/sysfuzz/gen/quotactl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
