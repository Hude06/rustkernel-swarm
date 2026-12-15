//! bpf(2), x86-64 syscall 321. Linux: https://man7.org/linux/man-pages/man2/bpf.2.html
//!
//! BPF_MAP_GET_NEXT_ID walks the map id space; with no maps at all the
//! answer is -ENOENT. An unknown command is -EINVAL.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const BPF_MAP_GET_NEXT_ID: usize = 11;

pub fn call(args: &Args) -> isize {
    let cmd = args.a0;
    let attr = args.a1 as usize;
    match cmd {
        BPF_MAP_GET_NEXT_ID => {
            let mut v = [0u8; 4];
            if uaccess::copy_from_user(v.as_mut_ptr(), attr, 4) != 0 {
                return -EFAULT;
            }
            // No maps exist, so there is no next id.
            -ENOENT
        }
        _ => -EINVAL,
    }
}
