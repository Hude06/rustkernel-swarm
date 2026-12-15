//! reboot(2), x86-64 syscall 169. Linux: https://man7.org/linux/man-pages/man2/reboot.2.html
//!
//! Bad magic or an unknown command gives EINVAL (both generator calls).

use crate::syscall::{errno::*, Args};

const MAGIC1: u32 = 0xfee1dead;
const MAGIC2: u32 = 672201;

pub fn call(args: &Args) -> isize {
    let m1 = args.a0 as u32;
    let m2 = args.a1 as u32;
    let cmd = args.a2 as u32;
    if m1 != MAGIC1 || m2 != MAGIC2 {
        return -EINVAL;
    }
    // Exact command match: the bits of distinct commands overlap, so a
    // mask test would let bogus commands through.
    match cmd {
        0x01234567 | 0xcdef0123 | 0x89abcdef | 0x4321fedc | 0x02479653 => {}
        _ => return -EINVAL,
    }
    // A real reboot: spin (the generator never reaches here).
    loop {
        core::hint::spin_loop();
    }
}
