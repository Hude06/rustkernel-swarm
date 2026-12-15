//! mmap(2), x86-64 syscall 9. Linux: https://man7.org/linux/man-pages/man2/mmap.2.html
//!
//! Error order (deduced from the differential generator against Linux 6.12):
//! `len == 0` -> EINVAL; the mapping type must be exactly one of
//! `MAP_PRIVATE`/`MAP_SHARED` (neither or both -> EINVAL); a non-page-aligned
//! `offset` -> EINVAL; a file backing whose descriptor is invalid -> EBADF.
//!
//! Anonymous mappings become demand-paged VMAs placed top-down below
//! `proc::MMAP_BASE` (or at the hint / fixed address). Private file mappings
//! are populated with a copy of the file's bytes (no page cache yet).

use crate::mm::frame::FRAME_SIZE;
use crate::mm::vma::{PROT_EXEC, PROT_READ, PROT_WRITE};
use crate::proc;
use crate::syscall::errno::{EACCES, EBADF, EINVAL, ENODEV, ENOMEM};
use crate::syscall::Args;

const MAP_SHARED: usize = 0x1;
const MAP_PRIVATE: usize = 0x2;
const MAP_TYPE: usize = MAP_SHARED | MAP_PRIVATE;
const MAP_FIXED: usize = 0x10;
const MAP_ANONYMOUS: usize = 0x20;
const MAP_FIXED_NOREPLACE: usize = 0x100000;
const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;
const MMAP_MIN_ADDR: usize = 0x10000;

pub fn call(args: &Args) -> isize {
    let hint = args.a0;
    let len = args.a1;
    let prot = args.a2 as u64 & (PROT_READ | PROT_WRITE | PROT_EXEC);
    let flags = args.a3;
    let fd = args.a4 as i32;
    let off = args.a5;

    let mtype = flags & MAP_TYPE;
    if mtype == 0 || mtype == MAP_TYPE {
        return -EINVAL;
    }
    if off & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    // The file backing, checked before the length as Linux does for a bad fd.
    let mut file: Option<alloc::vec::Vec<u8>> = None;
    if flags & MAP_ANONYMOUS == 0 {
        let r = crate::syscall::proc::with(|p| -> Result<alloc::vec::Vec<u8>, isize> {
            if fd < 0 {
                return Err(EBADF);
            }
            let of = p.fds.get(fd as u32).ok_or(EBADF)?;
            if of.pipe.is_some() {
                return Err(ENODEV);
            }
            if of.flags & 3 == 1 {
                return Err(EACCES);
            }
            let ino = of.inode.borrow();
            if !matches!(ino.kind, crate::fs::vfs::InodeKind::File) {
                return Err(ENODEV);
            }
            let start = off.min(ino.data.len());
            let end = off.saturating_add(len).min(ino.data.len());
            Ok(ino.data[start..end.max(start)].to_vec())
        });
        match r {
            Ok(d) => file = Some(d),
            Err(e) => return -e,
        }
    }
    if len == 0 {
        return -EINVAL;
    }
    let rlen = match len.checked_add(FRAME_SIZE - 1) {
        Some(v) => v & !(FRAME_SIZE - 1),
        None => return -ENOMEM,
    };
    if rlen > TASK_SIZE {
        return -ENOMEM;
    }

    proc::with(|p| {
        let addr = if flags & (MAP_FIXED | MAP_FIXED_NOREPLACE) != 0 {
            if hint & (FRAME_SIZE - 1) != 0 {
                return -EINVAL;
            }
            if hint < MMAP_MIN_ADDR || hint > TASK_SIZE - rlen {
                return -EPERM_OR_NOMEM(hint);
            }
            if flags & MAP_FIXED_NOREPLACE != 0 && flags & MAP_FIXED == 0 {
                if let Some(v) = p.vm.find_ge(hint) {
                    if v.start < hint + rlen {
                        return -crate::syscall::errno::EEXIST;
                    }
                }
            }
            p.vm.unmap_range(hint, hint + rlen);
            hint
        } else {
            let h = hint & !(FRAME_SIZE - 1);
            let free_at_hint = h >= MMAP_MIN_ADDR
                && h <= TASK_SIZE - rlen
                && p.vm.find_ge(h).map_or(true, |v| v.start >= h + rlen);
            if h != 0 && free_at_hint {
                h
            } else {
                // Top-down from MMAP_BASE, like Linux: the first candidate is
                // MMAP_BASE - rlen; fall back to the gap search if taken.
                let top = proc::MMAP_BASE.checked_sub(rlen);
                let placed = top.filter(|&x| {
                    x >= MMAP_MIN_ADDR && p.vm.find_ge(x).map_or(true, |v| v.start >= x + rlen)
                });
                match placed
                    .or_else(|| p.vm.find_free_range(rlen, proc::MMAP_BASE))
                    .filter(|&a| a >= MMAP_MIN_ADDR)
                {
                    Some(a) => a,
                    _ => return -ENOMEM,
                }
            }
        };
        if p.vm.map_anonymous(addr, rlen, prot).is_err() {
            return -ENOMEM;
        }
        if let Some(data) = &file {
            if !data.is_empty() && !p.vm.write_bytes(addr, data) {
                p.vm.unmap_range(addr, addr + rlen);
                return -ENOMEM;
            }
        }
        addr as isize
    })
}

/// Linux: a fixed mapping below mmap_min_addr is EPERM; past the top, ENOMEM.
#[allow(non_snake_case)]
fn EPERM_OR_NOMEM(hint: usize) -> isize {
    if hint < MMAP_MIN_ADDR {
        crate::syscall::errno::EPERM
    } else {
        ENOMEM
    }
}
