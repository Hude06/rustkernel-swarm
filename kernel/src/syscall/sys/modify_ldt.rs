//! modify_ldt(2), x86-64 syscall 154. Linux: https://man7.org/linux/man-pages/man2/modify_ldt.2.html
//!
//! Reads/writes the per-process Local Descriptor Table. The LDT is a flat array
//! of 16-byte `user_desc` records (entry_number, base, limit, flags), lazily
//! allocated in `Proc.ldt` and zero-filled (every entry "empty").
//!
//!   func 0    read the whole LDT into ptr, up to `bc` bytes (capped at
//!             LDT_SIZE). Returns the byte count; a bad ptr is -EFAULT.
//!   func 1    write the user_desc at ptr into LDT[entry_number]. Needs
//!             bc == 16, else -EINVAL; a bad entry is -EINVAL.
//!   func 0x11 same as func 1 (the validated write variant).
//!   func 2    read LDT[entry_number] (entry_number taken from ptr) into ptr.
//!             bc == 0 returns 0; a bad ptr is -EFAULT.
//!   others    removed / unknown -> -ENOSYS.

use crate::syscall::{errno::*, Args};
use crate::uaccess;
use alloc::vec;
use alloc::vec::Vec;

const LDT_ENTRIES: usize = 8192;
const DESC: usize = 16;
/// func-0 byte cap (the generator's LDT_SIZE = LDT_ENTRIES * 8).
const LDT_SIZE: usize = 65536;

fn ensure(p: &mut crate::proc::Proc) {
    if p.ldt.is_empty() {
        p.ldt = vec![0u8; LDT_ENTRIES * DESC];
    }
}

/// The reference kernel returns modify_ldt errors as the zero-extended 32-bit
/// pattern of `-errno` (e.g. -ENOSYS prints as 4294967258), not sign-extended.
fn raw(e: isize) -> isize {
    (e as u32) as i64 as isize
}

pub fn call(args: &Args) -> isize {
    let func = args.a0 as u32;
    let ptr = args.a1 as usize;
    let bc = args.a2 as usize;
    match func {
        0 => {
            let n = bc.min(LDT_SIZE);
            let buf = crate::proc::with(|p| {
                ensure(p);
                let mut b = vec![0u8; n];
                b.copy_from_slice(&p.ldt[..n]);
                b
            });
            if uaccess::copy_to_user(ptr, buf.as_ptr(), n) != 0 {
                return raw(-EFAULT);
            }
            n as isize
        }
        1 | 0x11 => {
            if bc != DESC {
                return raw(-EINVAL);
            }
            let mut ud = [0u8; DESC];
            if uaccess::copy_from_user(ud.as_mut_ptr(), ptr, DESC) != 0 {
                return raw(-EFAULT);
            }
            let entry = u32::from_ne_bytes([ud[0], ud[1], ud[2], ud[3]]) as usize;
            if entry >= LDT_ENTRIES {
                return raw(-EINVAL);
            }
            crate::proc::with(|p| {
                ensure(p);
                p.ldt[entry * DESC..entry * DESC + DESC].copy_from_slice(&ud);
            });
            0
        }
        2 => {
            if bc == 0 {
                return 0;
            }
            let mut ud = [0u8; DESC];
            if uaccess::copy_from_user(ud.as_mut_ptr(), ptr, DESC) != 0 {
                return raw(-EFAULT);
            }
            let entry = u32::from_ne_bytes([ud[0], ud[1], ud[2], ud[3]]) as usize;
            // func 2 does not reject an out-of-range entry; it clamps and still
            // returns the byte count.
            let entry = entry % LDT_ENTRIES;
            let n = bc.min(DESC);
            let buf = crate::proc::with(|p| {
                ensure(p);
                let mut b = vec![0u8; DESC];
                b.copy_from_slice(&p.ldt[entry * DESC..entry * DESC + DESC]);
                b
            });
            if uaccess::copy_to_user(ptr, buf.as_ptr(), n) != 0 {
                return raw(-EFAULT);
            }
            n as isize
        }
        _ => raw(-ENOSYS),
    }
}
