# rustkernel design

rustkernel is a new kernel, written in Rust, that runs unmodified x86-64 Linux programs inside a QEMU virtual
machine. It is **not** a copy of Linux: it reimplements Linux's *interface to programs* (syscalls, `/proc`, `/dev`,
ELF loading, signals) so that a program can't tell the difference. Linux 6.12 is the specification: wherever this
document and Linux disagree, Linux wins.

## Ground rules

1. **Linux is the spec.** Every syscall must return what Linux 6.12 returns for the same arguments and state,
   including error codes and their order of precedence. The checks compare against a real Linux kernel, so reading
   Linux's source is encouraged. The project is GPL-2.0, so adapting Linux code is allowed (keep the copyright
   notice of anything you copy).
2. **QEMU only.** The target machine is `qemu-system-x86_64 -machine q35 -cpu max`, booted with `-kernel` (PVH entry)
   and `-initrd`. Devices: COM1 serial (the console), local APIC timer, `isa-debug-exit` at port 0xf4; virtio devices
   later. No real hardware, no Linux kernel modules, no GPU acceleration, no sound, no 32-bit programs (for now).
3. **No dependencies.** The kernel builds with `cargo build --release --offline` and no crates, so checks build it
   with no network. Write what you need.
4. **One syscall, one file.** `kernel/src/syscall/sys/<name>.rs` holds syscall `<name>`. All 375 x86-64 syscalls
   exist as stubs returning `-ENOSYS`; implementing one means replacing its stub. Shared machinery goes in the
   subsystem modules below, not in syscall files.
5. **Unsafe code stays small.** Put `unsafe` in the low-level modules (`arch`, `mm`) behind safe APIs. Syscall files
   should need none beyond copying from and to user memory through `uaccess`.

## Layout (planned; create modules as the ladder needs them)

| Module | Holds |
|---|---|
| `boot` | PVH entry, early page tables, `BootInfo` (cmdline, memory map, initrd) — **exists** |
| `serial` | COM1 console, `print!`/`println!` — **exists** |
| `syscall` | `Args`, errno, the generated table and `sys/<name>.rs` stubs — **exists** |
| `arch` | GDT/TSS, IDT and exceptions, `syscall`/`sysret` entry, context switch, APIC timer |
| `mm` | physical frame allocator, page tables, kernel heap, address spaces (VMAs), page faults |
| `uaccess` | `copy_from_user`/`copy_to_user`/`strncpy_from_user`, returning `-EFAULT` on bad pointers |
| `task` | tasks (threads) and processes, pid allocation, scheduler, `fork`/`clone`, `exit`, `wait` |
| `exec` | ELF loader, initial stack (argv, envp, auxv), `execve` |
| `fs` | VFS (inodes, dentries, open files, fd tables), path walk, initramfs unpacking, tmpfs, devices |
| `signal` | signal delivery, `sigaction`, `sigreturn`, masks |
| `time` | clocks, timers, sleeping |

Shared interfaces (the `File` trait, `Task`, address-space API) are decided in the ladder tasks that introduce them.
Changing one later is a normal PR, but say so in the PR description so reviewers look at every user.

## How work is checked

See README.md. In short: `scripts/checks/rk.py` builds the kernel, packs an initramfs and boots it under QEMU next to
Linux 6.12 with the same initramfs. `ref/sysfuzz` is a test program (no libc) that runs as `/init`, calls one syscall
many times with arguments derived from a seed the board picks, and prints the results. The output on rustkernel
must equal the output on Linux, byte for byte. It needs only `write` and `exit_group` itself, so each syscall can be
checked on its own as soon as `/init` runs.

## Behaviour that must match Linux exactly

- `/init` is pid 1, tid 1, ppid 0, uid/gid 0, umask 022, cwd `/`, fds 0-2 open on `/dev/console`.
- The initramfs is unpacked into the root file system before `/init` runs, with the modes, owners, symlinks and
  device nodes in the archive.
- `uname` reports sysname `Linux`, nodename `(none)`, machine `x86_64`, domainname `(none)` and Linux's release
  string (the reference's; `sysfuzz uname` prints it).
- Address-space layout does **not** need to match: checks never print addresses.
