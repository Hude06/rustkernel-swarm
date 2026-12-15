//! kexec_file_load(2), x86-64 syscall 320. Linux: https://man7.org/linux/man-pages/man2/kexec_file_load.2.html
//!
//! The reference kernel has no kexec file loader: a bad kernel or
//! initrd fd is -EBADF; any other shape is -EINVAL.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let kfd = args.a0 as i64;
    let ifd = args.a1 as i64;
    if proc::with(|p| proc::fd_of(p, kfd)).is_err() {
        return -EBADF;
    }
    if proc::with(|p| proc::fd_of(p, ifd)).is_err() {
        return -EBADF;
    }
    -EINVAL
}