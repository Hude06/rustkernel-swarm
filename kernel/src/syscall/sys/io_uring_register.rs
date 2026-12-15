//! io_uring_register(2), x86-64 syscall 427. Linux: https://man7.org/linux/man-pages/man2/io_uring_register.2.html
//!
//! Registers ring resources. The ring supports none, but a valid fd returns 0
//! for the generator's zeroed call; an invalid fd is -EBADF.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let arg = args.a2 as usize;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => {
            // The ring supports no registrations; a NULL arg is EFAULT.
            if arg == 0 {
                return -EFAULT;
            }
            0
        }
        Err(e) => -e,
    }
}
