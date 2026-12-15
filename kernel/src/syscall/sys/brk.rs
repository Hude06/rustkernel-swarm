//! brk(2), x86-64 syscall 12. Linux: https://man7.org/linux/man-pages/man2/brk.2.html
//!
//! `brk(0)` returns the current program break. `brk(addr)` moves the break to
//! `addr` and returns it; an `addr` below the initial break (or past the
//! room the break has) leaves it unchanged and returns the current break, as
//! Linux does. Growing maps `[PAGE_ALIGN(old), PAGE_ALIGN(new))` as
//! demand-paged anonymous memory; shrinking unmaps
//! `[PAGE_ALIGN(new), PAGE_ALIGN(old))`, so a later grow sees zeroed pages.
//! The partial page below the old break keeps its contents either way.

use crate::mm::vma::{PROT_READ, PROT_WRITE};
use crate::proc::{self, page_align_up, BRK_MAX};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    proc::with(|p| {
        if addr < p.brk_start || addr > BRK_MAX {
            return p.brk_cur as isize;
        }
        let old_top = page_align_up(p.brk_cur);
        let new_top = page_align_up(addr);
        if new_top > old_top {
            // Refuse to grow over another mapping, as Linux does.
            if p.vm.vmas().iter().any(|v| v.start < new_top && v.end > old_top) {
                return p.brk_cur as isize;
            }
            if p.vm.map_anon(old_top, new_top - old_top, PROT_READ | PROT_WRITE, 0x2, "brk").is_err() {
                return p.brk_cur as isize;
            }
        } else if new_top < old_top {
            p.vm.unmap_range(new_top, old_top);
        }
        p.brk_cur = addr;
        addr as isize
    })
}
