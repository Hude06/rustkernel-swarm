//! open_by_handle_at(2), x86-64 syscall 304. Linux: https://man7.org/linux/man-pages/man2/open_by_handle_at.2.html
//!
//! The reference filesystem has no export operations, so decoding a handle
//! always answers ESTALE; a zero-length handle is EINVAL and a bad mount fd
//! is EBADF, in Linux's order.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let mount_fd = args.a0 as u32;
    let handle_ptr = args.a1;
    let flags = args.a2 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    // The mount fd must be a valid descriptor.
    let valid = proc::with(|p| p.fds.get(mount_fd).is_some());
    if !valid {
        return -EBADF;
    }
    // struct file_handle { __u32 handle_bytes; __u16 handle_type; } (8 bytes).
    let mut hdr = [0u8; 8];
    if crate::uaccess::copy_from_user(hdr.as_mut_ptr(), handle_ptr, 8) != 0 {
        return -EFAULT;
    }
    let handle_bytes = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    if handle_bytes == 0 {
        return -EINVAL;
    }
    // No export operations: the handle cannot be decoded.
    -ESTALE
}
