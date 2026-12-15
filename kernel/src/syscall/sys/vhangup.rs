//! vhangup(2), x86-64 syscall 153. Linux: https://man7.org/linux/man-pages/man2/vhangup.2.html

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}
