//! futex_wait(2) parity wrapper; the body lives in `super::futex`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::futex::wait_call(args)
}
