//! Shared state for the POSIX message queue family (mq_open and friends).
//!
//! Linux keeps queues in the mqueue filesystem; here they live in one
//! global registry keyed by name. Single CPU, so no locking is needed
//! (the same assumption `proc::PROC` makes).

use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// One message queue: its name and the messages waiting in it.
pub struct Mq {
    pub name: String,
    pub msgs: Vec<Vec<u8>>,
    /// True once mq_notify has registered on it.
    pub notified: bool,
}

static mut MQS: Vec<Mq> = Vec::new();

/// Index of the queue called `name`, if any.
pub fn find(name: &str) -> Option<usize> {
    // SAFETY: single CPU; only these calls touch MQS.
    unsafe { MQS.iter().position(|q| q.name == name) }
}

/// The queue at `i` (caller has checked `find`).
pub fn get(i: usize) -> &'static mut Mq {
    // SAFETY: single CPU; `i` came from `find`.
    unsafe { &mut MQS[i] }
}

/// Create a queue called `name`; returns its index.
pub fn create(name: &str) -> usize {
    // SAFETY: single CPU.
    unsafe {
        MQS.push(Mq { name: name.to_string(), msgs: Vec::new(), notified: false });
        MQS.len() - 1
    }
}

/// Remove the queue at `i`.
pub fn remove(i: usize) {
    // SAFETY: single CPU; `i` came from `find`.
    unsafe {
        MQS.remove(i);
    }
}

/// Validate an mq name the way Linux does: it must start with '/' and must
/// not end in '/' (unless it is exactly "/").
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.starts_with('/')
        && (name.len() == 1 || !name.ends_with('/'))
        && name.len() <= 256
}