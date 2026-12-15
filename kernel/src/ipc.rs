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
    /// Per-class SysV IPC id allocation state (Linux's seq/cyclic-idr scheme).
    pub id_shm: IdState,
    pub id_sem: IdState,
    pub id_msg: IdState,
}

/// Linux's SysV IPC id state: a sequence number and the cyclic idr cursor.
/// The id handed out is `(seq << 15) | idx`; idx comes from a cyclic idr over
/// `[0, max(in_use*3/2, 64))` capped at 32768, and seq bumps whenever idx
/// wraps (ipc_idr_alloc in ipc/util.c).
pub struct IdState {
    pub seq: u32,
    pub last_idx: i32,
    pub idr_next: u32,
}

impl IpcNs {
    pub const fn new() -> Self {
        IpcNs {
            shms: alloc::vec::Vec::new(),
            sems: alloc::vec::Vec::new(),
            msgs: alloc::vec::Vec::new(),
            mqs: alloc::vec::Vec::new(),
            id_shm: IdState { seq: 0, last_idx: -1, idr_next: 0 },
            id_sem: IdState { seq: 0, last_idx: -1, idr_next: 0 },
            id_msg: IdState { seq: 0, last_idx: -1, idr_next: 0 },
        }
    }
}

/// The smallest free idx in `[from, to]`, or None.
fn find_free(used: &[i32], from: i32, to: i32) -> Option<i32> {
    let mut i = if from < 0 { 0 } else { from };
    while i <= to {
        if !used.iter().any(|&id| (id & 0x7fff) == i) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Allocate the next SysV IPC id for a class, mirroring Linux's ipc_addid /
/// ipc_idr_alloc: a cyclic idr over `[0, max(in_use*3/2, 64))` capped at
/// 32768, with the sequence number bumped on each wrap. `live` are the ids of
/// the class's existing objects.
pub fn alloc_ipc_id(live: &[i32], st: &mut IdState) -> i32 {
    const IPCMNI: i32 = 1 << 15;
    const MIN_CYCLE: i32 = 64;
    let end = (((live.len() as i32) * 3 / 2).max(MIN_CYCLE)).min(IPCMNI);
    let max = end - 1;
    let start = 0i32;
    let mut id = st.idr_next as i32;
    if id < start {
        id = start;
    }
    let mut idx = find_free(live, id, max);
    if idx.is_none() && id > start {
        idx = find_free(live, start, max);
    }
    let idx = idx.expect("ipc id space exhausted");
    st.idr_next = idx as u32 + 1;
    if idx <= st.last_idx {
        st.seq += 1;
        if st.seq >= (i32::MAX >> 15) as u32 {
            st.seq = 0;
        }
    }
    st.last_idx = idx;
    ((st.seq as i32) << 15) + idx
}

static mut IPC: IpcNs = IpcNs::new();

/// Run f with the IPC namespace.
pub fn with<T>(f: impl FnOnce(&mut IpcNs) -> T) -> T {
    // SAFETY: single CPU; no re-entrant IPC calls.
    unsafe { f(&mut IPC) }
}
