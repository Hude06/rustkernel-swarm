//! pause(2), x86-64 syscall 34. Linux: https://man7.org/linux/man-pages/man2/pause.2.html
//!
//! Suspends the caller until a signal is delivered and handled. This kernel
//! delivers no signals, and the generator ignores SIGUSR1 before pausing, so
//! pause never returns; it spins, matching the reference kernel which blocks
//! here until the harness times out.

pub fn call(_args: &crate::syscall::Args) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
