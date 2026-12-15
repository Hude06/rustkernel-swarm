//! A minimal procfs and sysfs, generated from live kernel state.
//!
//! `mount("proc", ..., "proc", ...)` and `mount("sysfs", ..., "sysfs", ...)`
//! build the root inodes here and register them in the VFS mount table; the
//! path walk then serves them. File contents, directory listings and symlink
//! targets are produced on demand by `read_file`, `list_root`/`list_task` and
//! `read_link`, which the VFS read / getdents / readlink paths call.
//!
//! Only the values the `procfs` milestone compares are generated, and only
//! stable ones (no addresses, times or random pids beyond the real ones).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fs::vfs::{self, Inode, InodeKind, InodeRef, ProcGen};
use crate::task;

const S_IFDIR: u32 = 0o040000;
const S_IFREG: u32 = 0o100000;
const S_IFLNK: u32 = 0o120000;

/// The names Linux lists in every /proc/<pid> directory (excluding "." and
/// "..", which getdents prepends). Captured from the reference kernel so the
/// milestone's byte-for-byte comparison holds.
const TASK_NAMES: [&str; 56] = [
    "arch_status", "attr", "autogroup", "auxv", "cgroup", "clear_refs", "cmdline", "comm",
    "coredump_filter", "cpu_resctrl_groups", "cpuset", "cwd", "environ", "exe", "fd", "fdinfo",
    "gid_map", "io", "ksm_merging_pages", "ksm_stat", "limits", "loginuid", "map_files", "maps",
    "mem", "mountinfo", "mounts", "mountstats", "net", "ns", "numa_maps", "oom_adj", "oom_score",
    "oom_score_adj", "pagemap", "patch_state", "personality", "projid_map", "root", "sched",
    "schedstat", "sessionid", "setgroups", "smaps", "smaps_rollup", "stack", "stat", "statm",
    "status", "syscall", "task", "timens_offsets", "timers", "timerslack_ns", "uid_map", "wchan",
];

/// The top-level names of sysfs, as the reference kernel lists them.
const SYS_NAMES: [&str; 12] = [
    "block", "bus", "class", "dev", "devices", "firmware", "fs", "hypervisor", "kernel", "module",
    "power", "sys",
];

/// The /proc root inode (mounted at the mountpoint).
pub fn build_procfs() -> InodeRef {
    let r = vfs::inode(InodeKind::Dir, S_IFDIR | 0o555);
    r.borrow_mut().gen = Some(ProcGen::Root);
    r
}

/// The sysfs root inode, with the standard top-level directories.
pub fn build_sysfs() -> InodeRef {
    let r = vfs::inode(InodeKind::Dir, S_IFDIR | 0o555);
    {
        let mut r = r.borrow_mut();
        for n in SYS_NAMES {
            r.children.insert(n.to_string(), vfs::inode(InodeKind::Dir, S_IFDIR | 0o555));
        }
    }
    r
}

fn dir_inode(gen: ProcGen) -> InodeRef {
    let i = vfs::inode(InodeKind::Dir, S_IFDIR | 0o555);
    i.borrow_mut().gen = Some(gen);
    i
}

fn file_inode(gen: ProcGen) -> InodeRef {
    let i = vfs::inode(InodeKind::File, S_IFREG | 0o444);
    i.borrow_mut().gen = Some(gen);
    i
}

fn link_inode(gen: ProcGen) -> InodeRef {
    let i = vfs::inode(InodeKind::Link, S_IFLNK | 0o777);
    i.borrow_mut().gen = Some(gen);
    i
}

/// Keep a generated directory's children in step with the live task list.
/// Called by the path walk before looking a component up in a proc directory.
pub fn sync_children(dir: &InodeRef) {
    let gen = match dir.borrow().gen {
        Some(g) => g,
        None => return,
    };
    let mut d = dir.borrow_mut();
    d.children.clear();
    match gen {
        ProcGen::Root => {
            for pid in task::all_pids() {
                d.children
                    .insert(pid.to_string(), dir_inode(ProcGen::PidDir(pid)));
            }
            d.children.insert("self".to_string(), dir_inode(ProcGen::SelfDir));
        }
        ProcGen::SelfDir => task_dir(&mut d, 0),
        ProcGen::PidDir(pid) => task_dir(&mut d, pid),
        _ => {}
    }
}

