//! Physical frame allocator: a bitmap over 4 KiB frames.
//!
//! The boot page tables identity-map the first 4 GiB (see `crate::boot`), so
//! only frames below that limit are reachable and are ever handed out. Frames
//! are marked free from the loader's memory map, and the kernel image plus the
//! loader's own structures are reserved again afterwards.
//!
//! Single-threaded: there are no interrupts or SMP yet, so the unsynchronized
//! global is sound. A lock belongs here once that changes.

use crate::boot::{BootInfo, MemMapEntry, ModListEntry, StartInfo};
use core::mem::size_of;

/// Size of one physical frame.
pub const FRAME_SIZE: usize = 4096;

/// Highest physical address the kernel can currently reach: the boot page
/// tables map 0..4 GiB with 2 MiB pages, so frames above this are never used.
pub const MAX_PHYS: usize = 4 << 30;

const MAX_FRAMES: usize = MAX_PHYS / FRAME_SIZE;
const BITS_WORDS: usize = MAX_FRAMES / 64;

/// A physical frame: the (4 KiB aligned) physical address of one frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PhysFrame(pub usize);

impl PhysFrame {
    #[inline]
    pub fn addr(self) -> usize {
        self.0
    }
    #[inline]
    pub fn index(self) -> usize {
        self.0 / FRAME_SIZE
    }
}

/// A half-open physical address range `[start, end)` to keep off the free list.
#[derive(Clone, Copy)]
pub struct Region(pub usize, pub usize);

pub struct FrameAllocator {
    bitmap: [u64; BITS_WORDS],
    /// Frames that live in usable memory and are below `MAX_PHYS`.
    total: usize,
    /// Frames currently available.
    free: usize,
    /// Word to start scanning from, so repeated allocations stay cheap.
    hint: usize,
}

impl FrameAllocator {
    pub const fn new() -> Self {
        Self {
            bitmap: [0; BITS_WORDS],
            total: 0,
            free: 0,
            hint: 0,
        }
    }

    #[inline]
    fn used(&self, idx: usize) -> bool {
        self.bitmap[idx / 64] & (1u64 << (idx % 64)) != 0
    }

    #[inline]
    fn set(&mut self, idx: usize, used: bool) {
        let mask = 1u64 << (idx % 64);
        let was_free = self.bitmap[idx / 64] & mask == 0;
        if used {
            self.bitmap[idx / 64] |= mask;
        } else {
            self.bitmap[idx / 64] &= !mask;
        }
        let is_free = self.bitmap[idx / 64] & mask == 0;
        if !was_free && is_free {
            self.free += 1;
        } else if was_free && !is_free {
            self.free -= 1;
        }
    }

    /// Mark every frame touched by `[start, end)` as used.
    pub fn reserve(&mut self, start: usize, end: usize) {
        let s = start / FRAME_SIZE;
        let e = ((end + FRAME_SIZE - 1) / FRAME_SIZE).min(MAX_FRAMES);
        for i in s..e {
            self.set(i, true);
        }
    }

    /// Build the allocator from the loader's memory map, re-reserving `reserved`.
    ///
    /// # Safety
    /// `info` must outlive the allocator (its slices are borrowed, not copied)
    /// and describe real physical memory.
    pub unsafe fn init(&mut self, info: &BootInfo, reserved: &[Region]) {
        self.bitmap = [u64::MAX; BITS_WORDS];
        self.total = 0;
        self.free = 0;
        self.hint = 0;

        // Free every usable frame the loader reported, below MAX_PHYS.
        for e in info.memmap.iter() {
            if e.kind != 1 {
                continue;
            }
            let start = e.addr as usize;
            let end = match e.addr.checked_add(e.size) {
                Some(v) => v as usize,
                None => usize::MAX,
            };
            let s = (start / FRAME_SIZE).min(MAX_FRAMES);
            let en = (((end + FRAME_SIZE - 1) / FRAME_SIZE).min(MAX_FRAMES)).max(s);
            for i in s..en {
                if self.used(i) {
                    self.set(i, false);
                    self.total += 1;
                }
            }
        }

        // Put the kernel image and the loader's structures back.
        for r in reserved {
            self.reserve(r.0, r.1);
        }
    }

    /// Remove one free frame from service, or `None` when memory is exhausted.
    pub fn alloc_frame(&mut self) -> Option<PhysFrame> {
        if self.free == 0 {
            return None;
        }
        let mut w = self.hint;
        for _ in 0..BITS_WORDS {
            let word = self.bitmap[w];
            if word != u64::MAX {
                let idx = w * 64 + (!word).trailing_zeros() as usize;
                self.set(idx, true);
                self.hint = w;
                return Some(PhysFrame(idx * FRAME_SIZE));
            }
            w = (w + 1) % BITS_WORDS;
        }
        None
    }

