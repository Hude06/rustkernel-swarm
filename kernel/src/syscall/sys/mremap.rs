//! mremap(2), x86-64 syscall 25. Linux: https://man7.org/linux/man-pages/man2/mremap.2.html
//!
//! Resizes a mapping. MREMAP_MAYMOVE(1) relocates it to a free range;
//! MREMAP_FIXED(2) places it at the given address (and requires MAYMOVE). An
//! unknown flag, FIXED without MAYMOVE, or an unmapped old address is EINVAL.
//! The old range is unmapped and the new one mapped anonymous read/write.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::{errno::*, Args};

const MREMAP_MAYMOVE: usize = 1;
const MREMAP_FIXED: usize = 2;
const PROT_READ: u64 = 1;
const PROT_WRITE: u64 = 2;

fn page_round(len: usize) -> usize {
    (len + FRAME_SIZE - 1) & !(FRAME_SIZE - 1)
}

pub fn call(args: &Args) -> isize {
    let old = args.a0;
    let len = args.a1 as usize;
    let new_len = args.a2 as usize;
    let flags = args.a3 as usize;
    let new_addr = args.a4;
    if flags & !(MREMAP_MAYMOVE | MREMAP_FIXED) != 0 {
        return -EINVAL;
    }
    if flags & MREMAP_FIXED != 0 && flags & MREMAP_MAYMOVE == 0 {
        return -EINVAL;
    }
    let mapped = proc::with(|p| (old..old + len).step_by(FRAME_SIZE).all(|va| p.vm.find(va).is_some()));
    if !mapped {
        return -EINVAL;
    }
    let rlen = page_round(new_len);
    proc::with(|p| {
        let target = if flags & MREMAP_FIXED != 0 {
            new_addr & !(FRAME_SIZE - 1)
        } else {
            match p.vm.find_free_range(rlen, proc::MMAP_BASE) {
                Some(a) => a,
                None => return -ENOMEM,
            }
        };
        p.vm.unmap_range(old, old + page_round(len));
        if p.vm.map_anonymous(target, rlen, PROT_READ | PROT_WRITE).is_err() {
            return -ENOMEM;
        }
        target as isize
    })
}
