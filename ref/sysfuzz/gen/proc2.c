/* Processes and threads, the part proc.c and ftx.c leave out: exit, exit_group,
 * clone, clone3, execve, arch_prctl, prctl (60, 231, 56, 435, 59, 158, 157).
 * Ported from contributor PR #15 (kolt-mcb), with fixes for determinism.
 *
 * Anything that creates a process does it in a child that only ever exits (or
 * execs a tiny embedded ELF that exits), so no child prints and the console
 * cannot interleave; the parent always reaps with wait4(__WALL), which also
 * reaps children created without an exit signal.  Pids differ between kernels,
 * so they are never printed: a successful fork/clone/wait prints as 1, and the
 * exit status the parent observes is printed.  execve's files under /scratch
 * are removed by every case.  Nothing printed depends on addresses, times or
 * pids. */
#define PX_AT_FDCWD -100
#define PX_O_RDWR 2
#define PX_O_CREAT 0100
#define PX_O_TRUNC 01000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define PX_NR_clone 56
#define PX_NR_fork 57
#define PX_NR_execve 59
#define PX_NR_exit 60
#define PX_NR_wait4 61
#define PX_NR_prctl 157
#define PX_NR_arch_prctl 158
#define PX_NR_exit_group 231
#define PX_NR_unlinkat 263
#define PX_NR_clone3 435

#define PX_CLONE_FS 0x200
#define PX_CLONE_FILES 0x400
#define PX_CLONE_VFORK 0x4000
#define PX_CLONE_IO 0x80000000ull
#define PX_SIGCHLD 17
#define PX_WALL 0x40000000

/* A 132-byte static ELF whose code is "mov eax, 231; mov edi, CODE; syscall":
 * it exits with CODE.  The four CODE bytes at offset 0x7e are patched. */
static const u8 px_tiny_elf[] = {
0x7f,0x45,0x4c,0x46,0x02,0x01,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x02,0x00,0x3e,0x00,0x01,0x00,0x00,0x00,0x78,0x00,0x40,0x00,0x00,0x00,0x00,0x00,
0x40,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x00,0x00,0x00,0x00,0x40,0x00,0x38,0x00,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x01,0x00,0x00,0x00,0x07,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x00,0x00,0x40,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x40,0x00,0x00,0x00,0x00,0x00,
0x84,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x84,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x00,0x10,0x00,0x00,0x00,0x00,0x00,0x00,0xb8,0xe7,0x00,0x00,0x00,0xbf,0x4d,0x00,
0x00,0x00,0x0f,0x05};

/* The child side of every spawn: never prints, never returns. */
static void px_child_exit(u64 code) {
    sc1(PX_NR_exit_group, (i64)code);
    for (;;) {}
}

/* Wait for pid, print the normalised result and the status observed. */
static void px_reap(i64 pid) {
    i32 st = 0;
    i64 w = sc4(PX_NR_wait4, pid, (i64)&st, PX_WALL, 0);
    puts_("  wait4 = ");
    if (w < 0 && w > -4096) putret(w); else putu(w > 0);
    puts_("  exit = "); putd((st >> 8) & 0xff);
    puts_("  sig = "); putd(st & 0x7f);
    putc_('\n');
}

/* Print a spawn result (1 for any pid, else the errno) and reap the child. */
static void px_spawned(i64 c) {
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    if (c > 0) px_reap(c);
}

/* A seeded exit code in 1..250, so a status is never ambiguous. */
static u64 px_code(rng_t *r) { return 1 + below(r, 250); }

GEN(exit) {
    u64 code = px_code(r);
    i64 c = sc0(PX_NR_fork);
    if (c == 0) { sc1(PX_NR_exit, (i64)code); for (;;) {} }
    puts_("fork+exit("); putu(code); puts_(") = ");
    px_spawned(c);
}

GEN(exit_group) {
    u64 code = px_code(r);
    i64 c = sc0(PX_NR_fork);
    if (c == 0) px_child_exit(code);
    puts_("fork+exit_group("); putu(code); puts_(") = ");
    px_spawned(c);
}

