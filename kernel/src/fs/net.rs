//! The loopback network device: the kernel's only net interface, `lo`.
//!
//! rustkernel has no real NIC and no ARP; the inet-loopback milestone runs
//! everything over 127.0.0.1, which the `lo` device answers for. The device
//! registry is a static (single-CPU kernel, only syscalls touch it) holding
//! `lo` up with its standard address, and the `ifreq` ioctls
//! SIOCGIFFLAGS/SIOCSIFFLAGS read and write its flags, as `dev_ioctl` in
//! Linux's net/core/dev_ioctl.c does for a real device.

use crate::syscall::errno::*;
use crate::uaccess;

/// `IFNAMSIZ`, the size of `ifreq.ifr_name`.
pub const IFNAMSIZ: usize = 16;
/// The whole `struct ifreq` (name + the largest union member, sockaddr).
pub const IFRQSIZE: usize = 40;

/// `SIOCGIFFLAGS` / `SIOCSIFFLAGS` (net/if.h).
pub const SIOCGIFFLAGS: u32 = 0x8913;
pub const SIOCSIFFLAGS: u32 = 0x8914;

/// Interface flags (net/if.h).
pub const IFF_UP: u32 = 0x1;
pub const IFF_LOOPBACK: u32 = 0x8;
pub const IFF_RUNNING: u32 = 0x40;

/// 127.0.0.0/8 lives on `lo`; anything else is unreachable (no routes).
const LO_ADDR: [u8; 4] = [127, 0, 0, 1];
const LO_NETMASK: [u8; 4] = [255, 0, 0, 0];

/// One network interface.
pub struct NetDev {
    pub name: [u8; IFNAMSIZ],
    pub flags: u32,
    pub addr: [u8; 4],
    pub netmask: [u8; 4],
}

/// The `lo` device, up from boot with its standard address.
static mut LO: NetDev = NetDev {
    name: *b"lo\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
    flags: IFF_UP | IFF_LOOPBACK | IFF_RUNNING,
    addr: LO_ADDR,
    netmask: LO_NETMASK,
};

fn lo() -> &'static mut NetDev {
    // SAFETY: single CPU; only syscall context touches this.
    unsafe { &mut *core::ptr::addr_of_mut!(LO) }
}

/// Is `dst` on the loopback subnet (127.0.0.0/8)? Those packets go to `lo`.
pub fn is_loopback(dst: [u8; 4]) -> bool {
    dst[0] == 127
}

/// The lo device's flags, address and netmask.
pub fn lo_info() -> ([u8; IFNAMSIZ], u32, [u8; 4], [u8; 4]) {
    let d = lo();
    (d.name, d.flags, d.addr, d.netmask)
}

/// `dev_ioctl` for the flags requests: read the whole `ifreq`, and for
/// SIOCGIFFLAGS write the device's flags back into it. An unknown interface
/// name is ENODEV, as in Linux.
pub fn dev_ioctl(cmd: u32, arg: usize) -> Result<isize, isize> {
    let mut ifr = [0u8; IFRQSIZE];
    if uaccess::copy_from_user(ifr.as_mut_ptr(), arg, IFRQSIZE) != 0 {
        return Err(EFAULT);
    }
    let name = &ifr[..IFNAMSIZ];
    if name != lo().name {
        return Err(ENODEV);
    }
    match cmd {
        SIOCGIFFLAGS => {
            let flags = lo().flags as u16;
            ifr[16..18].copy_from_slice(&flags.to_le_bytes());
            if uaccess::copy_to_user(arg, ifr.as_ptr(), IFRQSIZE) != 0 {
                return Err(EFAULT);
            }
            Ok(0)
        }
        SIOCSIFFLAGS => {
            let flags = u16::from_le_bytes([ifr[16], ifr[17]]) as u32;
            lo().flags = flags;
            Ok(0)
        }
        _ => Err(ENOTTY),
    }
}