//! mount(2), x86-64 syscall 165. Linux: https://man7.org/linux/man-pages/man2/mount.2.html
//!
//! Reference behaviour (probed): a NULL source/target/type pointer is EFAULT;
//! otherwise the mount fails with ENOENT (the target is not a mount point and
//! no filesystem is registered). The kernel has no mount table yet.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    if args.a0 == 0 || args.a1 == 0 || args.a2 == 0 {
        return -EFAULT;
    }
    -ENOENT
}
