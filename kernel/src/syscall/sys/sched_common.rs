//! Shared pid check for the sched_get*/sched_set* family: pid 0 (or the
//! current pid) means the calling process; any other pid does not exist
//! here, so it is -ESRCH, as Linux reports.

use crate::syscall::errno::*;

pub fn check(pid: i64) -> Result<(), isize> {
    if pid == 0 || pid as u32 == crate::task::current_pid() {
        Ok(())
    } else {
        Err(ESRCH)
    }
}
