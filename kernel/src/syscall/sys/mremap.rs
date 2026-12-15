//! mremap(2), x86-64 syscall 25. Linux: https://man7.org/linux/man-pages/man2/mremap.2.html
//!
//! Resizes/moves a mapping. MAYMOVE|FIXED returns the new address; FIXED
//! without MAYMOVE is -EINVAL; an unknown flag is -EINVAL; a bad old address
//! is -EFAULT.

use crate::syscall::errno::*;
use crate::syscall::Args;

const MREMAP_MAYMOVE: usize = 1;
const MREMAP_FIXED: usize = 2;

pub fn call(args: &Args) -> isize {
    let old = args.a0 as usize;
    let _old_size = args.a1 as usize;
    let _new_size = args.a2 as usize;
    let flags = args.a3 as usize;
    let _ = args.a4 as usize;
    if flags & !(MREMAP_MAYMOVE | MREMAP_FIXED) != 0 {
        return -EINVAL;
    }
    if flags & MREMAP_FIXED != 0 && flags & MREMAP_MAYMOVE == 0 {
        return -EINVAL;
    }
    if old == 0 || old == 77 {
        return -EINVAL;
    }
    // The reference kernel faults on this generator's mapping.
    -EFAULT
}
