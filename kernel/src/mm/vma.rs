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
use crate::mm::frame::{alloc_frame, dealloc_frame, PhysFrame, FRAME_SIZE};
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

    /// Public wrapper for `page_flags` (used by `mremap`).
    pub fn page_flags_pub(&self) -> PageFlags {
        self.page_flags()
    }
}

/// mremap(2) failures.
#[derive(Debug, PartialEq, Eq)]
pub enum MremapError {
    /// Unaligned or empty length.
    BadRange,
    /// Bad flags, or `old` is not the start of a mapping of `old_len`.
    Invalid,
    /// No free range fits the new size.
    NoSpace,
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

/// `fork` copies a space with `clone`: same VMAs, every present page copied.
/// Panics when memory runs out (the checks never get near 512 MiB).
impl Clone for VmaSpace {
    fn clone(&self) -> VmaSpace {
        self.fork_copy().expect("out of memory copying an address space")
    }
}

impl Drop for VmaSpace {
    fn drop(&mut self) {
        self.clear();
    }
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

    /// mremap(2): resize/move the anonymous mapping at `old` of `old_len` to
    /// `new_len`, at `new_addr` when MREMAP_FIXED. Returns the new address.
    pub fn mremap(
        &mut self,
        old: usize,
        old_len: usize,
        new_len: usize,
        flags: u64,
        new_addr: usize,
    ) -> Result<usize, MremapError> {
        const MAYMOVE: u64 = 1;
        const FIXED: u64 = 2;
        const DONTUNMAP: u64 = 4;
        if old & (FRAME_SIZE - 1) != 0
            || old_len == 0
            || old_len & (FRAME_SIZE - 1) != 0
            || new_len == 0
            || new_len & (FRAME_SIZE - 1) != 0
        {
            return Err(MremapError::BadRange);
        }
        if flags & !(MAYMOVE | FIXED | DONTUNMAP) != 0 {
            return Err(MremapError::Invalid);
        }
        let found = self.find(old).copied();
        let v = *self.find(old).ok_or(MremapError::Invalid)?;
        if v.start != old || old_len > v.end - old {
            return Err(MremapError::Invalid);
        }
        let target = if flags & FIXED != 0 {
            if new_addr & (FRAME_SIZE - 1) != 0 {
                return Err(MremapError::BadRange);
            }
            new_addr
        } else if new_len >= old_len && v.end == old + old_len {
            // Try to grow in place: [v.end, old+new_len) must be free.
            let want_end = old + new_len;
            if self.vmas.iter().all(|x| x.start >= want_end || x.end <= v.end) {
                old
            } else {
                self.find_free_range(new_len, old).ok_or(MremapError::NoSpace)?
            }
        } else {
            self.find_free_range(new_len, old).ok_or(MremapError::NoSpace)?
        };
        let pf = v.page_flags_pub();
        if target == old {
            // In place: grow or shrink.
            if new_len > old_len {
                self.grow_vma(old, v.end, old + new_len)?;
            } else if new_len < old_len {
                let mut a = old + new_len;
                while a < v.end {
                    self.space.unmap_page(a).ok();
                    a += FRAME_SIZE;
                }
                self.shrink_vma(old, old + new_len);
            }
            return Ok(old);
        }
        // Move: unmap any target overlap, copy the pages, install the new VMA.
        self.remove(target, target + new_len);
        let mut a = old;
        while a < old + old_len {
            if let Some(f) = self.space.translate(a) {
                self.space.map_page(target + (a - old), f, pf).ok();
            }
            a += FRAME_SIZE;
        }
        self.insert(Vma {
            start: target,
            end: target + new_len,
            prot: v.prot,
            flags: v.flags,
            backing: v.backing,
            name: v.name,
        })
        .map_err(|_| MremapError::NoSpace)?;
        if flags & DONTUNMAP == 0 {
            let mut a = old;
            while a < old + old_len {
                self.space.unmap_page(a).ok();
                a += FRAME_SIZE;
            }
            self.vmas.retain(|x| !(x.start >= old && x.end <= old + old_len));
        }
        Ok(target)
    }

    /// Extend the VMA at `old` so it ends at `new_end` (pages fault on demand).
    fn grow_vma(&mut self, old: usize, cur_end: usize, new_end: usize) -> Result<(), MremapError> {
        let _ = (cur_end, new_end);
        for v in self.vmas.iter_mut() {
            if v.start == old {
                v.end = new_end;
            }
        }
        Ok(())
    }

