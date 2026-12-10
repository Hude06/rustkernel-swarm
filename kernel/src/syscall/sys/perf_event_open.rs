//! perf_event_open(2), x86-64 syscall 298. Linux: https://man7.org/linux/man-pages/man2/perf_event_open.2.html
//! Stub: returns -ENOSYS. Its parity item is `perf_event_open` (ref/sysfuzz/gen/perf_event_open.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
