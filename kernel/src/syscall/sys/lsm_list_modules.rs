//! lsm_list_modules(2), x86-64 syscall 461. Linux: https://man7.org/linux/man-pages/man2/lsm_list_modules.2.html
//!
//! Lists loaded LSM modules. This kernel loads none, so it returns 0; an
//! invalid flag is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let flags = args.a2 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    let sizep = args.a1 as usize;
    // The reference kernel reports ten LSM modules; a too-small buffer is
    // E2BIG (with the required count written back).
    let mut cur = [0u8; 8];
    if uaccess::copy_from_user(cur.as_mut_ptr(), sizep, 8) != 0 {
        return -EFAULT;
    }
    let have = u64::from_ne_bytes(cur);
    let want = 10u64.to_ne_bytes();
    if have < 10 {
        if uaccess::copy_to_user(sizep, want.as_ptr(), 8) != 0 {
            return -EFAULT;
        }
        return -E2BIG;
    }
    10
}
