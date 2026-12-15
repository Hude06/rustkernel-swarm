/* The process and thread syscalls: clone, clone3, fork, vfork, execve,
 * execveat, exit, exit_group, wait4, waitid, set_tid_address,
 * set_robust_list, get_robust_list, arch_prctl, prctl.
 *
 * Anything that creates a process does it in a child that only ever exits
 * (or execs a tiny embedded ELF that exits), so no child prints and the
 * serial output cannot interleave; the parent always reaps with wait4.
 * Process ids differ between kernels and runs, so they are never printed:
 * a successful fork/clone/wait shows up as a normalised 1, and what is
 * printed is the exit status the parent observes. Filesystem state is
 * cleaned up by every case. Nothing printed depends on addresses, times or
 * pids, so the same seed gives the same lines on any kernel. */
#ifndef AT_FDCWD
#define AT_FDCWD -100
#endif
#ifndef AT_EMPTY_PATH
#define AT_EMPTY_PATH 0x1000
#endif
#ifndef O_CREAT
#define O_CREAT 0100
#define O_RDWR 2
#define O_TRUNC 01000
#define O_DIRECTORY 0200000
#endif
#define O_RDONLY 0

#define PR_NR_clone 56
#define PR_NR_fork 57
#define PR_NR_vfork 58
#define PR_NR_execve 59
#define PR_NR_exit 60
#define PR_NR_wait4 61
#define PR_NR_arch_prctl 158
#define PR_NR_prctl 157
#define PR_NR_set_tid_address 218
#define PR_NR_waitid 247
#define PR_NR_set_robust_list 273
#define PR_NR_get_robust_list 274
#define PR_NR_execveat 322
#define PR_NR_memfd_create 319
#define PR_NR_clone3 435
#define PR_NR_exit_group 231
#define PR_NR_getpid 39
#define PR_NR_unlink 263

/* clone flags (x86-64) */
#define PR_CLONE_VM 0x100
#define PR_CLONE_FS 0x200
#define PR_CLONE_FILES 0x400
#define PR_CLONE_VFORK 0x4000
#define PR_CLONE_CHILD_SETTID 0x01000000
#define PR_CLONE_NEWPID 0x20000000
#define PR_CLONE_IO 0x80000000

#define PR_SIGCHLD 17

/* waitid options and idtypes */
#define PR_P_PID 1
#define PR_WEXITED 4

/* A tiny static ELF (132 bytes) whose only instruction sequence is
   "mov eax, 231; mov edi, CODE; syscall": it exits the process with CODE.
   The four CODE bytes at offset 0x7e are patched before each exec. */
static const u8 pr_tiny_elf[] = {
0x7f,0x45,0x4c,0x46,0x02,0x01,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x02,0x00,0x3e,0x00,0x01,0x00,0x00,0x00,0x78,0x00,0x40,0x00,0x00,0x00,0x00,0x00,
0x40,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x00,0x00,0x00,0x00,0x40,0x00,0x38,0x00,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x01,0x00,0x00,0x00,0x07,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x00,0x00,0x40,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x40,0x00,0x00,0x00,0x00,0x00,
0x84,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x84,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
0x00,0x10,0x00,0x00,0x00,0x00,0x00,0x00,0xb8,0xe7,0x00,0x00,0x00,0xbf,0x4d,0x00,
0x00,0x00,0x0f,0x05};

/* The child side of every "spawn something that exits" case: never prints,
   never returns. */
static void pr_child_exit(u64 code) {
    sc1(PR_NR_exit_group, (i64)code);
    for (;;) {}
}

/* Patch the tiny ELF's exit code and write it to fd. */
static void pr_tiny_write(i64 fd, u64 code) {
    u8 elf[sizeof pr_tiny_elf];
    for (unsigned i = 0; i < sizeof elf; i++) elf[i] = pr_tiny_elf[i];
    elf[0x7e] = (u8)(code & 0xff);
    elf[0x7f] = (u8)((code >> 8) & 0xff);
    elf[0x80] = (u8)((code >> 16) & 0xff);
    elf[0x81] = (u8)((code >> 24) & 0xff);
    sc3(NR_write, fd, (i64)elf, (i64)sizeof elf);
}

