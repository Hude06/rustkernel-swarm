//! Virtual memory areas (VMAs) and demand paging.
//!
//! Each user address space owns a sorted list of VMAs describing its
//! mappings: `[start, end)`, permissions and a backing (anonymous memory for
//! now; file-backed mappings come with `mmap`). A page fault on an address
//! inside an anonymous VMA fills the page on demand with a zeroed frame;
//! faults outside any VMA, or violating its permissions, are reported as
//! unresolvable.
//!
//! `VmaSpace::find_free_range` picks an unmapped range top-down below a hint,
//! the way Linux's `mmap` does, so `brk`, `mmap`, `munmap` and `mprotect`
//! (later tasks) can build on this.

extern crate alloc;

use alloc::vec::Vec;
use crate::mm::frame::{alloc_frame, FRAME_SIZE};
use crate::mm::pagetable::{AddressSpace, PageFlags};

/// Linux `mmap` protection bits, kept as raw bits so the syscall layer can
/// pass them straight through.
pub const PROT_READ: u64 = 1;
pub const PROT_WRITE: u64 = 2;
pub const PROT_EXEC: u64 = 4;

/// Linux `mmap` flags we care about.
pub const MAP_ANONYMOUS: u64 = 0x20;
pub const MAP_FIXED: u64 = 0x10;

/// What backs a VMA's pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VmaBacking {
    /// Demand-paged anonymous memory: pages are zeroed frames, filled on fault.
    Anonymous,
    /// A region of a file, identified by its in-memory node index (VFS comes
    /// later); `offset` is the file offset of `start`.
    File { node: usize, offset: u64 },
}

/// One mapping: `[start, end)`, permissions and backing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Vma {
    pub start: usize,
    pub end: usize,
    /// Raw protection bits (`PROT_*`); the page-table flags are derived.
    pub prot: u64,
    /// Raw `mmap` flags (`MAP_*`).
    pub flags: u64,
    pub backing: VmaBacking,
    /// The name, for diagnostics only.
    pub name: &'static str,
}

