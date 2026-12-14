//! brk(2), x86-64 syscall 12. Linux: https://man7.org/linux/man-pages/man2/brk.2.html
//!
//! `brk(0)` returns the current program break. `brk(addr)` moves the break to
//! `addr` and returns it; an `addr` below the initial break leaves it
//! unchanged and returns the current break, as Linux does. Growing maps the
//! pages covering `[old_break, addr)` as anonymous writable zeroed memory.
//! A grow can re-map a page that an earlier brk already mapped (after a
//! shrink), so the leaf is replaced and the TLB entry for that page is
//! invalidated; otherwise the CPU would keep using the stale frame.

use crate::mm::frame::{alloc_frame, FRAME_SIZE};
use crate::mm::pagetable::PageFlags;
use crate::proc;
use crate::syscall::Args;

/// Invalidate every cached translation by reloading CR3. The grow can re-map a
/// page an earlier brk already mapped, so a stale TLB entry would otherwise
/// keep resolving to the old frame.
#[inline]
fn reload_cr3() {
    // SAFETY: read CR3 then write it back; no side effects beyond the flush.
    unsafe {
        let mut cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nomem, nostack, preserves_flags));
    }
}

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    proc::with(|p| {
        if addr == 0 {
            return p.brk_cur as isize;
        }
        if addr < p.brk_start {
            // Below the initial break: Linux leaves the break unchanged.
            return p.brk_cur as isize;
        }
        if addr > p.brk_cur {
            // Grow: map every page covering [brk_cur, addr) as zeroed RW.
            // Linux grows by mapping [PAGE_ALIGN(old_brk), new_brk); the
            // partial page below the old break is already mapped and keeps its
            // contents, so it is left alone here.
            let mut va = (p.brk_cur + FRAME_SIZE - 1) & !(FRAME_SIZE - 1);
            let end = (addr + FRAME_SIZE - 1) & !(FRAME_SIZE - 1);
            while va < end {
                let Some(frame) = alloc_frame() else {
                    return p.brk_cur as isize; // out of frames: leave unchanged
                };
                if p.aspace.map_page(va, frame, PageFlags::READ_WRITE).is_err() {
                    return p.brk_cur as isize;
                }
                unsafe { core::ptr::write_bytes(va as *mut u8, 0, FRAME_SIZE) };
                va += FRAME_SIZE;
            }
            reload_cr3();
        }
        p.brk_cur = addr;
        p.brk_cur as isize
    })
}