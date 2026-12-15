//! umount2(2), x86-64 syscall 166. Linux: https://man7.org/linux/man-pages/man2/umount.2.html
//!
//! Reference behaviour (probed): an unrecognised flag is EINVAL; otherwise the
//! target is not mounted, giving ENOENT. Valid flags are MNT_DETACH(2),
//! MNT_EXPIRE(4) and MNT_FORCE(32).

use crate::syscall::{errno::*, Args};

const MNT_DETACH: u32 = 2;
const MNT_EXPIRE: u32 = 4;
const MNT_FORCE: u32 = 32;

pub fn call(args: &Args) -> isize {
    let flags = args.a1 as u32;
    if flags & !(MNT_DETACH | MNT_EXPIRE | MNT_FORCE) != 0 {
        return -EINVAL;
    }
    -ENOENT
}