GEN(clone) {
    /* The exit signal lives in the low flag bits; 0 means none (the child is
     * still reaped, by __WALL).  CLONE_VM is never used: a child sharing this
     * runner's stack would race the parent. */
    u64 code = px_code(r);
    u64 fl = PICK(r, PX_SIGCHLD, PX_SIGCHLD | PX_CLONE_VFORK, PX_SIGCHLD | PX_CLONE_FS,
                  PX_SIGCHLD | PX_CLONE_FILES, 0, PX_SIGCHLD | PX_CLONE_IO);
    i64 c = sc5(PX_NR_clone, (i64)fl, 0, 0, 0, 0);
    if (c == 0) px_child_exit(code);
    puts_("clone("); putx(fl); puts_(") = ");
    px_spawned(c);
    show("clone(bad signal 65)", sc5(PX_NR_clone, 65, 0, 0, 0, 0));
}

GEN(clone3) {
    /* struct clone_args: flags, pidfd, child_tid, parent_tid, exit_signal, stack,
     * stack_size, tls, set_tid, set_tid_size, cgroup (88 bytes, VER2).  The
     * buffer is longer and zeroed, so a size past the kernel's struct reads
     * zeros (accepted) and the "nonzero tail" case is deterministic. */
    u64 code = px_code(r);
    u64 ca[16];
    for (unsigned i = 0; i < 16; i++) ca[i] = 0;
    u64 which = below(r, 4);
    ca[4] = which == 1 ? 0 : PX_SIGCHLD;
    if (which == 2) ca[0] = PX_CLONE_IO;
    if (which == 3) ca[0] = PX_CLONE_FS;
    i64 size = (i64)PICK(r, 64, 80, 88, 104);
    i64 c = sc2(PX_NR_clone3, (i64)ca, size);
    if (c == 0) px_child_exit(code);
    puts_("clone3(signal="); putu(ca[4]); puts_(" flags="); putx(ca[0]);
    puts_(" size="); putu((u64)size); puts_(") = ");
    px_spawned(c);
    /* Error shapes that never spawn. */
    show("clone3(NULL)", sc2(PX_NR_clone3, 0, 88));
    show("clone3(BAD)", sc2(PX_NR_clone3, BADPTR, 88));
    show("clone3(size=0)", sc2(PX_NR_clone3, (i64)ca, 0));
    show("clone3(size=63)", sc2(PX_NR_clone3, (i64)ca, 63));
    ca[13] = 1;
    show("clone3(nonzero tail)", sc2(PX_NR_clone3, (i64)ca, 112));
    ca[13] = 0;
    ca[4] = 65;
    show("clone3(signal=65)", sc2(PX_NR_clone3, (i64)ca, 88));
    ca[4] = PX_SIGCHLD;
    ca[0] = PX_CLONE_VFORK << 32;
    show("clone3(flags high bits)", sc2(PX_NR_clone3, (i64)ca, 88));
}

/* Write a file, closing it; returns 1 on success. */
static int px_write_file(const char *path, const u8 *data, u64 len, u64 mode) {
    i64 fd = sc4(NR_openat, PX_AT_FDCWD, path, PX_O_CREAT | PX_O_RDWR | PX_O_TRUNC, mode);
    if (fd < 0) return 0;
    sc3(NR_write, fd, data, len);
    sc1(NR_close, fd);
    return 1;
}

