//! mount(2), x86-64 syscall 165. Linux: https://man7.org/linux/man-pages/man2/mount.2.html
//!
//! Supports the two pseudo-filesystems the procfs milestone mounts: `proc`
//! and `sysfs`. A mount records the target path and the generated root inode
//! in the VFS mount table; the path walk then serves that subtree. Other
//! filesystem types are not supported yet (-EINVAL), and a NULL pointer is
//! -EFAULT.

use crate::fs::{procfs, vfs};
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
        _ => return -EINVAL,
    };
    let _ = src;
    vfs::add_mount(&tgt, &fst, root);
    0
}
