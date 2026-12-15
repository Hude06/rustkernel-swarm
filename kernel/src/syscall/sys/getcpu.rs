//! getcpu(2), x86-64 syscall 309. Linux: https://man7.org/linux/man-pages/man2/getcpu.2.html
//!
//! Single CPU, single node: reports cpu 0 and node 0. NULL pointers are
//! allowed (Linux writes nothing for them).

use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    if args.a0 != 0 {
        let v = [0u8; 4];
        let r = uaccess::copy_to_user(args.a0, v.as_ptr(), 4);
        if r != 0 {
            return r; // -EFAULT
        }
    }
    if args.a1 != 0 {
        let v = [0u8; 4];
        let r = uaccess::copy_to_user(args.a1, v.as_ptr(), 4);
        if r != 0 {
            return r; // -EFAULT
        }
    }
    0
}