/* The parent side: wait for `pid`, print the normalised result and the
   exit status it observed. */
static void pr_reap(i64 pid, const char *what) {
    i64 st = 0;
    i64 w = sc4(PR_NR_wait4, pid, (i64)&st, 0, 0);
    puts_("  "); puts_(what); puts_(" = ");
    if (w < 0 && w > -4096) putret(w); else putu(w > 0);
    puts_("  exit = "); putd((st >> 8) & 0xff);
    puts_("  sig = "); putd(st & 0x7f);
    putc_('\n');
}

/* A seeded exit code in 1..250 (never 0, so a status is never ambiguous). */
static u64 pr_code(rng_t *r) { return 1 + below(r, 250); }

GEN(fork) {
    u64 code = pr_code(r);
    i64 c = sc0(PR_NR_fork);
    if (c == 0) pr_child_exit(code);          /* child: exit, never prints */
    puts_("fork = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    pr_reap(c, "wait4");
}

GEN(vfork) {
    u64 code = pr_code(r);
    i64 c = sc0(PR_NR_vfork);
    if (c == 0) pr_child_exit(code);          /* child: exit, never prints */
    puts_("vfork = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    pr_reap(c, "wait4");
}

GEN(exit) {
    u64 code = pr_code(r);
    i64 c = sc0(PR_NR_fork);
    if (c == 0) { sc1(PR_NR_exit, (i64)code); for (;;) {} }
    puts_("exit(child) = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    pr_reap(c, "wait4");
}

GEN(exit_group) {
    u64 code = pr_code(r);
    i64 c = sc0(PR_NR_fork);
    if (c == 0) pr_child_exit(code);
    puts_("exit_group(child) = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    pr_reap(c, "wait4");
}

GEN(clone) {
    u64 code = pr_code(r);
    /* The signal lives in the low bits of the flags; 0 means "no signal on
       exit" (the child is still waitable). CLONE_NEWPID needs privileges.
       CLONE_VM is deliberately not varied: a child sharing this runner's
       stack and address space races with the parent's own output state.
       Every spawned child is reaped. */
    u64 which = below(r, 7);
    u64 fl = which == 0 ? PR_SIGCHLD
           : which == 1 ? PR_SIGCHLD | PR_CLONE_VFORK
           : which == 2 ? PR_SIGCHLD | PR_CLONE_FS
           : which == 3 ? PR_SIGCHLD | PR_CLONE_FILES
           : which == 4 ? 0
           : which == 5 ? PR_SIGCHLD | PR_CLONE_NEWPID
           : PR_SIGCHLD | PR_CLONE_IO;
    i64 c = sc5(PR_NR_clone, (i64)fl, 0, 0, 0, 0);
    if (c == 0) pr_child_exit(code);          /* child: exit, never prints */
    puts_("clone("); putx(fl); puts_(") = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    if (c > 0) pr_reap(c, "wait4");
}

typedef struct {
    u64 flags, pidfd, child_tid, parent_tid, exit_signal;
    u64 stack, stack_size, tls, tls_size, tls_type;
} pr_clone_args_t;

GEN(clone3) {
    u64 code = pr_code(r);
    pr_clone_args_t ca;
    u64 *caw = (u64 *)&ca;
    for (unsigned i = 0; i < sizeof ca / sizeof(u64); i++) caw[i] = 0;
    /* exit_signal carries the signal for clone3; flags stay clean. A size
       larger than the kernel's struct is tolerated; size 0 and an invalid
       signal are EINVAL. */
    u64 which = below(r, 4);
    if (which == 0) { ca.exit_signal = PR_SIGCHLD; }
    else if (which == 1) { ca.exit_signal = 0; }                 /* no signal */
    else if (which == 2) { ca.exit_signal = PR_SIGCHLD; ca.flags = PR_CLONE_IO; }
    else { ca.exit_signal = PR_SIGCHLD; ca.flags = PR_CLONE_FS; }
    i64 size = (which == 2) ? (i64)(sizeof ca + 16) : (i64)sizeof ca;
    i64 c = sc2(PR_NR_clone3, (i64)&ca, size);
    if (c == 0) pr_child_exit(code);          /* child: exit, never prints */
    puts_("clone3(signal="); putu(ca.exit_signal); puts_(" flags="); putx(ca.flags); puts_(") = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    if (c > 0) pr_reap(c, "wait4");
    /* error shapes that never spawn */
    i64 e = sc2(PR_NR_clone3, 0, (i64)sizeof ca);
    puts_("clone3(NULL) = "); putret(e); putc_('\n');
    e = sc2(PR_NR_clone3, (i64)&ca, 0);
    puts_("clone3(size=0) = "); putret(e); putc_('\n');
}

GEN(wait4) {
    u64 code = pr_code(r);
    i64 c = sc0(PR_NR_fork);
    if (c == 0) pr_child_exit(code);
    puts_("fork = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    i64 st = 0;
    i64 w = sc4(PR_NR_wait4, c, (i64)&st, 0, 0);
    puts_("wait4 = ");
    if (w < 0 && w > -4096) putret(w); else putu(w > 0);
    puts_("  exit = "); putd((st >> 8) & 0xff);
    puts_("  sig = "); putd(st & 0x7f); putc_('\n');
    /* WNOHANG is deliberately not tested: whether the child has exited yet
       is a race, so its answer is not deterministic. A nonexistent child and
       an unknown option are stable. */
    st = 0;
    w = sc4(PR_NR_wait4, 4040, (i64)&st, 0, 0);
    puts_("wait4(4040) = "); putret(w); putc_('\n');
    w = sc4(PR_NR_wait4, c, (i64)&st, 0x40000000, 0);   /* invalid option bit */
    puts_("wait4(badoption) = "); putret(w); putc_('\n');
}

GEN(waitid) {
    u64 code = pr_code(r);
    i64 c = sc0(PR_NR_fork);
    if (c == 0) pr_child_exit(code);
    puts_("fork = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); return; }
    putu(c > 0); putc_('\n');
    u8 si[128];
    for (unsigned i = 0; i < sizeof si; i++) si[i] = 0xcc;
    i64 w = sc5(PR_NR_waitid, PR_P_PID, c, (i64)si, PR_WEXITED, 0);
    puts_("waitid = "); putret(w);
    if (w == 0) {
        /* siginfo on x86-64: si_pid at 16, si_uid at 20, si_status at 24.
           The pid is never printed; only normalised facts and the exit code. */
        i64 spid = *(i64 *)(si + 16); u32 suid = *(u32 *)(si + 20); i64 sst = *(i64 *)(si + 24);
        puts_("  pid>0 = "); putu(spid > 0);
        puts_("  uid = "); putd(suid);
        puts_("  exit = "); putd((u32)sst & 0xff);
    }
    putc_('\n');
    w = sc5(PR_NR_waitid, PR_P_PID, 4040, (i64)si, PR_WEXITED, 0);
    puts_("waitid(4040) = "); putret(w); putc_('\n');
    w = sc5(PR_NR_waitid, PR_P_PID, c, (i64)si, 0, 0);   /* no WEXITED/WSTOPPED/WCONTINUED */
    puts_("waitid(nooptions) = "); putret(w); putc_('\n');
}

GEN(set_tid_address) {
    u64 tidbuf = 0xdead;
    i64 r1 = sc1(PR_NR_set_tid_address, (i64)&tidbuf);
    puts_("set_tid_address(&buf) = "); putret(r1);
    puts_("  buf_untouched = "); putu(tidbuf == 0xdead); putc_('\n');
    /* Without CLONE_CHILD_CLEARTID the pointer is never dereferenced, so an
       invalid one still succeeds; NULL clears it again. */
    i64 r2 = sc1(PR_NR_set_tid_address, (i64)BADPTR);
    puts_("set_tid_address(BAD) = "); putret(r2); putc_('\n');
    i64 r3 = sc1(PR_NR_set_tid_address, 0);
    puts_("set_tid_address(NULL) = "); putret(r3); putc_('\n');
}

struct pr_robust_head { u64 next; i64 futex_offset; u64 pending; };

GEN(set_robust_list) {
    struct pr_robust_head h;
    h.next = (u64)&h; h.futex_offset = 0; h.pending = 0;   /* an empty list */
    show("set_robust_list(&h, 24)", sc3(PR_NR_set_robust_list, (i64)&h, 24, 0));
    show("set_robust_list(len=0)", sc3(PR_NR_set_robust_list, (i64)&h, 0, 0));
    show("set_robust_list(len=8)", sc3(PR_NR_set_robust_list, (i64)&h, 8, 0));
    show("set_robust_list(len=32)", sc3(PR_NR_set_robust_list, (i64)&h, 32, 0));
    show("set_robust_list(BAD, 24)", sc3(PR_NR_set_robust_list, (i64)BADPTR, 24, 0));
    show("set_robust_list(NULL, 24)", sc3(PR_NR_set_robust_list, 0, 24, 0));
    /* Leave no robust list behind: it would be walked at thread exit. */
    show("set_robust_list(NULL, 24) again", sc3(PR_NR_set_robust_list, 0, 24, 0));
}

GEN(get_robust_list) {
    struct pr_robust_head h;
    h.next = (u64)&h; h.futex_offset = 0; h.pending = 0;
    show("set_robust_list(&h, 24)", sc3(PR_NR_set_robust_list, (i64)&h, 24, 0));
    u64 ghead = 0xdead; i64 glen = 0;
    i64 pid = sc0(PR_NR_getpid);
    i64 g = sc4(PR_NR_get_robust_list, pid, (i64)&ghead, (i64)&glen, 0);
    puts_("get_robust_list(self) = "); putret(g);
    if (g == 0) {
        puts_("  head_is_h = "); putu(ghead == (u64)&h);
        puts_("  len = "); putd(glen);
    }
    putc_('\n');
    ghead = 0xdead; glen = 0;
    g = sc4(PR_NR_get_robust_list, 4040, (i64)&ghead, (i64)&glen, 0);
    puts_("get_robust_list(4040) = "); putret(g); putc_('\n');
    /* Leave no robust list behind: it would be walked at thread exit. */
    show("set_robust_list(NULL, 24)", sc3(PR_NR_set_robust_list, 0, 24, 0));
}

GEN(arch_prctl) {
    /* Only the read-only codes are exercised: SET_FS/SET_GS would move the
       thread's registers and change what every later case sees. */
    u64 v = 0;
    i64 a = sc3(PR_NR_arch_prctl, 0x1003, (i64)&v, 0);   /* ARCH_GET_FS */
    puts_("arch_prctl(GET_FS) = "); putret(a);
    puts_("  nonzero = "); putu(v != 0); putc_('\n');
    v = 0;
    a = sc3(PR_NR_arch_prctl, 0x1004, (i64)&v, 0);       /* ARCH_GET_GS */
    puts_("arch_prctl(GET_GS) = "); putret(a);
    puts_("  nonzero = "); putu(v != 0); putc_('\n');
    show("arch_prctl(0)", sc2(PR_NR_arch_prctl, 0, 0));
    show("arch_prctl(99)", sc2(PR_NR_arch_prctl, 99, 0));
    show("arch_prctl(GET_FS, BAD)", sc3(PR_NR_arch_prctl, 0x1003, (i64)BADPTR, 0));
}

GEN(prctl) {
    i64 isig = -1;
    i64 p = sc3(PR_NR_prctl, 2, (i64)&isig, 0);          /* PR_GET_PDEATHSIG */
    puts_("prctl(GET_PDEATHSIG) = "); putret(p);
    puts_("  sig = "); putd(isig); putc_('\n');
    show("prctl(SET_PDEATHSIG, 99)", sc3(PR_NR_prctl, 1, 99, 0));
    isig = -1;
    p = sc3(PR_NR_prctl, 2, (i64)&isig, 0);
    puts_("prctl(GET_PDEATHSIG) = "); putret(p);
    puts_("  sig = "); putd(isig); putc_('\n');
    show("prctl(SET_PDEATHSIG, 0)", sc3(PR_NR_prctl, 1, 0, 0));
    show("prctl(GET_SECCOMP)", sc2(PR_NR_prctl, 21, 0));
    show("prctl(SET_NO_NEW_PRIVS, 1)", sc3(PR_NR_prctl, 38, 1, 0));
    show("prctl(GET_NO_NEW_PRIVS)", sc2(PR_NR_prctl, 39, 0));
    show("prctl(GET_DUMPABLE)", sc2(PR_NR_prctl, 3, 0));
    u8 name[16];
    for (unsigned i = 0; i < sizeof name; i++) name[i] = 0;
    p = sc3(PR_NR_prctl, 16, (i64)name, 0);              /* PR_GET_NAME */
    puts_("prctl(GET_NAME) = "); putret(p);
    if (p == 0) {
        puts_("  name = '");
        for (unsigned i = 0; i < sizeof name && name[i]; i++) putc_((char)name[i]);
        puts_("'");
    }
    putc_('\n');
    show("prctl(99)", sc2(PR_NR_prctl, 99, 0));
}

/* The error shapes every exec case shares: none of them can replace this
   process, because the exec fails before anything is loaded. `file` is a
   path that exists but cannot be exec'd for the argv/env shapes. */
static void pr_exec_errors(const char *file) {
    static char big[1 << 24];                 /* 16 MiB: past any stack rlimit */
    static int filled = 0;
    if (!filled) {
        for (unsigned i = 0; i < sizeof big - 1; i++) big[i] = 'A';
        big[sizeof big - 1] = 0;
        filled = 1;
    }
    char *av[2]; av[0] = (char *)file; av[1] = 0;
    char *ev[1]; ev[0] = 0;
    char *bige[2]; bige[0] = big; bige[1] = 0;
    show("execve(nonexistent)", sc3(PR_NR_execve, (i64)"/nonexistent-zz", (i64)av, (i64)ev));
    show("execve(dir)", sc3(PR_NR_execve, (i64)"/scratch", (i64)av, (i64)ev));
    show("execve(BAD argv)", sc3(PR_NR_execve, (i64)file, (i64)BADPTR, (i64)ev));
    show("execve(16MiB env)", sc3(PR_NR_execve, (i64)file, (i64)av, (i64)bige));
}

GEN(execve) {
    u64 code = pr_code(r);
    /* A file without the execute bit, and one with it but no loadable
       format, for the EACCES and ENOEXEC shapes. */
    i64 f1 = sc4(NR_openat, AT_FDCWD, (i64)"/scratch/pex_noexec", O_CREAT | O_RDWR | O_TRUNC, 0600);
    puts_("openat(noexec) = "); putu(f1 >= 0); putc_('\n');
    if (f1 >= 0) {
        sc3(NR_write, f1, (i64)"not an elf\n", 10);
        sc1(NR_close, f1);
        char *av1[2]; av1[0] = (char *)"/scratch/pex_noexec"; av1[1] = 0;
        char *ev1[1]; ev1[0] = 0;
        show("execve(noexec file)", sc3(PR_NR_execve, (i64)"/scratch/pex_noexec", (i64)av1, (i64)ev1));
    }
    i64 f2 = sc4(NR_openat, AT_FDCWD, (i64)"/scratch/pex_txt", O_CREAT | O_RDWR | O_TRUNC, 0700);
    if (f2 >= 0) {
        sc3(NR_write, f2, (i64)"hello\n", 6);
        sc1(NR_close, f2);
        char *av2[2]; av2[0] = (char *)"/scratch/pex_txt"; av2[1] = 0;
        char *ev2[1]; ev2[0] = 0;
        show("execve(text file)", sc3(PR_NR_execve, (i64)"/scratch/pex_txt", (i64)av2, (i64)ev2));
    }
    pr_exec_errors("/scratch/pex_txt");
    /* The valid path runs in a child: it writes the tiny ELF to /scratch and
       execs it; the parent reaps and cleans the file up. */
    i64 c = sc0(PR_NR_fork);
    if (c == 0) {
        i64 fd = sc4(NR_openat, AT_FDCWD, (i64)"/scratch/pex_run", O_CREAT | O_RDWR | O_TRUNC, 0700);
        if (fd >= 0) {
            pr_tiny_write(fd, code);
            sc1(NR_close, fd);
            char *av[2]; av[0] = (char *)"/scratch/pex_run"; av[1] = 0;
            char *ev[1]; ev[0] = 0;
            sc3(PR_NR_execve, (i64)"/scratch/pex_run", (i64)av, (i64)ev);
        }
        pr_child_exit(250);                   /* only reached if the exec failed */
    }
    puts_("execve(child) = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); }
    else { putu(c > 0); putc_('\n'); pr_reap(c, "wait4"); }
    show("unlink(pex_run)", sc2(PR_NR_unlink, AT_FDCWD, (i64)"/scratch/pex_run"));
    show("unlink(pex_noexec)", sc2(PR_NR_unlink, AT_FDCWD, (i64)"/scratch/pex_noexec"));
    show("unlink(pex_txt)", sc2(PR_NR_unlink, AT_FDCWD, (i64)"/scratch/pex_txt"));
}

GEN(execveat) {
    u64 code = pr_code(r);
    static const char emptyname[1] = {0};
    char *av[2]; av[0] = (char *)"/tiny"; av[1] = 0;
    char *ev[1]; ev[0] = 0;
    /* Error shapes first: none of them can exec. */
    show("execveat(nonexistent)", sc5(PR_NR_execveat, AT_FDCWD, (i64)"/nonexistent-zz", (i64)av, (i64)ev, 0));
    show("execveat(dir)", sc5(PR_NR_execveat, AT_FDCWD, (i64)"/scratch", (i64)av, (i64)ev, 0));
    show("execveat(badflag)", sc5(PR_NR_execveat, AT_FDCWD, (i64)"/scratch", (i64)av, (i64)ev, 0x8000));
    i64 dfd = sc4(NR_openat, AT_FDCWD, (i64)"/scratch", O_RDONLY | O_DIRECTORY, 0);
    puts_("openat(dirfd) = "); putu(dfd >= 0); putc_('\n');
    if (dfd >= 0) {
        show("execveat(dirfd, empty)", sc5(PR_NR_execveat, dfd, (i64)"", (i64)av, (i64)ev, AT_EMPTY_PATH));
        show("execveat(dirfd, path+EMPTY)", sc5(PR_NR_execveat, dfd, (i64)"/scratch", (i64)av, (i64)ev, AT_EMPTY_PATH));
        sc1(NR_close, dfd);
    }
    /* The valid path: the child puts the tiny ELF in a memfd and execs it
       through the fd, so no filesystem file is involved. */
    i64 c = sc0(PR_NR_fork);
    if (c == 0) {
        i64 fd = sc2(PR_NR_memfd_create, (i64)emptyname, 0);
        if (fd >= 0) {
            pr_tiny_write(fd, code);
            sc5(PR_NR_execveat, fd, (i64)"", (i64)av, (i64)ev, AT_EMPTY_PATH);
            sc1(NR_close, fd);
        }
        pr_child_exit(250);                   /* only reached if the exec failed */
    }
    puts_("execveat(child) = ");
    if (c < 0 && c > -4096) { putret(c); putc_('\n'); }
    else { putu(c > 0); putc_('\n'); pr_reap(c, "wait4"); }
}

/* sched_* generators (from main, kept for the diff_sched_* checks) */
#define PR_SCHED_OTHER 0
#define PR_SCHED_FIFO 1
#define PR_SCHED_RR 2
#define WNOHANG 1
#define PR_NR_sched_getaffinity 204
#define PR_NR_sched_setaffinity 203
#define PR_NR_sched_get_priority_max 146
#define PR_NR_sched_get_priority_min 147
#define PR_NR_sched_getscheduler 145
#define PR_NR_sched_getparam 143
#define PR_NR_sched_setparam 142
#define PR_NR_sched_setscheduler 144
#define PR_NR_sched_rr_get_interval 148
GEN(sched_getaffinity) {
    static u8 mask[128];
    memset_(mask, 0, sizeof mask);
    show("getaffinity", sc3(PR_NR_sched_getaffinity, 0, 128, mask));
    puts_("  mask0="); putu(mask[0]); putc_('\n');
    show("getaffinity bad size", sc3(PR_NR_sched_getaffinity, 0, 4, mask));
}

GEN(sched_setaffinity) {
    static u8 mask[128];
    memset_(mask, 0, sizeof mask);
    mask[0] = 1;
    show("setaffinity cpu0", sc3(PR_NR_sched_setaffinity, 0, 128, mask));
    show("getaffinity", sc3(PR_NR_sched_getaffinity, 0, 128, mask));
    puts_("  mask0="); putu(mask[0]); putc_('\n');
    show("setaffinity bad", sc3(PR_NR_sched_setaffinity, 0, 128, mask));
}


GEN(sched_get_priority_max) {
    show("max OTHER", sc1(PR_NR_sched_get_priority_max, PR_SCHED_OTHER));
    show("max FIFO", sc1(PR_NR_sched_get_priority_max, PR_SCHED_FIFO));
    show("max RR", sc1(PR_NR_sched_get_priority_max, PR_SCHED_RR));
    show("max bad", sc1(PR_NR_sched_get_priority_max, 9));
}

GEN(sched_get_priority_min) {
    show("min OTHER", sc1(PR_NR_sched_get_priority_min, PR_SCHED_OTHER));
    show("min FIFO", sc1(PR_NR_sched_get_priority_min, PR_SCHED_FIFO));
    show("min RR", sc1(PR_NR_sched_get_priority_min, PR_SCHED_RR));
    show("min bad", sc1(PR_NR_sched_get_priority_min, 9));
}

GEN(sched_getscheduler) {
    show("getscheduler", sc1(PR_NR_sched_getscheduler, 0));
    show("getscheduler self", sc1(PR_NR_sched_getscheduler, sc0(NR_getpid)));
    show("getscheduler bad", sc1(PR_NR_sched_getscheduler, 999999));
}

GEN(sched_getparam) {
    static u8 sp[32]; /* sched_param: sched_priority @0 */
    memset_(sp, 0, sizeof sp);
    show("getparam", sc2(PR_NR_sched_getparam, 0, sp));
    puts_("  prio="); putu(*(u32 *)sp); putc_('\n');
    show("getparam bad", sc2(PR_NR_sched_getparam, 999999, sp));
}

GEN(sched_setparam) {
    static u8 sp[32];
    memset_(sp, 0, sizeof sp);
    show("setparam 0", sc2(PR_NR_sched_setparam, 0, sp));
    show("getparam", sc2(PR_NR_sched_getparam, 0, sp));
    puts_("  prio="); putu(*(u32 *)sp); putc_('\n');
    show("setparam bad", sc2(PR_NR_sched_setparam, 999999, sp));
}

GEN(sched_setscheduler) {
    static u8 sp[32];
    memset_(sp, 0, sizeof sp);
    show("setscheduler OTHER", sc3(PR_NR_sched_setscheduler, 0, PR_SCHED_OTHER, sp));
    show("setscheduler FIFO", sc3(PR_NR_sched_setscheduler, 0, PR_SCHED_FIFO, sp));
    show("setscheduler bad", sc3(PR_NR_sched_setscheduler, 0, 9, sp));
    show("setscheduler bad pid", sc3(PR_NR_sched_setscheduler, 999999, PR_SCHED_OTHER, sp));
}

GEN(sched_rr_get_interval) {
    static u8 ts[16]; /* timespec */
    memset_(ts, 0, sizeof ts);
    show("rr_interval", sc2(PR_NR_sched_rr_get_interval, 0, ts));
    puts_("  sec="); putu(*(u64 *)ts); putc_('\n');
    show("rr_interval bad", sc2(PR_NR_sched_rr_get_interval, 999999, ts));
}
