//! The virtio modern (1.0) PCI transport and a synchronous virtio-blk driver.
//!
//! `init` finds the virtio-blk device (see `crate::pci`), maps its BAR0,
//! negotiates features, creates queue 0 and records the disk capacity. All
//! requests are synchronous: submit three descriptors (header, data, status),
//! kick, then spin on the used ring. The whole request runs with interrupts
//! off so the timer cannot preempt between submit and poll, and the scratch
//! buffer is only ever touched inside that window.

use core::arch::asm;
use core::ptr;

use crate::mm;
use crate::pci::PciDev;

/// virtio PCI capability types.
const CAP_COMMON: u8 = 1;
const CAP_NOTIFY: u8 = 2;
#[allow(dead_code)]
const CAP_ISR: u8 = 3;
const CAP_DEVICE: u8 = 4;

/// Device status bits.
const ACK: u8 = 1;
const DRIVER: u8 = 2;
const FEATURES_OK: u8 = 8;
const DRIVER_OK: u8 = 4;

/// Descriptor flags.
const F_NEXT: u16 = 1;
const F_WRITE: u16 = 2;

/// Common-config register offsets. QEMU 10 (and the virtio 1.2-style split
/// layout) puts the ring addresses in lo/hi 32-bit pairs and makes queue
/// size writable; device_status is a u8 at 20.
const CC_STATUS: usize = 20;
const CC_QSEL: usize = 22;
const CC_QSIZE: usize = 24;
const CC_QEN: usize = 28;
const CC_QNOTIFY: usize = 30;
const CC_QDESC: usize = 32;
const CC_QAVAIL: usize = 40;
const CC_QUSED: usize = 48;

/// One virtio PCI capability, resolved to a BAR + offset.
#[derive(Clone, Copy)]
struct Cap {
    bar: u8,
    off: u32,
    mul: u32,
}

/// The discovered disk.
pub struct VirtioBlk {
    /// Virtual address of BAR0 (direct mapped).
    base: usize,
    /// Virtual address of the notify region for queue 0.
    notify: usize,
    /// Disk size in 512-byte sectors.
    pub sectors: u64,
    /// Queue size (descriptors).
    qsize: u16,
    /// Ring virtual addresses.
    desc: *mut u8,
    avail: *mut u16,
    used: *mut u8,
    /// Last used-ring index we have consumed.
    last_idx: core::cell::Cell<u16>,
    /// Scratch buffer (virtual + physical + length) for one request.
    scratch_v: usize,
    scratch_p: usize,
    scratch_len: usize,
}

static mut DEV: Option<VirtioBlk> = None;

#[inline]
fn cli() {
    // SAFETY: disable interrupts.
    unsafe { asm!("cli", options(nomem, preserves_flags)) };
}
#[inline]
fn sti() {
    // SAFETY: enable interrupts.
    unsafe { asm!("sti", options(nomem, preserves_flags)) };
}
#[inline]
fn pause() {
    // SAFETY: CPU hint.
    unsafe { asm!("pause", options(nomem, preserves_flags)) };
}

#[inline]
fn rd32(v: usize, off: usize) -> u32 {
    // SAFETY: BAR0 MMIO, 4-byte aligned offsets.
    unsafe { ptr::read_volatile((v + off) as *const u32) }
}
#[inline]
fn wr32(v: usize, off: usize, val: u32) {
    // SAFETY: BAR0 MMIO.
    unsafe { ptr::write_volatile((v + off) as *mut u32, val) };
}
#[inline]
fn rd16(v: usize, off: usize) -> u16 {
    // SAFETY: BAR0 MMIO.
    unsafe { ptr::read_volatile((v + off) as *const u16) }
}
#[inline]
fn wr16(v: usize, off: usize, val: u16) {
    // SAFETY: BAR0 MMIO.
    unsafe { ptr::write_volatile((v + off) as *mut u16, val) };
}
#[inline]
fn rd8(v: usize, off: usize) -> u8 {
    // SAFETY: BAR0 MMIO.
    unsafe { ptr::read_volatile((v + off) as *const u8) }
}
#[inline]
fn wr8(v: usize, off: usize, val: u8) {
    // SAFETY: BAR0 MMIO.
    unsafe { ptr::write_volatile((v + off) as *mut u8, val) };
}
#[inline]
fn rd64(v: usize, off: usize) -> u64 {
    // SAFETY: BAR0 MMIO 8-byte read.
    unsafe { ptr::read_volatile((v + off) as *const u64) }
}
#[inline]
fn wr64(v: usize, off: usize, val: u64) {
    // SAFETY: BAR0 MMIO 8-byte write.
    unsafe { ptr::write_volatile((v + off) as *mut u64, val) };
}

