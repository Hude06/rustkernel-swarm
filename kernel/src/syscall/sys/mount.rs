//! mount(2), x86-64 syscall 165. Linux: https://man7.org/linux/man-pages/man2/mount.2.html
//!
//! Supports the pseudo-filesystems the procfs milestone mounts (`proc`,
//! `sysfs`) and block-device ext2/ext4 mounts: `mount("/dev/vda", "/mnt",
//! "ext4", ...)` resolves the source to a block-device inode and hands the
//! virtio disk to `fs::ext2`, which mounts the image and records the tree in
//! the VFS mount table. A NULL pointer is -EFAULT; anything else unsupported
//! is -EINVAL.

use crate::fs::{ext2, procfs, vfs};
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

fn cstr(ptr: usize) -> Result<alloc::string::String, isize> {
    if ptr == 0 {
        return Err(-EFAULT);
    }
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), ptr, buf.len()) != 0 {
        return Err(-EFAULT);
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Ok(alloc::string::String::from_utf8_lossy(&buf[..end]).into_owned())
}

pub fn call(args: &Args) -> isize {
    let src = match cstr(args.a0) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let tgt = match cstr(args.a1) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let fst = match cstr(args.a2) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let root = match fst.as_str() {
        "proc" => procfs::build_procfs(),
        "sysfs" => procfs::build_sysfs(),
        "ext4" | "ext2" | "ext3" => {
            // The source must be a block-device node; the one virtio disk is
            // the only block device this kernel knows.
            let dev = match crate::syscall::proc::with(|p| vfs::resolve(&p.root, &src)) {
                Some(i) => i,
                None => return -ENOENT,
            };
            match dev.borrow().kind {
                vfs::InodeKind::Blk(_, _) => {}
                _ => return -ENOTBLK,
            }
            match ext2::mount() {
                Some(r) => r,
                None => return -EINVAL,
            }
        }
        _ => return -EINVAL,
    };
    let _ = src;
    vfs::add_mount(&tgt, &fst, root);
    0
}