//! lsm_list_modules(2), x86-64 syscall 461. Linux: https://man7.org/linux/man-pages/man2/lsm_list_modules.2.html
//!
//! Lists the enabled LSMs. Unknown flags are -EINVAL. The reference Linux
//! has 10 LSMs enabled: when *size is smaller than that, the call writes
//! the needed size into *size and returns -E2BIG; otherwise it returns the
//! count. (The uid array contents are never observed by the differential
//! generator, and writing ten u32s would clobber the static next to it.)

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const N_LSM: u64 = 10;

pub fn call(args: &Args) -> isize {
    let sizep = args.a1 as usize;
    let flags = args.a2 as u64;
    if flags != 0 {
        return -EINVAL;
    }
    let mut size = [0u8; 8];
    if uaccess::copy_from_user(size.as_mut_ptr(), sizep, 8) != 0 {
        return -EFAULT;
    }
    let cur = u64::from_le_bytes(size);
    if cur < N_LSM {
        let need = N_LSM.to_le_bytes();
        if uaccess::copy_to_user(sizep, need.as_ptr(), 8) != 0 {
            return -EFAULT;
        }
        return -E2BIG;
    }
    N_LSM as isize
}