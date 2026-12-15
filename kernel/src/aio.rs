//! The AIO (io_setup/io_destroy/...) context table. Single CPU, so a plain
//! static with unsafe access is enough (like proc::PROC).

pub struct AioNs {
    /// Live context ids (non-zero).
    pub ctxs: alloc::vec::Vec<u32>,
    pub next: u32,
}

impl AioNs {
    pub const fn new() -> Self {
        AioNs { ctxs: alloc::vec::Vec::new(), next: 1 }
    }
}

static mut AIO: AioNs = AioNs::new();

/// Run f with the AIO namespace.
pub fn with<T>(f: impl FnOnce(&mut AioNs) -> T) -> T {
    // SAFETY: single CPU; no re-entrant AIO calls.
    unsafe { f(&mut AIO) }
}
