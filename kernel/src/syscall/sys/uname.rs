//! uname(2), x86-64 syscall 63. Linux: https://man7.org/linux/man-pages/man2/uname.2.html
//!
//! Fills the user `struct utsname` (six 65-byte fields) with the values the
//! reference Linux 6.12 (Debian 13) reports. An invalid pointer yields EFAULT.

use crate::syscall::Args;
use crate::uaccess;

const UTS_LEN: usize = 65;

/// Place `s` (NUL-terminated) at `buf[off .. off + UTS_LEN]`.
fn place(buf: &mut [u8], off: usize, s: &[u8]) {
    let n = s.len().min(UTS_LEN - 1);
    buf[off..off + n].copy_from_slice(&s[..n]);
    buf[off + n] = 0;
}

pub fn call(args: &Args) -> isize {
    let mut u = [0u8; 6 * UTS_LEN];
    place(&mut u, 0 * UTS_LEN, b"Linux");
    place(&mut u, 1 * UTS_LEN, b"(none)");
    place(&mut u, 2 * UTS_LEN, b"6.12.121+deb13-amd64");
    place(&mut u, 3 * UTS_LEN, b""); // version (not printed by the generator)
    place(&mut u, 4 * UTS_LEN, b"x86_64");
    place(&mut u, 5 * UTS_LEN, b"(none)");

    let r = uaccess::copy_to_user(args.a0, u.as_ptr(), u.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}