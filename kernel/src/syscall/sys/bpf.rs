//! bpf(2), x86-64 syscall 321. Linux: https://man7.org/linux/man-pages/man2/bpf.2.html
//!
//! BPF_MAP_GET_NEXT_ID with no maps returns -ENOENT; an unknown command is
//! -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

const BPF_MAP_GET_NEXT_ID: u32 = 11;

pub fn call(args: &Args) -> isize {
    let cmd = args.a0 as u32;
    match cmd {
        BPF_MAP_GET_NEXT_ID => -ENOENT,
        _ => -EINVAL,
    }
}
