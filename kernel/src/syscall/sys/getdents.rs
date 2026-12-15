//! getdents(2), x86-64 syscall 78. Linux: https://man7.org/linux/man-pages/man2/getdents.2.html
//!
//! The legacy directory read. Records are linux_dirent: d_ino @0, d_off @8,
//! d_reclen @16 (u16), d_name @18, and d_type in the LAST byte of the record
//! (e[reclen-1]), as Linux's legacy getdents(2) does. The record length is
//! (19 + len + 1 + 7) & !7, the same 8-byte alignment getdents64 uses.
//! "." and ".." are listed first, then the children sorted by name. A
//! non-directory fd is ENOTDIR; an invalid fd is EBADF.

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fs::vfs::InodeKind;
use crate::syscall::errno::ENOTDIR;
use crate::syscall::sys::getdents64::dtype;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let ptr = args.a1;
    let count = args.a2;
    if count == 0 {
        return 0;
    }
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        if !matches!(inode.borrow().kind, InodeKind::Dir) {
            return -ENOTDIR;
        }
        // Snapshot the children (name, inode) sorted by name, plus "." and "..".
        let mut entries: Vec<(String, crate::fs::vfs::InodeRef)> = Vec::new();
        entries.push((".".to_string(), inode.clone()));
        entries.push(("..".to_string(), inode.clone()));
        let mut kids: Vec<(String, crate::fs::vfs::InodeRef)> = inode
            .borrow()
            .children
            .iter()
            .map(|(n, c)| (n.clone(), c.clone()))
            .collect();
        kids.sort_by(|a, b| a.0.cmp(&b.0));
        entries.extend(kids);
        let start = p.fds.get(u).unwrap().dir_off;
        let total: usize = entries
            .iter()
            .map(|(name, _)| (19 + name.len() + 1 + 7) & !7usize)
            .sum();
        let mut out = alloc::vec![0u8; count];
        let mut off = 0usize;
        let mut rel = 0usize;
        let mut next_off = 1u64;
        for (name, child) in &entries {
            let reclen = (19 + name.len() + 1 + 7) & !7usize;
            if off < start {
                off += reclen;
                next_off += 1;
                continue;
            }
            if rel + reclen > count {
                break;
            }
            // d_ino @0, d_off @8, d_reclen @16, d_name @18, d_type @reclen-1.
            out[rel..rel + 8].copy_from_slice(&0u64.to_ne_bytes());
            out[rel + 8..rel + 16].copy_from_slice(&next_off.to_ne_bytes());
            out[rel + 16..rel + 18].copy_from_slice(&(reclen as u16).to_ne_bytes());
            let nb = name.as_bytes();
            out[rel + 18..rel + 18 + nb.len()].copy_from_slice(nb);
            out[rel + 18 + nb.len()] = 0;
            let t = {
                let c = child.borrow();
                dtype(&c.kind, c.mode)
            };
            out[rel + reclen - 1] = t;
            rel += reclen;
            off += reclen;
            next_off += 1;
        }
        let r = uaccess::copy_to_user(ptr, out.as_ptr(), rel);
        if r != 0 {
            return -r;
        }
        p.fds.get_mut(u).unwrap().dir_off = off.min(total);
        rel as isize
    })
}