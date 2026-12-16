//! x86-64 four-level page tables and address spaces.
//!
//! The kernel boots with the first 4 GiB identity-mapped by 2 MiB pages (see
//! `crate::boot`); that PML4 is the kernel address space. `AddressSpace::new_user`
//! builds a fresh PML4 that starts as a copy of the kernel's current mappings,
//! so kernel memory stays reachable while user mappings are added to the new
//! space's own tables without disturbing the kernel.
//!
//! `map_page`/`unmap_page`/`translate` operate on 4 KiB pages and split the
//! boot's 2 MiB pages on demand, so a page can be mapped at any virtual
//! address. All of this is `unsafe` and single-threaded for now.

use core::ptr;
use crate::mm::frame::{alloc_frame, boot_pml4, dealloc_frame, PhysFrame, FRAME_SIZE};
use crate::mm::phys_to_virt;

// Page-table entry flags.
const PRESENT: u64 = 1 << 0;
const WRITE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const PSE: u64 = 1 << 7; // page size: 2 MiB at the PD level, 1 GiB at the PDPT level
const NO_EXECUTE: u64 = 1 << 63;

/// Bits 12..51 of an entry hold the physical base address.
const ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;

const ENTRIES: usize = 512;

#[inline]
fn pml4_index(v: usize) -> usize {
    (v >> 39) & 0x1ff
}
#[inline]
fn pdpt_index(v: usize) -> usize {
    (v >> 30) & 0x1ff
}
#[inline]
fn pd_index(v: usize) -> usize {
    (v >> 21) & 0x1ff
}
#[inline]
fn pt_index(v: usize) -> usize {
    (v >> 12) & 0x1ff
}
#[inline]
fn page_offset(v: usize) -> usize {
    v & (FRAME_SIZE - 1)
}

// Tables are addressed by physical address and reached through the direct map.
#[inline]
unsafe fn read(table: usize, index: usize) -> u64 {
    // `table` is a physical address; reach it through the direct map so the
    // walk works while a user CR3 (which shadows the identity map) is live.
    ptr::read_volatile(phys_to_virt(table + index * 8) as *const u64)
}
#[inline]
unsafe fn write(table: usize, index: usize, value: u64) {
    ptr::write_volatile(phys_to_virt(table + index * 8) as *mut u64, value);
    // Make the write visible to the MMU before anything reads the table again.
    core::arch::asm!("mfence", options(nomem, nostack, preserves_flags));
}
#[inline]
unsafe fn zero_table(table: usize) {
    for i in 0..ENTRIES {
        write(table, i, 0);
    }
}

/// Build a present, writable entry pointing at a table or page.
#[inline]
fn ent(addr: usize, flags: u64) -> u64 {
    (addr as u64) | flags
}

/// Permissions for a mapped page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PageFlags(u64);

impl PageFlags {
    /// Writable.
    pub const WRITE: PageFlags = PageFlags(WRITE);
    /// Reachable from ring 3 as well as the kernel.
    pub const USER: PageFlags = PageFlags(USER);
    /// Writable and user-reachable.
    pub const READ_WRITE: PageFlags = PageFlags(WRITE | USER);
    /// Disallow instruction fetch (the NX bit).
    pub const NO_EXECUTE: PageFlags = PageFlags(NO_EXECUTE);

