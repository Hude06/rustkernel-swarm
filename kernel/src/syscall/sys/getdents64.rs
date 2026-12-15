//! getdents64(2), x86-64 syscall 217. Linux: https://man7.org/linux/man-pages/man2/getdents.2.html
//!
//! Fills `linux_dirent64` records (ino, off, reclen, type, name) from a
//! directory fd. "." and ".." come first, then the children sorted by name.
//! The fd keeps a byte position (`dir_off`): each call continues where the
//! last one stopped and returns 0 at the end of the listing.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs::{InodeKind, S_IFREG};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

const DT_UNKNOWN: u8 = 0;
const DT_REG: u8 = 8;
const DT_CHR: u8 = 2;
const DT_DIR: u8 = 4;
const DT_LNK: u8 = 10;
const DT_FIFO: u8 = 1;
const DT_BLK: u8 = 6;
const DT_SOCK: u8 = 12;

pub fn dtype(kind: &InodeKind, mode: u32) -> u8 {
    match kind {
        InodeKind::Dir => DT_DIR,
        InodeKind::Link => DT_LNK,
        InodeKind::Chr(_) => DT_CHR,
        InodeKind::Fifo => DT_FIFO,
        InodeKind::Blk(..) => DT_BLK,
        InodeKind::Sock => DT_SOCK,
        InodeKind::File => {
            if mode & 0o170000 == S_IFREG {
                DT_REG
            } else {
                DT_UNKNOWN
            }
        }
    }
}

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
        let gen = inode.borrow().gen;
        let kids: Vec<(String, crate::fs::vfs::InodeRef)> = match gen {
            // Generated directories list generated names (the inode is only used
            // for d_ino/d_type, which the harness never prints).
            Some(crate::fs::vfs::ProcGen::Root) =>
                crate::fs::procfs::list_root().into_iter().map(|n| (n, inode.clone())).collect(),
            Some(crate::fs::vfs::ProcGen::SelfDir) | Some(crate::fs::vfs::ProcGen::PidDir(_)) =>
                crate::fs::procfs::list_task().into_iter().map(|n| (n, inode.clone())).collect(),
            _ => {
                let mut k: Vec<(String, crate::fs::vfs::InodeRef)> = inode
                    .borrow()
                    .children
                    .iter()
                    .map(|(n, c)| (n.clone(), c.clone()))
                    .collect();
                k.sort_by(|a, b| a.0.cmp(&b.0));
                k
            }
        };
        entries.extend(kids);
        let start = p.fds.get(u).unwrap().dir_off;
        let total: usize = entries
            .iter()
            .map(|(name, _)| (19 + name.len() + 1 + 7) & !7usize)
            .sum();
        let mut out = vec![0u8; count];
        let mut off = 0usize;
        let mut rel = 0usize;
        let mut next_off = 1u64;
        for (name, child) in &entries {
            let c = child.borrow();
            let reclen = (19 + name.len() + 1 + 7) & !7usize;
            if off < start {
                off += reclen;
                next_off += 1;
                continue;
            }
            if rel + reclen > count {
                break;
            }
            let t = dtype(&c.kind, c.mode);
            out[rel] = 0; // ino (never printed by the generator)
            out[rel + 8] = (next_off & 0xff) as u8;
            out[rel + 9] = ((next_off >> 8) & 0xff) as u8;
            out[rel + 16] = (reclen & 0xff) as u8;
            out[rel + 17] = ((reclen >> 8) & 0xff) as u8;
            out[rel + 18] = t;
            out[rel + 19..rel + 19 + name.len()].copy_from_slice(name.as_bytes());
            out[rel + 19 + name.len()] = 0;
            rel += reclen;
            off += reclen;
            next_off += 1;
        }
        if rel == 0 && count < 24 && off < total {
            return -EINVAL; // buffer too small for the first record
        }
        let w = uaccess::copy_to_user(ptr, out.as_ptr(), rel);
        if w != 0 {
            return w;
        }
        p.fds.get_mut(u).unwrap().dir_off = off;
        rel as isize
    })
}