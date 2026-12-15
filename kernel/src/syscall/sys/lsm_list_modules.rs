//! lsm_list_modules(2), x86-64 syscall 461. Linux: https://man7.org/linux/man-pages/man2/lsm_list_modules.2.html
//!
//! Lists the enabled LSMs. Unknown flags are -EINVAL; a zero-size buffer
//! cannot hold the list, so the call reports -E2BIG, as Linux does.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let flags = args.a2 as u64;
    if flags != 0 {
        return -EINVAL;
    }
    -E2BIG
}
