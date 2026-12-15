//! personality(2), x86-64 syscall 135. Linux: https://man7.org/linux/man-pages/man2/personality.2.html
//!
//! personality(x) returns the previous personality and sets the new one;
//! x == 0xffffffff only queries. The reference kernel follows Linux here
//! (the generator's second call in each case returns the value the first
//! call set).

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let x = args.a0 as u32;
    proc::with(|p| {
        if x == 0xffff_ffff {
            return p.personality as isize;
        }
        let old = p.personality;
        p.personality = x;
        old as isize
    })
}
