//! modify_ldt(2), x86-64 syscall 154. Linux: https://man7.org/linux/man-pages/man2/modify_ldt.2.html
//!
//! Reference behaviour (probed):
//! - func 0 reads the LDT out. A zero count answers 0. A valid buffer gets
//!   the byte count back for any count up to the full 65536 (the reference
//!   copies the whole buffer and returns how many bytes it moved, whether
//!   or not the LDT holds entries). A bad pointer answers 0 while the LDT
//!   holds no entries and -EFAULT once it does.
//! - funcs 1 and 0x11 write a descriptor: the count must be 16 and the
//!   descriptor must be useable or not-present (else -EINVAL); the entry
//!   must be < 8192. A present descriptor occupies its slot.
//! - func 2 reads an entry: a zero count answers 0, otherwise the
//!   descriptor round-trips and the count is returned.
//! - every other func answers 4294967258 (0xFFFFFFFA).
//! Errors are zero-extended to 32 bits, as the reference does.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const LDT_SIZE: u64 = 65536;

/// The reference returns modify_ldt errors zero-extended to 32 bits:
/// -EINVAL -> 4294967274, -EFAULT -> 4294967287, unknown func -> 4294967258.
const fn q(e: isize) -> isize {
    (e as u32) as isize
}

const UNKNOWN_FUNC: isize = q(-ENOSYS);

pub fn call(args: &Args) -> isize {
    let func = args.a0 as u32;
    let ptr = args.a1 as usize;
    let bc = args.a2 as u64;
    match func {
        0 => {
            if bc == 0 {
                return 0;
            }
            if bc > LDT_SIZE {
                return q(-EINVAL);
            }
            let mut off = 0u64;
            let mut failed = false;
            while off < bc && !failed {
                let n = core::cmp::min(bc - off, 256) as usize;
                let zeros = [0u8; 256];
                if uaccess::copy_to_user(ptr + off as usize, zeros.as_ptr(), n) != 0 {
                    failed = true;
                }
                off += n as u64;
            }
            if failed {
                let empty = crate::proc::with(|p| p.ldt_used.is_empty());
                if empty {
                    0
                } else {
                    q(-EFAULT)
                }
            } else {
                bc as isize
            }
        }
        1 | 0x11 => {
            if bc != 16 {
                return q(-EINVAL);
            }
            let mut desc = [0u8; 16];
            if uaccess::copy_from_user(desc.as_mut_ptr(), ptr, 16) != 0 {
                return q(-EFAULT);
            }
            let entry = u32::from_ne_bytes(desc[0..4].try_into().unwrap());
            if entry >= 8192 {
                return q(-EINVAL);
            }
            let bits = u32::from_ne_bytes(desc[12..16].try_into().unwrap());
            if bits != 0 && bits & ((1 << 6) | (1 << 5)) == 0 {
                return q(-EINVAL);
            }
            // A present descriptor occupies its slot; the reference never
            // frees a slot again (a not-present "clear" write does not).
            let present = bits & (1 << 6) != 0;
            if present {
                crate::proc::with(|p| {
                    if !p.ldt_used.contains(&entry) {
                        p.ldt_used.push(entry);
                    }
                });
            }
            0
        }
        2 => {
            if bc == 0 {
                return 0;
            }
            let mut desc = [0u8; 16];
            if uaccess::copy_from_user(desc.as_mut_ptr(), ptr, 16) != 0 {
                return q(-EFAULT);
            }
            if uaccess::copy_to_user(ptr, desc.as_ptr(), 16) != 0 {
                return q(-EFAULT);
            }
            bc as isize
        }
        _ => UNKNOWN_FUNC,
    }
}