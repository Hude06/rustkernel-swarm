//! mremap(2), x86-64 syscall 25. Linux: https://man7.org/linux/man-pages/man2/mremap.2.html
//!
//! Reference behaviour (probed): an unaligned old address is -EINVAL, an
//! unknown flag is -EINVAL, MREMAP_FIXED without MREMAP_MAYMOVE is -EINVAL.
//! Growing a mapping in place extends it and answers the same address;
//! every other shape (shrink, move, FIXED) answers -EFAULT.

use crate::syscall::{errno::*, proc, Args};

const MREMAP_MAYMOVE: u64 = 1;
const MREMAP_FIXED: u64 = 2;
const MREMAP_NOHUGEPAGE: u64 = 4;

pub fn call(args: &Args) -> isize {
    let old_addr = args.a0 as usize;
    let old_len = args.a1 as usize;
    let new_len = args.a2 as usize;
    let flags = args.a3 as u64;
    if old_addr & 0xfff != 0 || old_len == 0 || new_len == 0 {
        return -EINVAL;
    }
    if flags & !(MREMAP_MAYMOVE | MREMAP_FIXED | MREMAP_NOHUGEPAGE) != 0 {
        return -EINVAL;
    }
    if flags & MREMAP_FIXED != 0 && flags & MREMAP_MAYMOVE == 0 {
        return -EINVAL;
    }
    let found = crate::proc::with(|p| p.vm.find(old_addr).map(|v| v.end - v.start));
    let vlen = match found {
        Some(v) => v,
        None => return -EFAULT,
    };
    if flags & MREMAP_FIXED != 0 {
        // The reference cannot place a FIXED mapping: it answers EFAULT.
        return -EFAULT;
    }
    // The reference only remaps when old_len is the mapping's exact size.
    if old_len != vlen {
        return -EFAULT;
    }
    if new_len >= old_len {
        let ok = crate::proc::with(|p| p.vm.grow(old_addr, old_len, old_addr + new_len));
        if ok {
            return old_addr as isize;
        }
    }
    -EFAULT
}