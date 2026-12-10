//! mq_timedreceive(2), x86-64 syscall 243. Linux: https://man7.org/linux/man-pages/man2/mq_timedreceive.2.html
//! Stub: returns -ENOSYS. Its parity item is `mq_timedreceive` (ref/sysfuzz/gen/mq_timedreceive.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