impl Vma {
    /// Page-table flags for `prot`: user-visible, plus WRITE when allowed,
    /// plus NO_EXECUTE unless executable.
    fn page_flags(&self) -> PageFlags {
        let mut f = PageFlags::USER;
        if self.prot & PROT_WRITE != 0 {
            f = PageFlags::from_bits(f.bits() | PageFlags::WRITE.bits());
        }
        if self.prot & PROT_EXEC == 0 {
            f = PageFlags::from_bits(f.bits() | PageFlags::NO_EXECUTE.bits());
        }
        f
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum VmaError {
    /// Range not page-aligned or empty.
    BadRange,
    /// The frame allocator ran out.
    OutOfFrames,
    /// A `MAP_FIXED` mapping would collide with an existing VMA.
    Collides,
}

/// An address space plus its sorted VMA list.
pub struct VmaSpace {
    space: AddressSpace,
    // Kept sorted by `start`; no two VMAs overlap.
    vmas: Vec<Vma>,
}

impl VmaSpace {
    /// A fresh user space with an empty VMA list.
    pub fn new() -> Result<VmaSpace, VmaError> {
        AddressSpace::new_user()
            .map(|space| VmaSpace { space, vmas: Vec::new() })
            .map_err(|_| VmaError::OutOfFrames)
    }

    #[inline]
    pub fn space(&self) -> &AddressSpace {
        &self.space
    }
    #[inline]
    pub fn space_mut(&mut self) -> &mut AddressSpace {
        &mut self.space
    }

    /// The VMA containing `addr`, or `None`.
    pub fn find(&self, addr: usize) -> Option<&Vma> {
        self.vmas.iter().find(|v| addr >= v.start && addr < v.end)
    }

    /// The first VMA at or after `addr`, or `None` (Linux's `find_vma`).
    pub fn find_ge(&self, addr: usize) -> Option<&Vma> {
        self.vmas.iter().find(|v| v.end > addr)
    }

    /// Insert `vma`, splitting any VMA it overlaps. Overlapping VMAs that end
    /// up adjacent with identical prot/flags/backing are merged.
    pub fn insert(&mut self, vma: Vma) -> Result<(), VmaError> {
        if vma.start >= vma.end || vma.start & (FRAME_SIZE - 1) != 0 || vma.end & (FRAME_SIZE - 1) != 0 {
            return Err(VmaError::BadRange);
        }
        // Split overlapping VMAs at the boundaries of `vma`.
        let mut i = 0;
        while i < self.vmas.len() {
            let v = self.vmas[i];
            if v.end <= vma.start {
                i += 1;
                continue;
            }
            if v.start >= vma.end {
                break;
            }
            // Overlap: split `v` into up to three pieces around `vma`.
            let mut pieces = Vec::new();
            if v.start < vma.start {
                pieces.push(Vma { start: v.start, end: vma.start, ..v });
            }
            if v.end > vma.end {
                pieces.push(Vma { start: vma.end, end: v.end, ..v });
            }
            self.vmas.splice(i..i + 1, pieces);
            // Re-check from the same index: the tail piece may overlap too.
            if i < self.vmas.len() && self.vmas[i].end > vma.end {
                continue;
            }
            i += 1;
        }
        self.vmas.push(vma);
        self.vmas.sort_by_key(|v| v.start);
        self.merge_adjacent();
        Ok(())
    }

    /// Merge adjacent VMAs with identical prot/flags/backing.
    fn merge_adjacent(&mut self) {
        let mut i = 0;
        while i + 1 < self.vmas.len() {
            let (a, b) = (self.vmas[i], self.vmas[i + 1]);
            if a.end == b.start && a.prot == b.prot && a.flags == b.flags && a.backing == b.backing {
                self.vmas[i].end = b.end;
                self.vmas.remove(i + 1);
            } else {
                i += 1;
            }
        }
    }

    /// Remove the VMA(s) covering `[start, end)`, unmapping their pages.
    /// Returns false if the range is not covered by exactly whole VMAs.
    pub fn remove(&mut self, start: usize, end: usize) -> bool {
        if start >= end || start & (FRAME_SIZE - 1) != 0 || end & (FRAME_SIZE - 1) != 0 {
            return false;
        }
        let covering: Vec<Vma> = self
            .vmas
            .iter()
            .filter(|v| v.start >= start && v.end <= end)
            .copied()
            .collect();
        if covering.is_empty() {
            return false;
        }
        let covered: usize = covering.iter().map(|v| v.end - v.start).sum();
        if covered != end - start {
            return false;
        }
        for v in &covering {
            let mut a = v.start;
            while a < v.end {
                self.space.unmap_page(a).ok();
                a += FRAME_SIZE;
            }
        }
        self.vmas.retain(|v| v.end <= start || v.start >= end);
        true
    }

    /// Change the protection of `[start, end)`, splitting VMAs as needed.
    /// Returns false if the range is not fully covered.
    pub fn mprotect(&mut self, start: usize, end: usize, prot: u64) -> bool {
        if start >= end || start & (FRAME_SIZE - 1) != 0 || end & (FRAME_SIZE - 1) != 0 {
            return false;
        }
        let covered: usize = self
            .vmas
            .iter()
            .filter(|v| v.start >= start && v.end <= end)
            .map(|v| v.end - v.start)
            .sum();
        let straddles = self
            .vmas
            .iter()
            .any(|v| (v.start < start && v.end > start) || (v.start < end && v.end > end));
        if covered != end - start || straddles {
            return false;
        }
        for v in self.vmas.iter_mut() {
            if v.start >= start && v.end <= end {
                v.prot = prot;
            }
        }
        // Re-apply the new permissions to the pages already mapped.
        let changed: Vec<Vma> = self
            .vmas
            .iter()
            .filter(|v| v.start >= start && v.end <= end)
            .copied()
            .collect();
        for v in changed {
            let mut a = v.start;
            while a < v.end {
                if let Some(f) = self.space.translate(a) {
                    self.space.map_page(a, f, v.page_flags()).ok();
                }
                a += FRAME_SIZE;
            }
        }
        true
    }

    /// Find an unmapped range of `len` bytes, top-down below `hint` (Linux's
    /// `mmap_base` behaviour): the highest gap that fits, at least `len`,
    /// between the lowest VMA and `hint`. Returns `None` if nothing fits.
    pub fn find_free_range(&self, len: usize, hint: usize) -> Option<usize> {
        if len == 0 || len & (FRAME_SIZE - 1) != 0 {
            return None;
        }
        // Search downward from the hint in page steps, but skip whole spans
        // quickly: candidate gaps are between VMAs.
        let lowest = self.vmas.iter().map(|v| v.start).min().unwrap_or(0);
        let mut gap_end = hint; // exclusive upper bound of the candidate gap
        // Walk VMAs from the top down; the gap below each VMA is a candidate.
        // Keep the highest gap that fits.
        let mut candidate: Option<usize> = None;
        for v in self.vmas.iter().rev() {
            if v.end >= hint {
                continue;
            }
            if candidate.is_none() && gap_end - v.end >= len {
                candidate = Some(v.end);
            }
            gap_end = v.start;
        }
        // The gap below the lowest VMA (or below the hint if there are no VMAs).
        if candidate.is_none() && gap_end >= lowest && gap_end - lowest >= len {
            candidate = Some(lowest);
        }
        candidate
    }

    /// Map `len` bytes of anonymous memory at `addr` (page-aligned), filling
    /// no pages: they arrive on fault.
    pub fn map_anonymous(&mut self, addr: usize, len: usize, prot: u64) -> Result<(), VmaError> {
        if len == 0 || len & (FRAME_SIZE - 1) != 0 {
            return Err(VmaError::BadRange);
        }
        self.insert(Vma {
            start: addr,
            end: addr + len,
            prot,
            flags: MAP_ANONYMOUS,
            backing: VmaBacking::Anonymous,
            name: "anon",
        })
    }
}
// --- the page-fault entry point -----------------------------------------

use core::sync::atomic::{AtomicBool, Ordering};

/// The address space faults are resolved against, once set by the process
/// layer. Single-threaded for now; a lock belongs here with scheduling.
static mut CURRENT: Option<*mut VmaSpace> = None;
/// Set while the boot-time self-test runs, so the fault path can report.
static IN_SELFTEST: AtomicBool = AtomicBool::new(false);

/// Install `space` as the one faults are resolved against.
pub fn set_current(space: &'static VmaSpace) {
    // SAFETY: single-threaded; no fault can run concurrently.
    unsafe { CURRENT = Some(space as *const VmaSpace as *mut VmaSpace) };
}

/// x86-64 page-fault error-code bits.
const EC_PRESENT: u64 = 1 << 0;
const EC_WRITE: u64 = 1 << 1;
const EC_USER: u64 = 1 << 2;

/// Resolve a page fault at `addr` (the faulting address, from CR2) with the
/// CPU's error code. Returns true when the fault is handled (the page was
/// filled and the instruction can be retried), false when it is fatal.
///
/// Rules, as Linux applies them: the address must lie in a VMA; a not-present
/// fault on an anonymous VMA fills a zeroed frame; a write fault needs WRITE
/// permission; a user-mode fault needs the USER bit.
pub fn handle_page_fault(addr: usize, error_code: u64) -> bool {
    // SAFETY: single-threaded; CURRENT is only set before faults are taken.
    let space = unsafe { CURRENT.map(|p| &mut *p) };
    let Some(space) = space else {
        return crate::proc::try_with(|p| p.vm.fault(addr, error_code)).unwrap_or(false);
    };
    space.fault(addr, error_code)
}

impl VmaSpace {
    /// Resolve a fault at `addr` against this space (see `handle_page_fault`).
    pub fn fault(&mut self, addr: usize, error_code: u64) -> bool {
    let space = self;
    let page = addr & !(FRAME_SIZE - 1);
    let Some(vma) = space.find(page).copied() else { return false };
    if error_code & EC_PRESENT != 0 && error_code & EC_WRITE != 0 && vma.prot & PROT_WRITE == 0 {
        return false; // write to a read-only mapping
    }
    if error_code & EC_USER != 0 && !vma.page_flags().contains(PageFlags::USER) {
        return false;
    }
    match vma.backing {
        VmaBacking::Anonymous => {
            if error_code & EC_PRESENT != 0 {
                return true; // page present; permissions already checked above
            }
            let Some(frame) = alloc_frame() else { return false };
            unsafe {
                for i in (0..FRAME_SIZE).step_by(8) {
                    core::ptr::write_volatile((frame.addr() + i) as *mut u64, 0);
                }
            }
            let r = space
                .space_mut()
                .map_page(page, frame, vma.page_flags());
            r.is_ok()
        }
        VmaBacking::File { .. } => false, // file-backed pages come with the VFS
    }
    }
}

/// True while the boot-time self-test is running (the fault handler uses it
/// for diagnostics).
pub fn in_selftest() -> bool {
    IN_SELFTEST.load(Ordering::SeqCst)
}

// --- boot-time self-test ---------------------------------------------------

/// Exercise the VMA list and demand paging, printing one line per check.
/// Returns the number of checks that passed.
pub fn selftest() -> usize {
    IN_SELFTEST.store(true, Ordering::SeqCst);
    let mut pass = 0;
    let mut ok = |cond: bool| {
        if cond {
            pass += 1;
        }
    };

    // A private space in a high-ish range that stays clear of the kernel's
    // identity-mapped half used by other self-tests.
    const BASE: usize = 0x0010_0000; // 1 MiB
    let mut vs = match VmaSpace::new() {
        Ok(v) => v,
        Err(_) => {
            crate::println!("rustkernel: vma: no address space for self-test");
            IN_SELFTEST.store(false, Ordering::SeqCst);
    // SAFETY: single-threaded; the self-test's space is about to be dropped.
    unsafe { CURRENT = None };
            return 0;
        }
    };

    // 1. insert + sorted lookup
    vs.map_anonymous(BASE, 3 * FRAME_SIZE, PROT_READ | PROT_WRITE).ok();
    let c1 = vs.find(BASE).is_some() && vs.find(BASE + 2 * FRAME_SIZE).is_some() && vs.find(BASE + 3 * FRAME_SIZE).is_none();
    ok(c1);

    // 2. partial overlap splits the existing VMA
    vs.map_anonymous(BASE + FRAME_SIZE, FRAME_SIZE, PROT_READ).ok();
    let c2 = vs.vmas_len() == 3
        && vs.find(BASE).map(|v| v.prot).is_some_and(|p| p & PROT_WRITE != 0)
        && vs.find(BASE + FRAME_SIZE).map(|v| v.prot).is_some_and(|p| p & PROT_WRITE == 0)
        && vs.find(BASE + 2 * FRAME_SIZE).map(|v| v.prot).is_some_and(|p| p & PROT_WRITE != 0);
    ok(c2);

    // 3. adjacent identical VMAs merge on insert
    vs.map_anonymous(BASE + 2 * FRAME_SIZE, FRAME_SIZE, PROT_READ).ok();
    let c3 = vs.vmas_len() == 2 && vs.find(BASE + 2 * FRAME_SIZE).map(|v| v.prot).is_some_and(|p| p & PROT_WRITE == 0);
    ok(c3);

    // 4. top-down free-range search lands below the hint, above the VMAs
    let c4a = vs.find_free_range(FRAME_SIZE, BASE + 64 * FRAME_SIZE) == Some(BASE + 3 * FRAME_SIZE);
    let c4b = vs.find_free_range(4 * FRAME_SIZE, BASE + FRAME_SIZE).is_none();
    ok(c4a);
    ok(c4b);

    // 5. demand paging: a fault on an untouched anonymous page fills a
    //    zeroed, writable frame. Activate the space so the reads below go
    //    through its page tables.
    set_current(vs_ref(&mut vs));
    vs.space().activate();
    let va = BASE + FRAME_SIZE; // the read-only piece: write fault must fail
    let ro_ok = !handle_page_fault(va, EC_PRESENT | EC_WRITE | EC_USER);
    let va2 = BASE; // the read-write piece
    let fill_ok = handle_page_fault(va2, EC_USER) // not-present, user read
        && vs.space().translate(va2).is_some()
        && unsafe { core::ptr::read_volatile(va2 as *const u64) } == 0;
    let write_ok = unsafe {
        core::ptr::write_volatile(va2 as *mut u64, 0xabcd);
        core::ptr::read_volatile(va2 as *const u64)
    } == 0xabcd;
    ok(ro_ok && fill_ok && write_ok);
    AddressSpace::kernel().activate();

    // 6. faults outside any VMA are fatal; mprotect flips permissions
    let outside = !handle_page_fault(BASE + 100 * FRAME_SIZE, EC_USER);
    let mpr = vs.mprotect(BASE, BASE + 3 * FRAME_SIZE, PROT_READ);
    let pf = handle_page_fault(BASE, EC_PRESENT | EC_WRITE | EC_USER);
    let mp = mpr && !pf;
    ok(outside);
    ok(mp);

    crate::println!("rustkernel: vma self-test {pass}/8 {}", if pass == 8 { "PASSED" } else { "FAILED" });
    IN_SELFTEST.store(false, Ordering::SeqCst);
    // SAFETY: single-threaded; the self-test's space is about to be dropped.
    unsafe { CURRENT = None };
    pass
}

/// Helper: hand the static reference the fault path needs. `VmaSpace::new`
/// gives an owned space; the self-test keeps it on the stack, so leak it into
/// a 'static reference (the space lives until reboot anyway).
fn vs_ref(v: &mut VmaSpace) -> &'static VmaSpace {
    // SAFETY: the space outlives every fault taken during the self-test;
    // leaking one small object at boot is fine.
    unsafe { &*(&*v as *const VmaSpace) }
}

impl VmaSpace {
    /// Number of VMAs (for the self-test).
    pub fn vmas_len(&self) -> usize {
        self.vmas.len()
    }
}

// --- process-level operations: munmap, mprotect, fork, teardown ----------

impl VmaSpace {
    /// All VMAs, lowest first.
    pub fn vmas(&self) -> &[Vma] {
        &self.vmas
    }