    #[inline]
    pub const fn bits(self) -> u64 {
        self.0
    }
    /// Rebuild a `PageFlags` from raw bits (used by the ELF loader to combine
    /// USER, WRITE and NO_EXECUTE).
    #[inline]
    pub const fn from_bits(bits: u64) -> PageFlags {
        PageFlags(bits)
    }
    #[inline]
    pub const fn contains(self, other: PageFlags) -> bool {
        self.0 & other.0 == other.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapError {
    /// The frame allocator ran out of frames.
    OutOfFrames,
    /// `virt` is not 4 KiB aligned.
    BadAddress,
}

/// A page table hierarchy rooted at one PML4.
pub struct AddressSpace {
    pml4: PhysFrame,
    /// True when this space owns its PML4 (a user space); the kernel space
    /// borrows the static boot PML4 and must not free it.
    owned: bool,
}

impl AddressSpace {
    /// The kernel's address space: the static boot PML4.
    pub fn kernel() -> AddressSpace {
        AddressSpace {
            pml4: boot_pml4(),
            owned: false,
        }
    }

    /// A fresh user address space. It starts as a copy of the kernel's current
    /// mappings (so kernel memory is reachable) but has its own page tables,
    /// so mapping and unmapping here never disturbs the kernel.
    pub fn new_user() -> Result<AddressSpace, MapError> {
        let pml4 = alloc_frame().ok_or(MapError::OutOfFrames)?;
        let pdpt = alloc_frame().ok_or(MapError::OutOfFrames)?;
        let pd = alloc_frame().ok_or(MapError::OutOfFrames)?;
        unsafe {
            zero_table(pml4.addr());
            zero_table(pdpt.addr());
            zero_table(pd.addr());
            // Low half: clone the kernel image's 2 MiB pages (text, data, .bss
            // and the per-CPU tables) supervisor-only, so ring-0 code running
            // under this user CR3 can still reach the kernel stack and heap.
            // The rest of the low half stays unmapped, so user mappings land on
            // fresh frames; the direct map (PML4[256]) covers everything else.
            write(pml4.addr(), 0, ent(pdpt.addr(), PRESENT | WRITE));
            // Clone the kernel image's pages into PML4[0], supervisor-only.
            // Cloning the whole 4 GiB would make every low user mapping alias
            // the identity frame that the frame allocator also hands out, so
            // once the heap grew past phys 0x400000 it would clobber user
            // text/brk. With only the image cloned, user mappings at or above
            // the image get fresh frames; ring-0 code (syscall/exception
            // handlers running under this user CR3) reaches the kernel stack
            // and heap through the direct map (PML4[256]) instead.
            let boot_pdpt = (read(boot_pml4().addr(), 0) & ADDR_MASK) as usize;
            let boot_pd = (read(boot_pdpt, 0) & ADDR_MASK) as usize;
            // Clone the 2 MiB pages that carry the kernel image (text, data,
            // .bss and the per-CPU tables) as-is; they carry no USER bit. The
            // rest stays unmapped, so user mappings land on fresh frames.
            extern "C" {
                /// The linker's end-of-kernel symbol.
                static __kernel_end: u8;
            }
            let kend = &raw const __kernel_end as u64;
            let n = ((kend + (2 << 20) - 1) >> 21) as usize;
            for i in 0..n {
                write(pd.addr(), i * 8, read(boot_pd, i * 8) & !USER);
            }
            write(pdpt.addr(), 0, ent(pd.addr(), PRESENT | WRITE));
            // A second, private copy of the direct map for PML4[256], so the
            // kernel can still reach phys_to_virt() while this space is live.
            // It must be its own tables, not the boot PDPT: `destroy` frees
            // every non-leaf PML4 entry's subtree, and sharing would free the
            // boot's identity-map tables out from under the kernel.
            let pdpt2 = alloc_frame().ok_or(MapError::OutOfFrames)?;
            zero_table(pdpt2.addr());
            clone_table(boot_pdpt, pdpt2.addr(), 3);
            write(pml4.addr(), 256, ent(pdpt2.addr(), PRESENT | WRITE));
        }
        Ok(AddressSpace { pml4, owned: true })
    }

    #[inline]
    pub fn pml4(&self) -> PhysFrame {
        self.pml4
    }

    /// Load this space's PML4 into CR3.
    #[inline]
    pub fn activate(&self) {
        // SAFETY: loading CR3 from this space's PML4 root; the mapping is kept
        // live by `AddressSpace`. Inlined so the switch is a single instruction
        // at each call site (a call/ret around it tripped a silent stall).
        unsafe {
            core::arch::asm!("mov cr3, {}", in(reg) self.pml4.addr(), options(nostack, preserves_flags));
        }
    }

    /// Map `frame` at the 4 KiB-aligned `virt`, splitting a huge page if needed.
    pub fn map_page(&mut self, virt: usize, frame: PhysFrame, flags: PageFlags) -> Result<(), MapError> {
        if virt & (FRAME_SIZE - 1) != 0 {
            return Err(MapError::BadAddress);
        }
        unsafe {
            // PML4 -> PDPT
            let pdpt = ensure_table(self.pml4.addr(), pml4_index(virt))?;
            // PDPT -> PD
            let pd = ensure_table(pdpt, pdpt_index(virt))?;
            // Split a 2 MiB page if the PD slot already holds one.
            let entry = read(pd, pd_index(virt));
            let pt = if entry & PRESENT != 0 && entry & PSE != 0 {
                split_2m(pd, pd_index(virt), entry)?
            } else if entry & PRESENT != 0 {
                (entry & ADDR_MASK) as usize
            } else {
                let t = alloc_frame().ok_or(MapError::OutOfFrames)?;
                zero_table(t.addr());
                write(pd, pd_index(virt), ent(t.addr(), PRESENT | WRITE));
                t.addr()
            };
            write(pt, pt_index(virt), ent(frame.addr(), PRESENT | flags.bits()));
            // A ring-3 instruction fetch of this page must pass the U/S check at
            // every level of the walk, not just the leaf, so propagate USER into
            // the PML4E, PDPT and PD entries that lead to it. Harmless for
            // supervisor-only mappings (the bit is ignored above the leaf).
            if flags.bits() & USER != 0 {
                let pi = pml4_index(virt);
                write(self.pml4.addr(), pi, read(self.pml4.addr(), pi) | USER);
                let di = pdpt_index(virt);
                write(pdpt, di, read(pdpt, di) | USER);
                let xi = pd_index(virt);
                write(pd, xi, read(pd, xi) | USER);
            }
        }
        Ok(())
    }

    /// Clear the mapping at `virt`. Intermediate tables are left in place.
    pub fn unmap_page(&mut self, virt: usize) -> Result<(), MapError> {
        if virt & (FRAME_SIZE - 1) != 0 {
            return Err(MapError::BadAddress);
        }
        unsafe {
            let pdpt = match find_table(self.pml4.addr(), pml4_index(virt)) {
                Some(t) => t,
                None => return Ok(()),
            };
            let pd = match find_table(pdpt, pdpt_index(virt)) {
                Some(t) => t,
                None => return Ok(()),
            };
            let pt = match find_table(pd, pd_index(virt)) {
                Some(t) => t,
                None => return Ok(()),
            };
            if read(pt, pt_index(virt)) & PRESENT != 0 {
                write(pt, pt_index(virt), 0);
            }
        }
        Ok(())
    }

    /// The physical frame backing `virt`, or `None` when unmapped.
    pub fn translate(&self, virt: usize) -> Option<PhysFrame> {
        crate::serial::write_byte(b'X');
        unsafe {
            crate::serial::write_byte(b't');
            let pdpt = find_table(self.pml4.addr(), pml4_index(virt))?;
            crate::serial::write_byte(b'u');
            let pd = find_table(pdpt, pdpt_index(virt))?;
            crate::serial::write_byte(b'v');
            let entry = read(pd, pd_index(virt));
            crate::serial::write_byte(b'w');
            if entry & PRESENT == 0 {
                return None;
            }
            if entry & PSE != 0 {
                // 2 MiB page (the boot mapping); 1 GiB pages would need more.
                let base = (entry & ADDR_MASK) as usize;
                return Some(PhysFrame(base + (virt & (0x20_0000 - 1))));
            }
            let pt = (entry & ADDR_MASK) as usize;
            let leaf = read(pt, pt_index(virt));
            if leaf & PRESENT == 0 {
                None
            } else {
                Some(PhysFrame(((leaf & ADDR_MASK) as usize) + page_offset(virt)))
            }
        }
    }

    /// Free the page-table frames this space owns (the root PML4 plus every
    /// intermediate table below it). Leaf pages are *not* freed: the copied
    /// kernel mappings point at reserved kernel memory, and frames mapped via
    /// `map_page` are owned by whoever allocated them. The kernel space is a
    /// no-op (it borrows the static boot PML4).
    pub fn destroy(&mut self) {
        if !self.owned {
            return;
        }
        unsafe {
            // Slot 256 is the shared direct map: only the user half is ours.
            write(self.pml4.addr(), 256, 0);
            free_tables(self.pml4.addr(), 4)
        };
        dealloc_frame(self.pml4);
        self.owned = false;
    }
}

/// The physical base of the PML4 currently loaded in CR3.
#[inline]
pub fn current_pml4() -> usize {
    let cr3: u64;
    // SAFETY: reading CR3 has no side effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
    }
    (cr3 & ADDR_MASK) as usize
}

/// True when every 4 KiB page of `[va, va + len)` is present in the address
/// space currently loaded in CR3 *and* reachable from ring 3. This is what
/// `uaccess` uses to reject bad user pointers before touching them, so the
/// kernel never faults on one.
pub fn check_user_range(va: usize, len: usize) -> bool {
    if len == 0 {
        return true;
    }
    let Some(end) = va.checked_add(len) else { return false };
    let pml4 = current_pml4();
    let mut v = va & !(FRAME_SIZE - 1);
    while v < end {
        // SAFETY: walking the live page tables of the current address space.
        let page_ok = unsafe {
            let Some(pdpt) = find_table(pml4, pml4_index(v)) else { return false };
            let Some(pd) = find_table(pdpt, pdpt_index(v)) else { return false };
            let entry = read(pd, pd_index(v));
            if entry & PRESENT == 0 {
                return false;
            }
            if entry & PSE != 0 {
                // A huge page: reachable from ring 3 only if its USER bit is set.
                entry & USER != 0
            } else {
                let pt = (entry & ADDR_MASK) as usize;
                let leaf = read(pt, pt_index(v));
                leaf & PRESENT != 0 && leaf & USER != 0
            }
        };
        if !page_ok {
            return false;
        }
        v += FRAME_SIZE;
    }
    true
}

impl Drop for AddressSpace {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Return the table at `index`, allocating and linking a zeroed one if absent.
unsafe fn ensure_table(table: usize, index: usize) -> Result<usize, MapError> {
    let entry = read(table, index);
    if entry & PRESENT != 0 {
        Ok((entry & ADDR_MASK) as usize)
    } else {
        let t = alloc_frame().ok_or(MapError::OutOfFrames)?;
        zero_table(t.addr());
        write(table, index, ent(t.addr(), PRESENT | WRITE));
        Ok(t.addr())
    }
}

/// Return the present table at `index`, or `None`.
#[inline]
unsafe fn find_table(table: usize, index: usize) -> Option<usize> {
    let entry = read(table, index);
    if entry & PRESENT != 0 {
        Some((entry & ADDR_MASK) as usize)
    } else {
        None
    }
}

/// Replace the 2 MiB page at `table[index]` with a page table of 512 4 KiB
/// entries covering the same physical 2 MiB, and return the new PT address.
unsafe fn split_2m(table: usize, index: usize, entry: u64) -> Result<usize, MapError> {
    let base = entry & ADDR_MASK;
    let pt = alloc_frame().ok_or(MapError::OutOfFrames)?;
    zero_table(pt.addr());
    let flags = entry & (WRITE | USER | NO_EXECUTE);
    for i in 0..ENTRIES {
        let leaf = (base + (i as u64) * FRAME_SIZE as u64) | PRESENT | flags;
        write(pt.addr(), i, leaf);
    }
    write(table, index, ent(pt.addr(), PRESENT | WRITE));
    Ok(pt.addr())
}

/// Recursively copy the page-table subtree rooted at `src` into freshly
/// allocated tables rooted at `dst`. `level` is 4 (PML4), 3 (PDPT), 2 (PD) or
/// 1 (PT); large-page leaves are copied by value (they point at the same
/// physical memory), intermediate entries get new tables.
unsafe fn clone_table(src: usize, dst: usize, level: usize) {
    for i in 0..ENTRIES {
        let entry = read(src, i);
        if entry & PRESENT == 0 {
            continue;
        }
        let is_leaf = match level {
            1 => true,                   // PT entries map 4 KiB pages
            2 => entry & PSE != 0,       // PD: 2 MiB page, else a PT
            3 => entry & PSE != 0,       // PDPT: 1 GiB page, else a PD
            _ => false,                  // PML4 entries always point to a PDPT
        };
        if is_leaf {
            write(dst, i, entry);
        } else if let Some(t) = alloc_frame() {
            zero_table(t.addr());
            write(dst, i, (t.addr() as u64) | (entry & !ADDR_MASK));
            clone_table((entry & ADDR_MASK) as usize, t.addr(), level - 1);
        }
    }
}

/// Free every intermediate table frame in the subtree rooted at `table`
/// (post-order). Leaf entries -- 4 KiB pages and the boot's 2 MiB pages -- are
/// left alone: their physical frames are reserved kernel memory or owned by the
/// caller, not by this page-table tree.
unsafe fn free_tables(table: usize, level: usize) {
    for i in 0..ENTRIES {
        let entry = read(table, i);
        if entry & PRESENT == 0 {
            continue;
        }
        let is_leaf = match level {
            1 => true,                // PT entries always map 4 KiB pages
            2 => entry & PSE != 0,    // PD: 2 MiB page, else a PT
            3 => entry & PSE != 0,    // PDPT: 1 GiB page, else a PD
            _ => false,               // PML4 entries always point to a PDPT
        };
        if !is_leaf {
            let child = (entry & ADDR_MASK) as usize;
            free_tables(child, level - 1);
            dealloc_frame(PhysFrame(child));
        }
    }
}