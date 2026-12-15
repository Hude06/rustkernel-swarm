//! sync(2), x86-64 syscall 162. Linux: https://man7.org/linux/man-pages/man2/sync.2.html
//!
//! Flushes every mounted ext2 filesystem (serialises its tree back into the
//! disk image and writes the image to the virtio disk), then succeeds.

use crate::fs::ext2;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    ext2::sync_all();
    0
}