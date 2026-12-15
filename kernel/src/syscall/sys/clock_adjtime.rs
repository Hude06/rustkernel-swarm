//! clock_adjtime(2), x86-64 syscall 305. Linux: https://man7.org/linux/man-pages/man2/clock_adjtime.2.html
//!
//! Adjusts a clock by a timex structure. The clock id is validated as for
//! `clock_gettime`; this kernel has no frequency adjustment, so a valid clock
//! reports EOPNOTSUPP (as the reference does) and an invalid one EINVAL.

use crate::syscall::errno::{EINVAL, EOPNOTSUPP};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    -EOPNOTSUPP
}