GEN(execve) {
    u64 code = px_code(r);
    char *ev[1]; ev[0] = 0;
    char *av[2];
    /* EACCES (no execute bit), ENOEXEC (executable text), and the error
     * shapes that fail before anything is loaded. */
    av[0] = (char *)"/scratch/px_noexec"; av[1] = 0;
    puts_("write(noexec) = "); putu(px_write_file(av[0], (const u8 *)"not an elf\n", 11, 0600)); putc_('\n');
    show("execve(noexec file)", sc3(PX_NR_execve, av[0], av, ev));
    av[0] = (char *)"/scratch/px_txt";
    puts_("write(txt) = "); putu(px_write_file(av[0], (const u8 *)"hello\n", 6, 0700)); putc_('\n');
    show("execve(text file)", sc3(PX_NR_execve, av[0], av, ev));
    show("execve(nonexistent)", sc3(PX_NR_execve, "/nonexistent-zz", av, ev));
    show("execve(dir)", sc3(PX_NR_execve, "/scratch", av, ev));
    show("execve(empty path)", sc3(PX_NR_execve, "", av, ev));
    show("execve(BAD path)", sc3(PX_NR_execve, BADPTR, av, ev));
    show("execve(BAD argv)", sc3(PX_NR_execve, "/scratch/px_txt", BADPTR, ev));
    show("execve(BAD envp)", sc3(PX_NR_execve, "/scratch/px_txt", av, BADPTR));
    /* The valid exec runs in a child: write the tiny ELF with this case's exit
     * code and exec it; the parent reaps and removes the file. */
    u8 elf[sizeof px_tiny_elf];
    for (unsigned i = 0; i < sizeof elf; i++) elf[i] = px_tiny_elf[i];
    elf[0x7e] = (u8)code;
    puts_("write(elf) = "); putu(px_write_file("/scratch/px_run", elf, sizeof elf, 0700)); putc_('\n');
    i64 c = sc0(PX_NR_fork);
    if (c == 0) {
        char *a2[3]; a2[0] = (char *)"px_run"; a2[1] = (char *)"arg"; a2[2] = 0;
        char *e2[2]; e2[0] = (char *)"K=V"; e2[1] = 0;
        sc3(PX_NR_execve, "/scratch/px_run", a2, e2);
        px_child_exit(251);                   /* only if the exec failed */
    }
    puts_("fork+execve(code="); putu(code); puts_(") = ");
    px_spawned(c);
    show("unlink(px_run)", sc3(PX_NR_unlinkat, PX_AT_FDCWD, "/scratch/px_run", 0));
    show("unlink(px_noexec)", sc3(PX_NR_unlinkat, PX_AT_FDCWD, "/scratch/px_noexec", 0));
    show("unlink(px_txt)", sc3(PX_NR_unlinkat, PX_AT_FDCWD, "/scratch/px_txt", 0));
}

GEN(arch_prctl) {
    /* Only reads: SET_FS/SET_GS would move this runner's own registers. */
    u64 v = 0;
    i64 a = sc2(PX_NR_arch_prctl, 0x1003, &v);   /* ARCH_GET_FS */
    puts_("arch_prctl(GET_FS) = "); putret(a); puts_("  nonzero = "); putu(v != 0); putc_('\n');
    v = 0;
    a = sc2(PX_NR_arch_prctl, 0x1004, &v);       /* ARCH_GET_GS */
    puts_("arch_prctl(GET_GS) = "); putret(a); puts_("  nonzero = "); putu(v != 0); putc_('\n');
    u64 code = PICK(r, 0, 1, 99, 0x1000, 0x1005, 0x1011, 0x1012, 0x2001);
    puts_("arch_prctl("); putx(code); show(", 0)", sc2(PX_NR_arch_prctl, code, 0));
    show("arch_prctl(GET_FS, BAD)", sc2(PX_NR_arch_prctl, 0x1003, BADPTR));
    show("arch_prctl(GET_GS, BAD)", sc2(PX_NR_arch_prctl, 0x1004, BADPTR));
}

GEN(prctl) {
    i32 sig = -1;
    show("prctl(SET_PDEATHSIG, 99)", sc2(PX_NR_prctl, 1, 99));
    u64 s = PICK(r, 0, 9, 15, 17, 64);
    puts_("prctl(SET_PDEATHSIG, "); putu(s); show(")", sc2(PX_NR_prctl, 1, s));
    i64 p = sc2(PX_NR_prctl, 2, &sig);           /* PR_GET_PDEATHSIG */
    puts_("prctl(GET_PDEATHSIG) = "); putret(p); puts_("  sig = "); putd(sig); putc_('\n');
    show("prctl(SET_PDEATHSIG, 0)", sc2(PX_NR_prctl, 1, 0));
    show("prctl(GET_PDEATHSIG, BAD)", sc2(PX_NR_prctl, 2, BADPTR));
    show("prctl(GET_SECCOMP)", sc1(PX_NR_prctl, 21));
    show("prctl(GET_DUMPABLE)", sc1(PX_NR_prctl, 3));
    show("prctl(GET_KEEPCAPS)", sc1(PX_NR_prctl, 7));
    show("prctl(GET_CHILD_SUBREAPER, BAD)", sc2(PX_NR_prctl, 37, BADPTR));
    show("prctl(GET_NO_NEW_PRIVS)", sc5(PX_NR_prctl, 39, 0, 0, 0, 0));
    show("prctl(GET_NO_NEW_PRIVS, junk)", sc2(PX_NR_prctl, 39, 1));
    show("prctl(99)", sc1(PX_NR_prctl, 99));
    show("prctl(-1)", sc1(PX_NR_prctl, -1));
}
