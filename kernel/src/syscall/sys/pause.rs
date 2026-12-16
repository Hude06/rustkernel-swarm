//! pause(2), x86-64 syscall 34. Linux: https://man7.org/linux/man-pages/man2/pause.2.html
//!
//! Suspends the caller until a signal arrives; then returns -EINTR (the
//! handler runs on the way back to user mode). The syscall entry clears IF
//! (IA32_FMASK), so the wait loop re-enables interrupts: otherwise the PIT
//! timer that drives alarm/itimer SIGALRM could never be taken and pause()
//! would hang forever.

use crate::syscall::errno::EINTR;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    // SAFETY: enabling maskable interrupts for the wait; the timer ISR only
    // counts deadlines and marks signals pending, it never switches tasks.
    unsafe { core::arch::asm!("sti", options(nomem, nostack, preserves_flags)) };
    let mut r = -EINTR;
    loop {
        if crate::signal::deliver::sig_ready() {
            break;
        }
        crate::task::yield_now();
    }
    // SAFETY: restoring the syscall-entry interrupt state.
    unsafe { core::arch::asm!("cli", options(nomem, nostack, preserves_flags)) };
    r = -EINTR;
    r
}
