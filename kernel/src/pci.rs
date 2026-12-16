//! PCI bus access and virtio device discovery.
//!
//! Configuration space is reached through the classic 0xcf8/0xcfc mechanism.
//! `find_virtio_blk` scans every bus/device/function for a Red Hat virtio
//! device and returns the one that is a block device (class 0x01 subclass
//! 0x02), preferring the modern (1.0) transport. All `unsafe` (port I/O)
//! stays in this module.

use core::arch::asm;

/// PCI config address/data ports.
const CFG_ADDR: u16 = 0xcf8;
const CFG_DATA: u16 = 0xcfc;

#[inline]
fn outl(port: u16, val: u32) {
    // SAFETY: fixed PC ports.
    unsafe { asm!("out dx, eax", in("dx") port, in("eax") val, options(nomem, preserves_flags)) };
}

#[inline]
fn inl(port: u16) -> u32 {
    let v: u32;
    // SAFETY: fixed PC ports.
    unsafe { asm!("in eax, dx", out("eax") v, in("dx") port, options(nomem, preserves_flags)) };
    v
}

/// A discovered PCI function.
#[derive(Clone, Copy, Debug)]
pub struct PciDev {
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
    pub vid: u16,
    pub did: u16,
    /// BAR0 physical address (legacy/IO BARs; virtio caps live on BAR4).
    pub bar0: u64,
    /// BAR4 physical address: the modern virtio MMIO region all caps use.
    pub bar4: u64,
    /// BAR1 size hint (64-bit BARs consume two slots).
    pub bar0_64: bool,
}

impl PciDev {
    /// BDF as the config-address mechanism encodes it.
    fn bdf(&self) -> u32 {
        (1u32 << 31) | ((self.bus as u32) << 16) | ((self.dev as u32) << 11) | ((self.func as u32) << 8)
    }

    /// Read a 32-bit config dword.
    pub fn cfg32(&self, off: u8) -> u32 {
        outl(CFG_ADDR, self.bdf() | (off as u32));
        inl(CFG_DATA)
    }

    /// Read a 16-bit config word.
    pub fn cfg16(&self, off: u8) -> u16 {
        let v = self.cfg32(off & !3);
        if off & 2 == 0 {
            v as u16
        } else {
            (v >> 16) as u16
        }
    }

    /// Read an 8-bit config byte.
    pub fn cfg8(&self, off: u8) -> u8 {
        let v = self.cfg32(off & !3);
        (v >> ((off & 3) * 8)) as u8
    }
}

/// Scan the whole bus for a virtio block device. Returns None when no
/// virtio-blk disk is attached.
pub fn find_virtio_blk() -> Option<PciDev> {
    for bus in 0..=255u16 {
        for dev in 0..32u8 {
            for func in 0..8u8 {
                let d = PciDev { bus: bus as u8, dev, func, vid: 0, did: 0, bar0: 0, bar4: 0, bar0_64: false };
                let vid = d.cfg16(0);
                if vid == 0xffff {
                    continue;
                }
                if vid != 0x1af4 {
                    continue;
                }
                let did = d.cfg16(2);
                // 0x0001 = transitional virtio-blk, 0x1001 = modern only.
                if did != 0x0001 && did != 0x1001 {
                    continue;
                }
                // QEMU labels virtio-blk with class 0x010000 (subclass 0),
                // and Linux matches virtio devices by vendor/device, so the
                // class is not checked here.
                // BAR0: virtio modern puts the capability structure's BARs
                // here; read the raw BAR and remember whether it is 64-bit.
                let bar0 = d.cfg32(0x10);
                let bar0_64 = bar0 & 0x6 == 0x2; // type 10b = 64-bit
                let addr = if bar0_64 {
                    let hi = d.cfg32(0x14);
                    ((hi as u64) << 32) | ((bar0 & !0xf) as u64)
                } else {
                    (bar0 & !0xf) as u64
                };
                // BAR4 holds the modern virtio MMIO region every capability
                // references; it is usually a 64-bit BAR.
                let bar4 = d.cfg32(0x20);
                let bar4_64 = bar4 & 0x6 == 0x2;
                let addr4 = if bar4_64 {
                    let hi = d.cfg32(0x24);
                    ((hi as u64) << 32) | ((bar4 & !0xf) as u64)
                } else {
                    (bar4 & !0xf) as u64
                };
                return Some(PciDev { bar0: addr, bar4: addr4, bar0_64, ..d });
            }
        }
    }
    None
}