    /// Unmap `[start, end)` (page-aligned): free every user page in it and
    /// cut the VMAs that overlap it, as `munmap` does. Unmapped holes are fine.
    pub fn unmap_range(&mut self, start: usize, end: usize) {
        if start >= end {
            return;
        }
        let mut cut = Vec::new();
        for v in &self.vmas {
            if v.end <= start || v.start >= end {
                cut.push(*v);
                continue;
            }
            if v.start < start {
                cut.push(Vma { end: start, ..*v });
            }
            if v.end > end {
                cut.push(Vma { start: end, ..*v });
            }
            let mut a = v.start.max(start);
            while a < v.end.min(end) {
                if let Some((f, _)) = self.space.translate_user(a) {
                    self.space.unmap_page(a).ok();
                    crate::mm::frame::dealloc_frame(f);
                }
                a += FRAME_SIZE;
            }
        }
        self.vmas = cut;
        self.space.flush();
    }

    /// Map `[start, start + len)` as demand-paged anonymous memory with
    /// `prot`, replacing whatever was there (MAP_FIXED semantics).
    pub fn map_anon(&mut self, start: usize, len: usize, prot: u64, flags: u64, name: &'static str) -> Result<(), VmaError> {
        if len == 0 || start & (FRAME_SIZE - 1) != 0 || len & (FRAME_SIZE - 1) != 0 {
            return Err(VmaError::BadRange);
        }
        self.unmap_range(start, start + len);
        self.insert(Vma { start, end: start + len, prot, flags: flags | MAP_ANONYMOUS, backing: VmaBacking::Anonymous, name })
    }

