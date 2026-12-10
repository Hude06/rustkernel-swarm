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

## Planned

- **ms-python, ms-gcc:** a static Python running a generated script, gcc compiling and running a generated C file,
  both compared with Linux. Needs a pinned userland fetched by verifiers.
- **ms-desktop:** Weston (Wayland, pixman software renderer) on virtio-gpu and virtio-input; scripted input through
  QEMU; screenshots compared with Linux's.
