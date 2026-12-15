//! brk(2), x86-64 syscall 12. Linux: https://man7.org/linux/man-pages/man2/brk.2.html
//!
//! The heap is one anonymous VMA from `brk_start` to the page-aligned break.
//! Growing extends it (pages arrive zeroed on first touch); shrinking unmaps
//! the pages above the new break, so growing again yields zeroed memory, as
//! on Linux. A request below `brk_start`, or one that would run into another
//! mapping, leaves the break unchanged and returns it.

use crate::mm::vma::{PROT_READ, PROT_WRITE};
use crate::proc::{self, page_align_up};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    proc::with(|p| {
        if addr < p.brk_start {
            return p.brk_cur as isize;
        }
        let old_top = page_align_up(p.brk_cur);
        let new_top = page_align_up(addr);
        if new_top > old_top {
            // Refuse to run into another mapping (Linux's find_vma_intersection).
            if let Some(v) = p.vm.find_ge(old_top) {
                if v.start < new_top {
                    return p.brk_cur as isize;
                }
            }
            if p.vm.map_anonymous(old_top, new_top - old_top, PROT_READ | PROT_WRITE).is_err() {
                return p.brk_cur as isize;
            }
        } else if new_top < old_top {
            p.vm.unmap_range(new_top, old_top);
        }
        p.brk_cur = addr;
        addr as isize
    })
}
