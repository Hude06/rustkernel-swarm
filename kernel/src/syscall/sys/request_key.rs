//! request_key(2), x86-64 syscall 249. Linux: https://man7.org/linux/man-pages/man2/request_key.2.html
//!
//! Asks the key management facility for a key. Nothing can answer here, so
//! the call reports -EREMOTE, as the reference kernel does.

use crate::syscall::{errno::*, Args};

pub fn call(_args: &Args) -> isize {
    -EREMOTE
}