/// Map one 2 MiB page of `paddr` into the kernel direct map (PML4[511] ->
/// PDPT -> PD), extending it above the first 4 GiB. Idempotent enough for
/// boot-time use.
///
/// # Safety
/// Boot-time, single CPU, frame allocator live.
unsafe fn map_direct_2m(paddr: usize) {
    const PML4_DI: usize = 511; // the direct map lives under PML4[511]
    let pml4 = mm::frame::boot_pml4().addr();
    let e = ptr::read_volatile(mm::phys_to_virt(pml4 + PML4_DI * 8) as *const u64);
    let pdpt = (e & !0xfff) as usize;
    let pi = (paddr >> 30) & 0x1ff;
    let mut pd = (ptr::read_volatile(mm::phys_to_virt(pdpt + pi * 8) as *const u64) & !0xfff) as usize;
    if pd == 0 {
        let f = mm::frame::alloc_frame().expect("no frame for direct map");
        pd = f.addr();
        ptr::write_bytes(mm::phys_to_virt(pd) as *mut u8, 0, 4096);
        ptr::write_volatile(mm::phys_to_virt(pdpt + pi * 8) as *mut u64, pd as u64 | 3);
    }
    let di = (paddr >> 21) & 0x1ff;
    // present | write | page-size (2 MiB)
    ptr::write_volatile(
        mm::phys_to_virt(pd + di * 8) as *mut u64,
        (paddr & !0x1f_ffff) as u64 | 0x83,
    );
    // No TLB entry can exist yet for a brand-new mapping, so no invlpg.
}

/// Walk the PCI capability list and collect the virtio caps we need.
fn parse_caps(d: &PciDev, common: &mut Option<Cap>, notify: &mut Option<Cap>, device: &mut Option<Cap>, device_len: &mut u32) {
    let mut p = d.cfg8(0x34) as u32;
    for _ in 0..48 {
        if p == 0 {
            return;
        }
        let id = d.cfg8(p as u8);
        let next = d.cfg8(p as u8 + 1) as u32;
        if id == 0x09 {
            let ty = d.cfg8(p as u8 + 3);
            let len = d.cfg8(p as u8 + 2) as u32;
            let bar = d.cfg8(p as u8 + 4);
            let off = d.cfg32(p as u8 + 8);
            let mul = if ty == CAP_NOTIFY && len >= 12 { d.cfg32(p as u8 + 16) } else { 1 };
            if ty == CAP_DEVICE {
                *device_len = d.cfg32(p as u8 + 12);
            }
            let c = Cap { bar, off, mul };
            match ty {
                CAP_COMMON => *common = Some(c),
                CAP_NOTIFY => *notify = Some(c),
                CAP_DEVICE => *device = Some(c),
                _ => {}
            }
        }
        p = next;
    }
}