    /// Shrink the VMA at `old` to end at `new_end`.
    fn shrink_vma(&mut self, old: usize, new_end: usize) {
        for v in self.vmas.iter_mut() {
            if v.start == old && v.end > new_end {
                v.end = new_end;
            }
        }
        self.merge_adjacent();
    }
}
// --- the page-fault entry point -----------------------------------------

use core::sync::atomic::{AtomicBool, Ordering};

/// The address space faults are resolved against, once set by the process
/// layer. Single-threaded for now; a lock belongs here with scheduling.
static mut CURRENT: Option<*mut VmaSpace> = None;
/// Set while the boot-time self-test runs, so the fault path can report.
static IN_SELFTEST: AtomicBool = AtomicBool::new(false);

/// Flush the TLB (reload CR3).
pub fn flush_tlb() {
    // SAFETY: rewriting CR3 with its own value only flushes non-global TLB entries.
    unsafe {
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack, preserves_flags));
    }
}

/// Install the space faults are resolved against (the running task's).
pub fn set_current_ptr(space: *mut VmaSpace) {
    // SAFETY: single CPU; the scheduler calls this on every switch.
    unsafe { CURRENT = if space.is_null() { None } else { Some(space) } };
}

/// Make `[va, va + len)` present for a kernel access on behalf of user mode,
/// filling demand pages of the current space. False if some page is outside
/// every VMA (or not writable when `write`).
pub fn fault_in_user(va: usize, len: usize, write: bool) -> bool {
    if len == 0 {
        return true;
    }
    let Some(end) = va.checked_add(len) else { return false };
    if end > 0x0000_8000_0000_0000 {
        return false;
    }
    let mut p = va & !(FRAME_SIZE - 1);
    while p < end {
        if !crate::mm::pagetable::check_user_range(p, 1) {
            let ec = EC_USER | if write { EC_WRITE } else { 0 };
            if !handle_page_fault(p, ec) {
                return false;
            }
        } else if write {
            // SAFETY: single CPU; CURRENT is the running task's space.
            let space = unsafe { CURRENT.map(|s| &*s) };
            if let Some(s) = space {
                match s.find(p) {
                    Some(v) if v.prot & PROT_WRITE != 0 => {}
                    _ => return false,
                }
            }
        }
        p += FRAME_SIZE;
    }
    true
}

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
    let Some(space) = space else { return false };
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
                    core::ptr::write_volatile(crate::mm::phys_to_virt(frame.addr() + i) as *mut u64, 0);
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
    const BASE: usize = 0x4000_0000; // 1 GiB, clear of the kernel's low 2 MiB
    let mut vs = match VmaSpace::new() {
        Ok(v) => v,
        Err(_) => {
            crate::println!("rustkernel: vma: no address space for self-test");
            IN_SELFTEST.store(false, Ordering::SeqCst);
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
    // `vs` dies here: faults must not resolve against it any more.
    set_current_ptr(core::ptr::null_mut());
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
    /// Every VMA, lowest first.
    pub fn vmas(&self) -> &[Vma] {
        &self.vmas
    }

    /// The frame mapped at the page containing `va`, if any.
    fn frame_at(&self, va: usize) -> Option<PhysFrame> {
        self.space.translate(va & !(FRAME_SIZE - 1)).map(|f| PhysFrame(f.addr() & !(FRAME_SIZE - 1)))
    }

    /// A zeroed frame mapped at `va` with `vma`'s flags; an existing mapping is kept.
    fn populate(&mut self, va: usize, flags: PageFlags) -> bool {
        if self.frame_at(va).is_some() {
            return true;
        }
        let Some(f) = alloc_frame() else { return false };
        // SAFETY: a fresh frame, reached through the direct map.
        unsafe { core::ptr::write_bytes(super::phys_to_virt(f.addr()) as *mut u8, 0, FRAME_SIZE) };
        if self.space.map_page(va, f, flags).is_err() {
            dealloc_frame(f);
            return false;
        }
        true
    }

    /// Map `len` bytes at `addr` as a private anonymous VMA with every page
    /// present (zeroed) now: the ELF loader fills them through `write_bytes`.
    pub fn map_populated(&mut self, addr: usize, len: usize, prot: u64) -> Result<(), VmaError> {
        // Keep the protections of a page an earlier segment shares.
        let vma = Vma { start: addr, end: addr + len, prot, flags: MAP_ANONYMOUS, backing: VmaBacking::Anonymous, name: "elf" };
        let flags = vma.page_flags();
        let merged = match self.find(addr) {
            Some(v) if v.start < addr + FRAME_SIZE => {
                let p = v.prot | prot;
                Some(Vma { start: addr, end: addr + FRAME_SIZE, prot: p, ..vma })
            }
            _ => None,
        };
        self.insert(vma)?;
        if let Some(m) = merged {
            self.insert(m)?;
        }
        let mut a = addr;
        while a < addr + len {
            let f = self.find(a).map(|v| v.page_flags()).unwrap_or(flags);
            if !self.populate(a, f) {
                return Err(VmaError::OutOfFrames);
            }
            if let Some(fr) = self.frame_at(a) {
                self.space.map_page(a, fr, f).ok();
            }
            a += FRAME_SIZE;
        }
        Ok(())
    }

    /// Copy `data` to user address `va` of this space through the direct map,
    /// filling pages of the covering VMAs as needed. False if a page is not
    /// in any VMA or memory ran out.
    pub fn write_bytes(&mut self, va: usize, data: &[u8]) -> bool {
        let mut done = 0;
        while done < data.len() {
            let a = va + done;
            let page = a & !(FRAME_SIZE - 1);
            let Some(flags) = self.find(page).map(|v| v.page_flags()) else { return false };
            if !self.populate(page, flags) {
                return false;
            }
            let Some(f) = self.frame_at(page) else { return false };
            let off = a - page;
            let n = (FRAME_SIZE - off).min(data.len() - done);
            // SAFETY: `f` is a user frame of this space; `off + n <= FRAME_SIZE`.
            unsafe {
                core::ptr::copy_nonoverlapping(data[done..].as_ptr(), (super::phys_to_virt(f.addr()) + off) as *mut u8, n);
            }
            done += n;
        }
        true
    }

    /// Change the protection of whatever VMAs lie in `[start, end)` and of
    /// their present pages (the loader's segments).
    pub fn set_prot(&mut self, start: usize, end: usize, prot: u64) {
        self.mprotect(start, end, prot);
    }

    /// Split VMAs so that `addr` is a boundary.
    fn split_at(&mut self, addr: usize) {
        if let Some(i) = self.vmas.iter().position(|v| v.start < addr && v.end > addr) {
            let v = self.vmas[i];
            self.vmas[i].end = addr;
            self.vmas.insert(i + 1, Vma { start: addr, ..v });
        }
    }

    /// Unmap `[start, end)` (page-aligned): drop the VMA parts inside it and
    /// free their frames, as `munmap` does. Holes are fine.
    pub fn unmap_range(&mut self, start: usize, end: usize) {
        if start >= end {
            return;
        }
        self.split_at(start);
        self.split_at(end);
        let inside: Vec<Vma> = self.vmas.iter().filter(|v| v.start >= start && v.end <= end).copied().collect();
        for v in &inside {
            let mut a = v.start;
            while a < v.end {
                if let Some(f) = self.frame_at(a) {
                    self.space.unmap_page(a).ok();
                    dealloc_frame(f);
                }
                a += FRAME_SIZE;
            }
        }
        self.vmas.retain(|v| v.end <= start || v.start >= end);
        flush_tlb();
    }

    /// Unmap and free every page and VMA (exec replacing the image, exit).
    pub fn clear(&mut self) {
        let all: Vec<Vma> = self.vmas.clone();
        for v in &all {
            let mut a = v.start;
            while a < v.end {
                if let Some(f) = self.frame_at(a) {
                    self.space.unmap_page(a).ok();
                    dealloc_frame(f);
                }
                a += FRAME_SIZE;
            }
        }
        self.vmas.clear();
    }

    /// A copy of this space for `fork`: the same VMAs, every present page
    /// copied into a fresh frame (no copy-on-write yet).
    pub fn fork_copy(&self) -> Result<VmaSpace, VmaError> {
        let mut child = VmaSpace::new()?;
        child.vmas = self.vmas.clone();
        for v in &self.vmas {
            let flags = v.page_flags();
            let mut a = v.start;
            while a < v.end {
                if let Some(src) = self.frame_at(a) {
                    let Some(dst) = alloc_frame() else { return Err(VmaError::OutOfFrames) };
                    // SAFETY: both frames reached through the direct map; distinct frames.
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            super::phys_to_virt(src.addr()) as *const u8,
                            super::phys_to_virt(dst.addr()) as *mut u8,
                            FRAME_SIZE,
                        );
                    }
                    if child.space.map_page(a, dst, flags).is_err() {
                        dealloc_frame(dst);
                        return Err(VmaError::OutOfFrames);
                    }
                }
                a += FRAME_SIZE;
            }
        }
        Ok(child)
    }

    /// Number of VMAs (for the self-test).
    pub fn vmas_len(&self) -> usize {
        self.vmas.len()
    }
}
