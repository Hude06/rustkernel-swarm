//! uaccess: copying between kernel and user memory.
//!
//! Every syscall that takes or returns a pointer goes through here. The range
//! is checked against the page tables of the address space currently loaded in
//! CR3 (every page present *and* user-reachable) before a single byte is read
//! or written, so a bad user pointer returns `-EFAULT` and never faults the
//! kernel. This mirrors Linux's `copy_from_user`/`copy_to_user`/
//! `strncpy_from_user` contract: 0 on success, `-EFAULT` on a bad pointer.

use crate::mm::frame::FRAME_SIZE;
use crate::mm::pagetable;
use crate::syscall::errno::EFAULT;

/// True when `[va, va + len)` may be accessed: demand pages of the current
/// space are filled first (as a user access would fault them in), then every
/// page must be present and user-reachable.
fn user_ok(va: usize, len: usize, write: bool) -> bool {
    if !pagetable::check_user_range(va, len) {
        crate::mm::vma::fault_in_user(va, len, write);
    }
    pagetable::check_user_range(va, len)
}

/// Copy `n` bytes from the user pointer `user_src` into `dst`.
/// 0 on success, `-EFAULT` if any byte of the range is not user-mapped.
pub fn copy_from_user(dst: *mut u8, user_src: usize, n: usize) -> isize {
    if !user_ok(user_src, n, false) {
        return -EFAULT;
    }
    // SAFETY: the range was just checked, and `dst` is kernel memory the
    // caller guarantees.
    unsafe {
        core::ptr::copy_nonoverlapping(user_src as *const u8, dst, n);
    }
    0
}

/// Copy `n` bytes from `src` into the user pointer `user_dst`.
/// 0 on success, `-EFAULT` if any byte of the range is not user-mapped.
pub fn copy_to_user(user_dst: usize, src: *const u8, n: usize) -> isize {
    if !user_ok(user_dst, n, true) {
        return -EFAULT;
    }
    // SAFETY: as in `copy_from_user`.
    unsafe {
        core::ptr::copy_nonoverlapping(src, user_dst as *mut u8, n);
    }
    0
}

/// Copy a `Copy` value from the user pointer `user_src` into `dst`.
#[allow(dead_code)] // syscall files use these as they land
#[inline]
pub fn copy_from_user_typed<T: Copy>(dst: *mut T, user_src: usize) -> isize {
    copy_from_user(dst as *mut u8, user_src, core::mem::size_of::<T>())
}

/// Copy a `Copy` value from `src` into the user pointer `user_dst`.
#[allow(dead_code)] // syscall files use these as they land
#[inline]
pub fn copy_to_user_typed<T: Copy>(user_dst: usize, src: *const T) -> isize {
    copy_to_user(user_dst, src as *const u8, core::mem::size_of::<T>())
}

/// Copy the NUL-terminated string at the user pointer `user_src` into `dst`,
/// at most `max` bytes, as Linux's `strncpy_from_user` does: returns the
/// string length without the NUL, or `max` when the string is longer than
/// `max` (no NUL is written in that case), or `-EFAULT` if a page before the
/// end of the string is not user-mapped.
pub fn strncpy_from_user(dst: *mut u8, user_src: usize, max: usize) -> isize {
    let mut i = 0;
    let mut checked_page = usize::MAX;
    while i < max {
        let page = (user_src + i) & !(FRAME_SIZE - 1);
        if page != checked_page {
            if !user_ok(page, FRAME_SIZE, false) {
                return -EFAULT;
            }
            checked_page = page;
        }
        // SAFETY: `page` was just checked to be present and user-mapped.
        let b = unsafe { core::ptr::read_volatile((user_src + i) as *const u8) };
        // SAFETY: `dst` is kernel memory of at least `max` bytes.
        unsafe { *dst.add(i) = b };
        if b == 0 {
            return i as isize;
        }
        i += 1;
    }
    max as isize
}

/// Boot-time proof that the module works: map a page into a fresh user address
/// space, copy through it, and confirm bad pointers give `-EFAULT`. Prints one
/// line per check and returns the number that passed (4).
pub fn selftest() -> usize {
    use crate::mm::frame::{alloc_frame, dealloc_frame};
    use crate::mm::pagetable::{AddressSpace, PageFlags};

    const VA: usize = 0x0000_0000_1000_0000; // 256 MiB: free user space
    let mut pass = 0;
    let Some(frame) = alloc_frame() else {
        crate::println!("rustkernel: uaccess: no frame for self-test");
        return pass;
    };
    let mut user = match AddressSpace::new_user() {
        Ok(u) => u,
        Err(_) => {
            dealloc_frame(frame);
            return pass;
        }
    };
    if user.map_page(VA, frame, PageFlags::READ_WRITE).is_err() {
        drop(user);
        dealloc_frame(frame);
        return pass;
    }
    user.activate();

    // 1. copy_to_user then read the page back through the mapping.
    let src = [0xde, 0xad, 0xbe, 0xef, 0x01, 0x02, 0x03, 0x04];
    let to_ok = copy_to_user(VA, src.as_ptr(), src.len()) == 0
        && unsafe { core::slice::from_raw_parts(VA as *const u8, src.len()) } == src;

    // 2. copy_from_user reads the same bytes back.
    let mut back = [0u8; 8];
    let from_ok = copy_from_user(back.as_mut_ptr(), VA, back.len()) == 0 && back == src;

    // 3. A pointer to an unmapped page gives -EFAULT, in both directions.
    let bad = 0x0000_0000_4000_0000;
    let fault_ok = copy_to_user(bad, src.as_ptr(), 4) == -EFAULT
        && copy_from_user(back.as_mut_ptr(), bad, 4) == -EFAULT
        && strncpy_from_user(back.as_mut_ptr(), bad, 8) == -EFAULT;

    // 4. strncpy_from_user: a terminated string gives its length without the
    // NUL; an unterminated one gives `max`. Zero the page first: a fresh
    // frame is not guaranteed to be zeroed.
    unsafe { core::ptr::write_bytes(VA as *mut u8, 0, 8); };
    unsafe { core::ptr::write_volatile(VA as *mut u8, b'h'); };
    let mut out = [0u8; 8];
    let strncpy_ok = strncpy_from_user(out.as_mut_ptr(), VA, 8) == 1 && out[0] == b'h';
    // Fill the page with non-NUL bytes and confirm the max-length answer.
    unsafe { core::ptr::write_bytes(VA as *mut u8, b'x', 4); };
    let strncpy_max_ok = strncpy_from_user(out.as_mut_ptr(), VA, 4) == 4;

    AddressSpace::kernel().activate();
    drop(user);
    dealloc_frame(frame);

    if to_ok {
        pass += 1;
    }
    crate::println!("rustkernel: uaccess: copy_to_user/copy_from_user {}", if to_ok && from_ok { "ok" } else { "FAIL" });
    if from_ok {
        pass += 1;
    }
    if fault_ok {
        pass += 1;
    }
    crate::println!("rustkernel: uaccess: bad pointer gives -EFAULT {}", if fault_ok { "ok" } else { "FAIL" });
    if strncpy_ok && strncpy_max_ok {
        pass += 1;
    }
    crate::println!("rustkernel: uaccess: strncpy_from_user {}", if strncpy_ok && strncpy_max_ok { "ok" } else { "FAIL" });
    pass
}