/// Bring up the virtio-blk device and queue 0. Returns the sector count.
pub fn init() -> Option<u64> {
    let d = crate::pci::find_virtio_blk()?;
    // A 64-bit BAR can live above the 4 GiB the boot page tables cover; map
    // one extra 2 MiB page of the direct map for it when needed.
    if d.bar4 >= 0x1_0000_0000 {
        // SAFETY: boot-time, single CPU, frame allocator live.
        unsafe { map_direct_2m(d.bar4 as usize & !0x1f_ffff) };
    }
    let base = mm::phys_to_virt(d.bar4 as usize);
    let mut common = None;
    let mut notify = None;
    let mut device = None;
    let mut device_len = 0u32;
    parse_caps(&d, &mut common, &mut notify, &mut device, &mut device_len);
    let common = common?;
    let notify = notify?;
    let device = device?;
    let c = base + common.off as usize;
    let dc = base + device.off as usize;

    // Reset, then negotiate features (we need none beyond the defaults).
    wr8(c, CC_STATUS, 0);
    wr8(c, CC_STATUS, ACK);
    wr32(c, 8, 0); // driver_feature_select = 0
    wr32(c, 12, rd32(c, 4)); // driver_feature = device_feature
    wr8(c, CC_STATUS, ACK | DRIVER | FEATURES_OK);
    if rd8(c, CC_STATUS) & FEATURES_OK == 0 {
        return None;
    }

    // Queue 0. QEMU's common cfg decodes 8- and 32-bit accesses; the ring
    // addresses are lo/hi 32-bit pairs and the queue size is writable.
    wr8(c, CC_QSEL, 0);
    wr8(c, CC_QSEL + 1, 0);
    // 256 descriptors: the descriptor table then fits one 4 KiB frame.
    wr32(c, CC_QSIZE, 256);
    let notify_off = (rd8(c, CC_QNOTIFY) as u32 | (rd8(c, CC_QNOTIFY + 1) as u32) << 8) * notify.mul;

    // Ring memory: one 4 KiB frame each.
    let fdesc = mm::frame::alloc_frame()?;
    let favail = mm::frame::alloc_frame()?;
    let fused = mm::frame::alloc_frame()?;
    let desc_p = fdesc.addr();
    let avail_p = favail.addr();
    let used_p = fused.addr();
    wr32(c, CC_QDESC, desc_p as u32);
    wr32(c, CC_QDESC + 4, (desc_p >> 32) as u32);
    wr32(c, CC_QAVAIL, avail_p as u32);
    wr32(c, CC_QAVAIL + 4, (avail_p >> 32) as u32);
    wr32(c, CC_QUSED, used_p as u32);
    wr32(c, CC_QUSED + 4, (used_p >> 32) as u32);
    wr8(c, CC_QEN, 1);

    // Scratch buffer: 4 contiguous frames (16 KiB).
    let fs = mm::frame::frames().alloc_contig(4)?;
    let scratch_p = fs.addr();
    let scratch_v = mm::phys_to_virt(scratch_p);
    unsafe {
        ptr::write_bytes(mm::phys_to_virt(desc_p) as *mut u8, 0, 4096);
        ptr::write_bytes(mm::phys_to_virt(avail_p) as *mut u8, 0, 4096);
        ptr::write_bytes(mm::phys_to_virt(used_p) as *mut u8, 0, 4096);
    }

    wr8(c, CC_STATUS, ACK | DRIVER | FEATURES_OK | DRIVER_OK);

    // Capacity lives at offset 0 of the device cfg region.
    let sectors = rd64(dc, 0);
    unsafe {
        DEV = Some(VirtioBlk {
            base,
            notify: base + notify.off as usize + notify_off as usize,
            sectors,
            qsize: 256,
            desc: mm::phys_to_virt(desc_p) as *mut u8,
            avail: mm::phys_to_virt(avail_p) as *mut u16,
            used: mm::phys_to_virt(used_p) as *mut u8,
            last_idx: core::cell::Cell::new(0),
            scratch_v,
            scratch_p,
            scratch_len: 16 * 1024,
        });
    }
    Some(sectors)
}

/// The disk, if `init` succeeded.
pub fn dev() -> Option<&'static VirtioBlk> {
    // SAFETY: single CPU; set once at boot before any task runs.
    unsafe { DEV.as_ref() }
}

/// Read `buf.len()` bytes at byte offset `off` from the disk into `buf`.
pub fn read(off: u64, buf: &mut [u8]) {
    let d = dev().expect("virtio-blk not initialised");
    let mut done = 0;
    while done < buf.len() {
        let n = (buf.len() - done).min(d.scratch_len);
        let chunk = &mut buf[done..done + n];
        request(off + done as u64, chunk, true);
        done += n;
    }
}