    /// Hand out `count` physically contiguous free frames, or `None` when no
    /// such run exists. Scans the bitmap for the first run of `count`
    /// *adjacent* free bits and marks the whole run used in one pass, so no
    /// frame is ever allocated-then-released (a take-one-and-retry loop would
    /// leak the stray frames and, since `alloc_frame` takes the lowest free
    /// bit, would keep coming back to the same run).
    pub fn alloc_contig(&mut self, count: usize) -> Option<PhysFrame> {
        // Zero frames is not an allocation: hand back nothing rather than a
        // frame that was never checked or marked.
        if count == 0 || count > MAX_FRAMES || self.free < count {
            return None;
        }
        let mut run = 0usize;
        let mut run_start = 0usize;
        let mut w = self.hint;
        for _ in 0..BITS_WORDS {
            let mut word = !self.bitmap[w]; // 1 bit = frame free
            while word != 0 {
                let t = word.trailing_zeros();
                word &= word - 1;
                let idx = w * 64 + t as usize;
                // A run only counts while its bits are adjacent: a free bit
                // that does not follow the previous one restarts the run here.
                // (Used frames in between are skipped over, not stepped into.)
                if run == 0 || idx != run_start + run {
                    run_start = idx;
                    run = 0;
                }
                run += 1;
                if run == count {
                    let first = PhysFrame(run_start * FRAME_SIZE);
                    for i in 0..count {
                        self.set(run_start + i, true);
                    }
                    self.hint = run_start / 64;
                    return Some(first);
                }
            }
            w = (w + 1) % BITS_WORDS;
        }
        None
    }

    /// Return a frame to the free list. Frames are never double-freed here;
    /// passing an already-free frame is ignored.
    pub fn dealloc_frame(&mut self, f: PhysFrame) {
        let idx = f.index();
        if idx < MAX_FRAMES && self.used(idx) {
            self.set(idx, false);
        }
    }

    pub fn free_frames(&self) -> usize {
        self.free
    }
    pub fn total_frames(&self) -> usize {
        self.total
    }
}

static mut FRAME_ALLOCATOR: FrameAllocator = FrameAllocator::new();

/// The process-wide frame allocator.
pub fn frames() -> &'static mut FrameAllocator {
    unsafe { &mut *core::ptr::addr_of_mut!(FRAME_ALLOCATOR) }
}

#[inline]
pub fn alloc_frame() -> Option<PhysFrame> {
    frames().alloc_frame()
}

#[inline]
pub fn dealloc_frame(f: PhysFrame) {
    frames().dealloc_frame(f)
}

/// The physical address of the boot PML4: the kernel's current page table.
pub fn boot_pml4() -> PhysFrame {
    extern "C" {
        static boot_pml4: [u64; 512];
    }
    PhysFrame(core::ptr::addr_of!(boot_pml4) as usize)
}

/// Upper bound on the reserved regions below (kernel image, start_info,
/// memmap, initrd, cmdline, modlist).
pub const MAX_RESERVED: usize = 8;

/// The regions that must not be handed out: the kernel image and everything
/// the loader gave us that we still borrow (`BootInfo` points into these).
/// Fills `out` and returns how many regions were written. Runs before the
/// heap exists, so it must not allocate.
pub fn reserved_regions(info: &BootInfo, start_info_paddr: u64, out: &mut [Region; MAX_RESERVED]) -> usize {
    let mut n = 0;
    let mut push = |r: Region| {
        if n < out.len() {
            out[n] = r;
            n += 1;
        }
    };

    // The whole kernel image, including .bss and the boot page tables.
    extern "C" {
        static __kernel_start: u8;
        static __kernel_end: u8;
    }
    let ks = core::ptr::addr_of!(__kernel_start) as usize;
    let ke = core::ptr::addr_of!(__kernel_end) as usize;
    push(Region(ks, ke));

    // The PVH start_info itself.
    push(Region(
        start_info_paddr as usize,
        start_info_paddr as usize + size_of::<StartInfo>(),
    ));

    // The memory map, the initramfs and the module list we borrowed.
    let mm = info.memmap.as_ptr() as usize;
    push(Region(mm, mm + info.memmap.len() * size_of::<MemMapEntry>()));
    if let Some(initrd) = info.initrd {
        let p = initrd.as_ptr() as usize;
        push(Region(p, p + initrd.len()));
    }
    let cl = info.cmdline.as_ptr() as usize;
    push(Region(cl, cl + info.cmdline.len() + 1));
    if start_info_paddr != 0 {
        let si = unsafe { &*(start_info_paddr as *const StartInfo) };
        if si.modlist_paddr != 0 {
            push(Region(
                si.modlist_paddr as usize,
                si.modlist_paddr as usize + size_of::<ModListEntry>(),
            ));
        }
    }

    n
}