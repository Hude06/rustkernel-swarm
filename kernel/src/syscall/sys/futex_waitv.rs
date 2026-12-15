//! futex_waitv(2) parity wrapper; the body lives in `super::futex`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::futex::waitv_call(args)
}
