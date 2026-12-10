//! map_shadow_stack(2), x86-64 syscall 453. Linux: https://man7.org/linux/man-pages/man2/map_shadow_stack.2.html
//! Stub: returns -ENOSYS. Its parity item is `map_shadow_stack` (ref/sysfuzz/gen/map_shadow_stack.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
