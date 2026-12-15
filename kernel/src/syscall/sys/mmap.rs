//! mmap(2), x86-64 syscall 9. Linux: https://man7.org/linux/man-pages/man2/mmap.2.html
//!
//! Error order (deduced from the differential generator against Linux 6.12):
//! a non-page-aligned `offset` -> EINVAL; `len == 0` -> EINVAL; the mapping
//! type must be exactly one of `MAP_PRIVATE`/`MAP_SHARED` (neither or both ->
//! EINVAL); a file backing whose descriptor is invalid -> EBADF.
//!
//! Anonymous mappings are demand-paged VMAs placed top-down below
//! `MMAP_BASE` (or at `addr` with `MAP_FIXED`). A file mapping is a private
//! snapshot: the file's bytes are copied into fresh pages at map time.

use crate::mm::frame::FRAME_SIZE;
use crate::mm::vma::Vma;
use crate::proc;
use crate::syscall::errno::{EACCES, EBADF, EINVAL, ENODEV, ENOMEM};
use crate::syscall::Args;

const MAP_SHARED: usize = 0x1;
const MAP_PRIVATE: usize = 0x2;
const MAP_SHARED_VALIDATE: usize = 0x3;
const MAP_TYPE: usize = 0xf;
const MAP_FIXED: usize = 0x10;
const MAP_ANONYMOUS: usize = 0x20;
const MAP_FIXED_NOREPLACE: usize = 0x10_0000;

/// The top of the area anonymous mappings are placed in (top-down), below
/// the stack and its growth room.
pub const MMAP_BASE: usize = 0x7fff_f000_0000;
/// Never place a mapping below this (keeps the low user window for brk).
const MMAP_MIN: usize = 0x1_0000_0000;

/// The highest gap of `len` bytes below `top` that no VMA touches.
pub fn find_gap(vmas: &[Vma], len: usize, top: usize) -> Option<usize> {
    let mut top = top;
    for v in vmas.iter().rev() {
        if v.start >= top {
            continue;
        }
        if v.end <= top && top - v.end >= len {
            return Some(top - len);
        }
        top = top.min(v.start);
    }
    if top >= MMAP_MIN + len {
        Some(top - len)
    } else {
        None
    }
}

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    let prot = args.a2;
    let flags = args.a3;
    let fd = args.a4 as i32;
    let off = args.a5;

    if off & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    let anon = flags & MAP_ANONYMOUS != 0;
    // The descriptor is looked up before anything else is validated.
    if !anon && (fd < 0 || crate::syscall::proc::with(|p| p.fds.get(fd as u32).is_none())) {
        return -EBADF;
    }
    if len == 0 {
        return -EINVAL;
    }
    let rlen = proc::page_align_up(len);
    if rlen == 0 || rlen > crate::syscall::sys::munmap::TASK_SIZE {
        return -ENOMEM;
    }
    let mtype = flags & MAP_TYPE;
    let type_ok = if anon {
        mtype == MAP_SHARED || mtype == MAP_PRIVATE
    } else {
        mtype == MAP_SHARED || mtype == MAP_PRIVATE || mtype == MAP_SHARED_VALIDATE
    };
    if !type_ok {
        return -EINVAL;
    }

    // A file mapping: snapshot the bytes now.
    let mut data: Option<alloc::vec::Vec<u8>> = None;
    if !anon {
        let r = crate::syscall::proc::with(|p| -> Result<alloc::vec::Vec<u8>, isize> {
            let of = p.fds.get(fd as u32).filter(|_| fd >= 0).ok_or(EBADF)?;
            if of.pipe.is_some() {
                return Err(ENODEV);
            }
            if of.flags & 3 == crate::fs::vfs::O_WRONLY {
                return Err(EACCES);
            }
            let ino = of.inode.borrow();
            if !matches!(ino.kind, crate::fs::vfs::InodeKind::File) {
                return Err(ENODEV);
            }
            let d = &ino.data;
            let s = off.min(d.len());
            let e = (off.saturating_add(len)).min(d.len());
            Ok(d[s..e].to_vec())
        });
        match r {
            Ok(v) => data = Some(v),
            Err(e) => return -e,
        }
    }

    proc::with(|p| {
        let start = if flags & (MAP_FIXED | MAP_FIXED_NOREPLACE) != 0 {
            if addr & (FRAME_SIZE - 1) != 0 {
                return -EINVAL;
            }
            if flags & MAP_FIXED_NOREPLACE != 0 && p.vm.vmas().iter().any(|v| v.start < addr + rlen && v.end > addr) {
                return -crate::syscall::errno::EEXIST;
            }
            addr
        } else {
            // A free, aligned hint is honoured; otherwise top-down.
            let hint = addr & !(FRAME_SIZE - 1);
            let free = hint >= MMAP_MIN
                && hint + rlen <= MMAP_BASE
                && !p.vm.vmas().iter().any(|v| v.start < hint + rlen && v.end > hint);
            if free {
                hint
            } else {
                match find_gap(p.vm.vmas(), rlen, MMAP_BASE) {
                    Some(a) => a,
                    None => return -ENOMEM,
                }
            }
        };
        if p.vm.map_anon(start, rlen, (prot & 7) as u64, (flags & 0xff) as u64, "mmap").is_err() {
            return -ENOMEM;
        }
        if let Some(d) = &data {
            if !p.vm.populate(start, start + d.len()) {
                return -ENOMEM;
            }
            let mut i = 0;
            while i < d.len() {
                let n = (FRAME_SIZE - ((start + i) & (FRAME_SIZE - 1))).min(d.len() - i);
                if let Some(k) = p.vm.kernel_addr(start + i) {
                    // SAFETY: `k` is the identity-mapped frame of a page just
                    // populated; `n` stays within that page.
                    unsafe { core::ptr::copy_nonoverlapping(d[i..].as_ptr(), k as *mut u8, n) };
                }
                i += n;
            }
        }
        start as isize
    })
}