    /// Back every page of `[start, end)` that lies in a VMA with a zeroed
    /// frame now, instead of on first touch. Returns false when out of frames.
    pub fn populate(&mut self, start: usize, end: usize) -> bool {
        let mut a = start & !(FRAME_SIZE - 1);
        while a < end {
            if self.space.translate_user(a).is_none() {
                if self.find(a).is_some() && !self.fault(a, 0) {
                    return false;
                }
            }
            a += FRAME_SIZE;
        }
        true
    }

    /// The kernel-visible address of the byte at user address `va`, if its
    /// page is mapped (the frame is reachable through the identity map).
    pub fn kernel_addr(&self, va: usize) -> Option<usize> {
        self.space
            .translate_user(va & !(FRAME_SIZE - 1))
            .map(|(f, _)| f.addr() + (va & (FRAME_SIZE - 1)))
    }

    /// Change the protection of `[start, end)` as `mprotect` does: every page
    /// in it must be mapped (`Err(())` -> ENOMEM otherwise); VMAs are split
    /// at the edges and present pages get the new permissions.
    pub fn protect(&mut self, start: usize, end: usize, prot: u64) -> Result<(), ()> {
        // Coverage check: the VMAs must tile [start, end) without holes.
        let mut at = start;
        for v in &self.vmas {
            if v.end <= at || v.start >= end {
                continue;
            }
            if v.start > at {
                return Err(());
            }
            at = v.end;
            if at >= end {
                break;
            }
        }
        if at < end {
            return Err(());
        }
        let mut out = Vec::new();
        for v in &self.vmas {
            if v.end <= start || v.start >= end {
                out.push(*v);
                continue;
            }
            if v.start < start {
                out.push(Vma { end: start, ..*v });
            }
            out.push(Vma { start: v.start.max(start), end: v.end.min(end), prot, ..*v });
            if v.end > end {
                out.push(Vma { start: end, ..*v });
            }
        }
        self.vmas = out;
        self.merge_adjacent();
        let mut a = start;
        while a < end {
            if let Some((f, _)) = self.space.translate_user(a) {
                let flags = self.find(a).map(|v| v.page_flags()).unwrap_or(PageFlags::USER);
                self.space.map_page(a, f, flags).ok();
            }
            a += FRAME_SIZE;
        }
        self.space.flush();
        Ok(())
    }

