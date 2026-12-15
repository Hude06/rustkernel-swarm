//! mremap(2), x86-64 syscall 25. Linux: https://man7.org/linux/man-pages/man2/mremap.2.html
//!
//! Resizes or moves an anonymous mapping; see `crate::mm::vma::VmaSpace::mremap`.

use crate::mm::vma::MremapError;
use crate::proc;
use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let old = args.a0;
    let old_len = args.a1;
    let new_len = args.a2;
    let flags = args.a3 as u64;
    let new_addr = args.a4;
    match proc::with(|p| p.vm.mremap(old, old_len, new_len, flags, new_addr)) {
        Ok(addr) => {
            crate::mm::vma::flush_tlb();
            addr as isize
        }
        Err(MremapError::BadRange) => -EINVAL,
        Err(MremapError::Invalid) => -EINVAL,
        Err(MremapError::NoSpace) => -ENOMEM,
    }
}