/// Write `buf` at byte offset `off` to the disk.
pub fn write(off: u64, buf: &[u8]) {
    let d = dev().expect("virtio-blk not initialised");
    let mut done = 0;
    while done < buf.len() {
        let n = (buf.len() - done).min(d.scratch_len);
        // SAFETY: the request copies the bytes out and never keeps the slice.
        let chunk = unsafe { core::slice::from_raw_parts_mut(buf[done..done + n].as_ptr() as *mut u8, n) };
        request(off + done as u64, chunk, false);
        done += n;
    }
}

/// One synchronous virtio-blk request at byte offset `off` (the driver
/// converts it to a 512-byte sector). On a read the scratch data is copied
/// back into `buf`; on a write it is copied out.
fn request(off: u64, buf: &mut [u8], is_read: bool) {
    let sector = off / 512;
    // SAFETY: the whole request runs with interrupts off; `DEV` is set once
    // at boot and never moves.
    unsafe {
        let d = DEV.as_ref().unwrap();
        cli();
        let qs = d.qsize as usize;
        // Header (16 bytes) and status (1 byte) live at the scratch tail.
        // Descriptors carry PHYSICAL addresses; the scratch buffer starts at
        // d.scratch_p.
        let hdr = (d.scratch_v + d.scratch_len - 64) as *mut u8;
        let status = (d.scratch_v + d.scratch_len - 1) as *mut u8;
        let hdr_p = d.scratch_p + d.scratch_len - 64;
        let status_p = d.scratch_p + d.scratch_len - 1;
        ptr::write_volatile(hdr as *mut u32, if is_read { 0 } else { 1 }); // type: 0=in, 1=out
        ptr::write_volatile(hdr.add(4) as *mut u32, 0); // reserved
        ptr::write_volatile(hdr.add(8) as *mut u64, sector); // sector (u64)
        // Data into the scratch head.
        ptr::copy_nonoverlapping(buf.as_ptr(), d.scratch_v as *mut u8, buf.len());
        let dflags = if is_read { F_NEXT | F_WRITE } else { F_NEXT };
        let desc = d.desc;
        ptr::write(desc as *mut u64, hdr_p as u64);
        ptr::write(desc.add(8) as *mut u32, 16);
        ptr::write(desc.add(12) as *mut u16, F_NEXT);
        ptr::write(desc.add(14) as *mut u16, 1);
        ptr::write(desc.add(16) as *mut u64, d.scratch_p as u64);
        ptr::write(desc.add(24) as *mut u32, buf.len() as u32);
        ptr::write(desc.add(28) as *mut u16, dflags);
        ptr::write(desc.add(30) as *mut u16, 2);
        ptr::write(desc.add(32) as *mut u64, status_p as u64);
        ptr::write(desc.add(40) as *mut u32, 1);
        ptr::write(desc.add(44) as *mut u16, F_WRITE);
        ptr::write(desc.add(46) as *mut u16, 0);
        // Publish to the avail ring (idx lives at offset 2 of the ring).
        let avail = d.avail as *mut u16;
        let idx = ptr::read(avail.add(1));
        let slot = (idx as usize) % qs;
        ptr::write(avail.add(2 + slot), 0);
        ptr::write(avail.add(1), idx.wrapping_add(1));
        // Kick queue 0 (8-bit write: QEMU's notify region is byte-wide).
        ptr::write_volatile(d.notify as *mut u8, 0);
        // Wait for the used ring to advance (idx lives at byte 2).
        let used = d.used;
        let mut spins = 0u64;
        let _ = qs;
        while ptr::read_volatile(used.add(2) as *const u16) == d.last_idx.get() {
            pause();
            spins += 1;
            if spins > 50_000_000 {
                panic!("virtio-blk request timed out (offset {off})");
            }
        }
        d.last_idx.set(ptr::read_volatile(used.add(2) as *const u16));
        let st = ptr::read(status);
        if is_read {
            ptr::copy_nonoverlapping(d.scratch_v as *const u8, buf.as_mut_ptr(), buf.len());
        }
        sti();
        if st != 0 {
            panic!("virtio-blk status {st}");
        }
    }
}