    /// A copy of this space for `fork`: same VMAs, and a private copy of
    /// every page that is present now.
    pub fn fork(&self) -> Result<VmaSpace, VmaError> {
        let mut child = VmaSpace::new()?;
        child.vmas = self.vmas.clone();
        for v in &self.vmas {
            let mut a = v.start;
            while a < v.end {
                if let Some((f, flags)) = self.space.translate_user(a) {
                    let n = alloc_frame().ok_or(VmaError::OutOfFrames)?;
                    unsafe {
                        core::ptr::copy_nonoverlapping(f.addr() as *const u8, n.addr() as *mut u8, FRAME_SIZE);
                    }
                    if child.space.map_page(a, n, flags).is_err() {
                        crate::mm::frame::dealloc_frame(n);
                        return Err(VmaError::OutOfFrames);
                    }
                }
                a += FRAME_SIZE;
            }
        }
        Ok(child)
    }
}

impl Drop for VmaSpace {
    /// Free every user page; the page tables go with `AddressSpace`'s drop.
    fn drop(&mut self) {
        for v in core::mem::take(&mut self.vmas) {
            let mut a = v.start;
            while a < v.end {
                if let Some((f, _)) = self.space.translate_user(a) {
                    self.space.unmap_page(a).ok();
                    crate::mm::frame::dealloc_frame(f);
                }
                a += FRAME_SIZE;
            }
        }
    }
}
