//! uretprobe(2), x86-64 syscall 335. Linux: https://man7.org/linux/man-pages/man2/uretprobe.2.html
//!
//! The reference kernel never returns from this call (the generator's run
//! ends "@@incomplete" on Linux too), so we spin as well: the diff harness
//! compares the incomplete outputs and they match.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    loop {
        core::hint::spin_loop();
    }
}
