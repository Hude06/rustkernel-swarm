//! Kernel heap: a first-fit free list backed by a bump allocator over physical
//! frames.
//!
//! Every block carries a 16-byte header (`[next][size]`); the low bit of the
//! size word marks an in-use block. Freed blocks are linked onto a free list;
//! `alloc` first-fits and splits, falling back to bumping fresh frames when the
//! list has nothing suitable. There is no coalescing, so fragmentation grows
//! with churn -- fine for a kernel that allocates a little and keeps it.
//!
//! Blocks are kept 16-byte aligned, so the data pointer (block + 16) is 16-byte
//! aligned and satisfies every `align <= 16` request. Larger alignments are
//! honoured by shifting the block forward in the bump path; the free list only
//! reuses a block whose data already meets the requested alignment.
//!
//! This toolchain's `GlobalAlloc` methods take `&self`, so the heap state lives
//! behind `UnsafeCell`s. That is sound while the kernel is single-threaded; a
//! lock belongs here once interrupts or SMP arrive.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use crate::mm::frame::{alloc_frame, dealloc_frame, FRAME_SIZE, PhysFrame};

/// Bytes of metadata kept ahead of every block's data.
const HEADER: usize = 16;
/// Smallest block worth splitting a free block in two.
const MIN_BLOCK: usize = 32;
/// Low bit of a block's size word: set while the block is allocated.
const ALLOCATED: usize = 1;

#[inline]
fn align_up(x: usize, a: usize) -> usize {
    x.div_ceil(a) * a
}

#[inline]
unsafe fn rd(a: usize) -> usize {
    core::ptr::read_volatile(a as *const usize)
}
#[inline]
unsafe fn wr(a: usize, v: usize) {
    core::ptr::write_volatile(a as *mut usize, v);
}

pub struct KernelHeap {
    /// Head of the free list (block address), 0 when empty.
    head: UnsafeCell<usize>,
    /// Next bump address within the current frame region.
    bump: UnsafeCell<usize>,
    /// End of the current frame region.
    bump_end: UnsafeCell<usize>,
}

impl KernelHeap {
    pub const fn new() -> Self {
        Self {
            head: UnsafeCell::new(0),
            bump: UnsafeCell::new(0),
            bump_end: UnsafeCell::new(0),
        }
    }
}

unsafe impl GlobalAlloc for KernelHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(1);
        let size = layout.size().max(1);
        let need = HEADER + align_up(size, 16);

        // First-fit over the free list.
        let head: *mut usize = self.head.get();
        let mut prev: usize = 0;
        let mut cur = *head;
        while cur != 0 {
            let next = rd(cur);
            let bs = rd(cur + 8) & !ALLOCATED;
            let data_ok = (cur + HEADER) % align == 0;
            if data_ok && bs >= need {
                // Unlink `cur`.
                if prev == 0 {
                    *head = next;
                } else {
                    wr(prev, next);
                }
                let rem = bs - need;
                if rem >= MIN_BLOCK {
                    // Split: front becomes the allocation, tail returns to the list.
                    wr(cur + 8, need | ALLOCATED);
                    let r = cur + need;
                    wr(r, *head);
                    wr(r + 8, rem);
                    *head = r;
                } else {
                    wr(cur + 8, bs | ALLOCATED);
                }
                return (cur + HEADER) as *mut u8;
            }
            prev = cur;
            cur = next;
        }

        // Requests above one frame: the free list above may still serve them,
        // otherwise bump a physically contiguous run of frames.
        if need > FRAME_SIZE {
            const MAX_RUN: usize = 64; // 256 KiB per allocation
            if need > MAX_RUN * FRAME_SIZE {
                return core::ptr::null_mut();
            }
            let mut got = [0usize; MAX_RUN];
            for _ in 0..32 {
                let first = match alloc_frame() {
                    Some(f) => f.addr(),
                    None => return core::ptr::null_mut(),
                };
                got[0] = first;
                let mut n = 1;
                let mut end = first + FRAME_SIZE;
                let mut ok = true;
                while end - first < need {
                    match alloc_frame() {
                        Some(f) if f.addr() == end => {
                            got[n] = f.addr();
                            n += 1;
                            end += FRAME_SIZE;
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    // The run's tail (under one frame) is left unused; the next
                    // allocation starts a fresh region.
                    *self.bump.get() = 0;
                    *self.bump_end.get() = 0;
                    wr(first + 8, need | ALLOCATED);
                    return (first + HEADER) as *mut u8;
                }
                for &a in &got[..n] {
                    dealloc_frame(PhysFrame(a));
                }
            }
            return core::ptr::null_mut();
        }

        let bump: *mut usize = self.bump.get();
        let bump_end: *mut usize = self.bump_end.get();
        let mut b = *bump;
        let off = (b + HEADER) % align;
        if off != 0 {
            b += align - off;
        }
        if b + need > *bump_end {
            let frame = match alloc_frame() {
                Some(f) => f,
                None => return core::ptr::null_mut(),
            };
            *bump = frame.addr();
            *bump_end = frame.addr() + FRAME_SIZE;
            b = *bump;
            let off = (b + HEADER) % align;
            if off != 0 {
                b += align - off;
            }
        }
        *bump = b + need;
        wr(b + 8, need | ALLOCATED);
        (b + HEADER) as *mut u8
    }

    unsafe fn dealloc(&self, p: *mut u8, _layout: Layout) {
        let head: *mut usize = self.head.get();
        let b = (p as usize).wrapping_sub(HEADER);
        let size = rd(b + 8) & !ALLOCATED;
        wr(b, *head);
        wr(b + 8, size);
        *head = b;
    }
}

// Single-threaded kernel: the heap is only ever touched through `&KernelHeap`
// on this static, so sharing it across the (nonexistent) thread boundary is
// safe for now.
unsafe impl Sync for KernelHeap {}

#[global_allocator]
static ALLOCATOR: KernelHeap = KernelHeap::new();