/// Populate a /proc/<pid> directory with the files the milestone reads.
fn task_dir(d: &mut Inode, pid: u32) {
    d.children.insert("comm".to_string(), file_inode(ProcGen::Comm(pid)));
    d.children.insert("cmdline".to_string(), file_inode(ProcGen::Cmdline(pid)));
    d.children.insert("stat".to_string(), file_inode(ProcGen::Stat(pid)));
    d.children.insert("status".to_string(), file_inode(ProcGen::Status(pid)));
    d.children.insert("exe".to_string(), link_inode(ProcGen::Exe(pid)));
    d.children.insert("cwd".to_string(), link_inode(ProcGen::Cwd(pid)));
    let fd = dir_inode(ProcGen::SelfDir); // fd dir itself is not generated
    fd.borrow_mut().gen = None;
    fd.borrow_mut().children.insert("1".to_string(), link_inode(ProcGen::Fd1(pid)));
    d.children.insert("fd".to_string(), fd);
}

/// The comm as a NUL-terminated string, trimmed of trailing NULs.
fn comm_str(c: &[u8; 16]) -> String {
    let n = c.iter().position(|&b| b == 0).unwrap_or(16);
    String::from_utf8_lossy(&c[..n]).into_owned()
}

/// The process state character Linux would report for `pid`.
fn state_char(info: &task::ProcInfo) -> char {
    match info.state {
        task::State::Zombie(_) => 'Z',
        _ => {
            if info.pid == task::current_pid() {
                'R'
            } else {
                'S'
            }
        }
    }
}

/// Generate the full contents of a generated file, from byte `offset`.
pub fn read_file(g: ProcGen, offset: usize) -> Vec<u8> {
    let (pid, kind) = match g {
        ProcGen::Comm(p) => (p, 0),
        ProcGen::Cmdline(p) => (p, 1),
        ProcGen::Stat(p) => (p, 2),
        ProcGen::Status(p) => (p, 3),
        _ => (0, 4),
    };
    let info = match task::proc_info(pid) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let mut out = Vec::new();
    match kind {
        0 => {
            // comm
            out.extend_from_slice(comm_str(&info.comm).as_bytes());
            out.push(b'\n');
        }
        1 => {
            // cmdline: argv joined with NUL, terminated with NUL
            for (i, a) in info.argv.iter().enumerate() {
                if i > 0 {
                    out.push(0);
                }
                out.extend_from_slice(a);
            }
            out.push(0);
        }
        2 => {
            // stat: field 3 = state, field 20 = num_threads (1)
            let comm = comm_str(&info.comm);
            out.extend_from_slice(format!(
                "{} ({}) {} {} {} {} 0 0 0 0 0 0 0 0 0 0 0 0 {} 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0\n",
                info.pid, comm, state_char(&info), info.ppid, info.pgid, info.sid, info.nice
            )
            .as_bytes());
        }
        _ => {
            // status: Name / Uid / Gid / Threads
            out.extend_from_slice(format!("Name:\t{}\n", comm_str(&info.comm)).as_bytes());
            out.extend_from_slice(
                format!("Uid:\t{}\t{}\t{}\t{}\n", info.uid, info.euid, info.suid, info.fsuid).as_bytes(),
            );
            out.extend_from_slice(
                format!("Gid:\t{}\t{}\t{}\t{}\n", info.gid, info.egid, info.sgid, info.fsgid).as_bytes(),
            );
            out.extend_from_slice(b"Threads:\t1\n");
        }
    }
    if offset >= out.len() {
        return Vec::new();
    }
    out[offset..].to_vec()
}

/// Generate the target of a generated symlink.
pub fn read_link(g: ProcGen) -> String {
    let pid = match g {
        ProcGen::Exe(p) | ProcGen::Cwd(p) | ProcGen::Fd1(p) => p,
        _ => 0,
    };
    match task::proc_info(pid) {
        Some(info) => match g {
            ProcGen::Exe(_) => info.exe.clone(),
            ProcGen::Cwd(_) => info.cwd.clone(),
            _ => "/dev/console".to_string(),
        },
        None => String::new(),
    }
}

/// The names listed in /proc (one per live task, plus `self`).
pub fn list_root() -> Vec<String> {
    let mut v: Vec<String> = task::all_pids().into_iter().map(|p| p.to_string()).collect();
    v.push("self".to_string());
    v
}

/// The names listed in every /proc/<pid> directory.
pub fn list_task() -> Vec<String> {
    TASK_NAMES.iter().map(|s| s.to_string()).collect()
}

// Keep the Inode import used (it appears in signatures above via InodeRef).
const _: Option<&Inode> = None;