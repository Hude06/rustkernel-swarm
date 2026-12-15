# Milestones

Each milestone is a parity item `ms-<name>` with a check that boots a real program. Run one with
`python3 scripts/checks/rk.py milestone <name>` in the check image (README.md, "Run the checks").

## ms-run-init

The first program. `ref/programs/hello.c` is built with a token the harness picks per run, packed as `/init` in a
newc cpio initramfs, and booted with `-initrd`. It must print `hello from userspace <token>` and then `@@done`.

What the kernel needs (split the task if it's too big for one lease):
- interrupts and exceptions (IDT), a TSS with a kernel stack for ring 3 → ring 0;
- a physical frame allocator from the PVH memory map, and page tables for a user address space;
- unpacking the initramfs (`BootInfo::initrd`, newc cpio) into an in-memory root file system;
- an ELF64 loader for static, non-PIE executables, and the initial user stack (argc, argv, envp, auxv);
- the `syscall` instruction entry (`IA32_LSTAR`, `STAR`, `FMASK`), calling `syscall::table::dispatch`;
- `write` to fds 1 and 2 going to the serial console, and `exit_group`.

## ms-busybox-sh

`ref/programs/exec_sh.c` runs as `/init`: it forks, the child execs `/bin/sh /test.sh` (busybox-static from Debian,
`/opt/ref/busybox` in the image), the parent waits and prints `@@done`. `/test.sh` is generated from the seed:
pipes, loops, subshells and exit codes, files in `/scratch`, arithmetic, and the `cat echo grep head ls mkdir printf
sed seq sort touch tr wc` applets. The script's output must equal Linux's byte for byte.

It opens once `ms-run-init` and the basic syscalls (write, read, openat, close, mmap, brk, getdents64, pipe2, dup2,
newfstatat) match Linux. On top of those it needs fork (or clone), execve, wait4, the signal syscalls busybox uses
(`rt_sigaction`, `rt_sigprocmask`), `ioctl` on the console (`TCGETS` and friends), `arch_prctl`, `set_tid_address`
and whatever else Linux shows busybox calling.

## Phase 2: the ladder to a full kernel

Each rung is two tasks in swarm.yaml: `check-<name>` writes the milestone check (a seeded program, Linux vs
rustkernel byte for byte, proven deterministic on Linux and failing on current main), then `<name>` makes rustkernel
pass it. Rungs, in order (later rungs build on earlier ones):

| # | milestone | what runs | the kernel needs |
|---|-----------|-----------|------------------|
| 1 | ms-libc-static | glibc static C programs: stdio, malloc, strings, files, dirs | TLS, ifunc relocs, malloc growth, stdio on files |
| 2 | ms-busybox-applets | busybox scripts with 40+ applets (awk, find, xargs, tar, gzip, sha256sum...) | whatever those applets call |
| 3 | ms-signals | handlers, masks, kill, SIGCHLD, SIGPIPE, alarm, sigaltstack, siglongjmp | signal frames, default actions, EINTR/SA_RESTART |
| 4 | ms-preempt-timer | CPU-bound children and sleep ordering | timer interrupts, preemptive scheduler, blocking waits |
| 5 | ms-pthreads | threads, mutex/cond/barrier/rwlock, TLS, TSD | CLONE_THREAD groups, real futex blocking, robust lists |
| 6 | ms-libc-dynamic | dynamically linked and PIE programs, dlopen | PT_INTERP, file-backed private mappings, COW |
| 7 | ms-inet-loopback | TCP and UDP over 127.0.0.1 between processes | AF_INET sockets, loopback device, TCP state machine |
| 8 | ms-procfs | /proc/self/*, /proc/<pid>/*, ps, /sys basics | procfs and minimal sysfs |
| 9 | ms-smp | pthreads workload on -smp 4 | AP bring-up, per-CPU state, IPIs, SMP-safe locking |
| 10 | ms-virtio-blk-ext2 | mount an ext2 disk, read/write/sync files | PCI, virtio, virtio-blk, block cache, ext2 |
| 11 | ms-python | a seeded Python script | everything above (needs a pinned Python userland in the image) |
| 12 | ms-gcc | gcc compiles and runs a seeded C file in the guest | vfork/posix_spawn, pipes, big mmaps, many files |
| 13 | ms-desktop | Weston on virtio-gpu with scripted input, screenshots equal Linux's | DRM/KMS, evdev, SCM_RIGHTS, memfd |

Rungs 10-13 need image changes (kernel modules or a pinned userland for the Linux side). The check task builds the
new image locally and documents it; the owner republishes the image digest in swarm.yaml.

## Planned

- **ms-python, ms-gcc:** a static Python running a generated script, gcc compiling and running a generated C file,
  both compared with Linux. Needs a pinned userland fetched by verifiers.
- **ms-desktop:** Weston (Wayland, pixman software renderer) on virtio-gpu and virtio-input; scripted input through
  QEMU; screenshots compared with Linux's.
