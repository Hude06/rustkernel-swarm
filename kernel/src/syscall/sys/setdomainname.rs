//! setdomainname(2), x86-64 syscall 171. Linux: https://man7.org/linux/man-pages/man2/setdomainname.2.html
//! Stub: returns -ENOSYS. Its parity item is `setdomainname` (ref/sysfuzz/gen/setdomainname.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
