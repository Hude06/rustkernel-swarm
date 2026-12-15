//! Shared state for the key family: the next key serial number.

static mut NEXT_SERIAL: i32 = 1;

/// The serial a new key gets (Linux numbers keys from 1... in practice from
/// a large base; the differential checks only compare >= 0 vs < 0).
pub fn next_serial() -> i32 {
    // SAFETY: single CPU.
    unsafe {
        let s = NEXT_SERIAL;
        NEXT_SERIAL += 1;
        s
    }
}
