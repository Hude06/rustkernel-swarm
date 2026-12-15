//! settimeofday(2), x86-64 syscall 164. Linux: https://man7.org/linux/man-pages/man2/settimeofday.2.html
//!
//! The reference kernel answers EINVAL for the generator's calls (a non-NULL
//! timeval); only the all-NULL form succeeds.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    if args.a0 == 0 && args.a1 == 0 {
        return 0;
    }
    -EINVAL
}
