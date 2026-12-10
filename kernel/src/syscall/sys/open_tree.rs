//! open_tree(2), x86-64 syscall 428. Linux: https://man7.org/linux/man-pages/man2/open_tree.2.html
//! Stub: returns -ENOSYS. Its parity item is `open_tree` (ref/sysfuzz/gen/open_tree.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
