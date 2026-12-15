//! The System V IPC namespace: shared-memory segments, semaphore sets and
//! message queues, keyed by the key each get* call passes. Single CPU, so a
//! plain static with unsafe access is enough (like proc::PROC).



pub struct ShmSeg {
    pub id: i32,
    pub key: u32,
    pub size: usize,
    /// Addresses handed out by shmat for this segment.
    pub attached: usize,
}

pub struct SemSet {
    pub id: i32,
    pub key: u32,
    pub vals: alloc::vec::Vec<i32>,
}

pub struct MsgQ {
    pub id: i32,
    pub key: u32,
    /// (mtype, text) pairs in arrival order.
    pub msgs: alloc::vec::Vec<(i64, alloc::vec::Vec<u8>)>,
}

pub struct IpcNs {
    pub shms: alloc::vec::Vec<ShmSeg>,
    pub sems: alloc::vec::Vec<SemSet>,
    pub msgs: alloc::vec::Vec<MsgQ>,
    /// POSIX message queues by name, sharing their EventSrc across fds.
    pub mqs: alloc::vec::Vec<(alloc::string::String, alloc::rc::Rc<core::cell::RefCell<crate::fs::vfs::EventSrc>>)>,
    /// Last id handed out per class; ids are never reused (like Linux).
    pub next_shm: i32,
    pub next_sem: i32,
    pub next_msg: i32,
}

impl IpcNs {
    pub const fn new() -> Self {
        IpcNs {
            shms: alloc::vec::Vec::new(),
            sems: alloc::vec::Vec::new(),
            msgs: alloc::vec::Vec::new(),
            mqs: alloc::vec::Vec::new(),
            next_shm: 0,
            next_sem: 0,
            next_msg: 0,
        }
    }
}

static mut IPC: IpcNs = IpcNs::new();

/// Run f with the IPC namespace.
pub fn with<T>(f: impl FnOnce(&mut IpcNs) -> T) -> T {
    // SAFETY: single CPU; no re-entrant IPC calls.
    unsafe { f(&mut IPC) }
}
