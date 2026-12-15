//! shmat(2), x86-64 syscall 30. Linux: https://man7.org/linux/man-pages/man2/shmat.2.html
//!
//! Attaches a segment and returns a fixed fake address for it (the kernel has
//! no real shared mapping yet); the address is non-zero and above -4095, as
//! the generator checks.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;

/// Fake attach addresses, one page apart per segment id.
pub fn addr_of(id: i32) -> usize {
    0x7000_0000_0000 + id as usize * 0x1000
}

pub fn call(args: &Args) -> isize {
    let id = args.a0 as i32;
    match ipc::with(|ns| ns.shms.iter().position(|s| s.id == id)) {
        Some(_) => {
            ipc::with(|ns| ns.shms.iter_mut().find(|s| s.id == id).unwrap().attached += 1);
            addr_of(id) as isize
        }
        None => -EINVAL,
    }
}

/// shmdt uses this to check an address belongs to a live attachment.
pub fn detach(addr: usize) -> bool {
    ipc::with(|ns| {
        for s in ns.shms.iter_mut() {
            if s.attached > 0 && addr == addr_of(s.id) {
                s.attached -= 1;
                return true;
            }
        }
        false
    })
}
