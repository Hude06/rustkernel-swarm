/* Processes and scheduling: fork, vfork, execveat, wait4, waitid,
 * sched_getaffinity, sched_setaffinity, sched_yield, sched_get_priority_max,
 * sched_get_priority_min, sched_getscheduler, sched_getparam, sched_setparam,
 * sched_setscheduler, sched_rr_get_interval (57, 58, 322, 61, 247, 204, 203, 24, 146,
 * 147, 145, 143, 142, 144, 148).
 *
 * fork/vfork children print nothing and exit immediately so the console output stays
 * deterministic; the parent reaps them with wait4/waitid and prints the status.
 * execveat is exercised with paths that fail (ENOENT/ENOEXEC).  The sched_* generators
 * query and set the process's own scheduling parameters and affinity mask.  The fixture
 * tree (/fixture, /scratch, /tmp) is not touched. */
#define PR_SCHED_OTHER 0
#define PR_SCHED_FIFO 1
#define PR_SCHED_RR 2
#define WNOHANG 1

/* x86-64 numbers (ref/syscall_64.tbl). */
#define PR_NR_fork 57
#define PR_NR_vfork 58
#define PR_NR_execveat 322
#define PR_NR_wait4 61
#define PR_NR_waitid 247
#define PR_NR_sched_getaffinity 204
#define PR_NR_sched_setaffinity 203
#define PR_NR_sched_yield 24
#define PR_NR_sched_get_priority_max 146
#define PR_NR_sched_get_priority_min 147
#define PR_NR_sched_getscheduler 145
#define PR_NR_sched_getparam 143
#define PR_NR_sched_setparam 142
#define PR_NR_sched_setscheduler 144
#define PR_NR_sched_rr_get_interval 148
#define PR_NR_exit_group 231

GEN(fork) {
    i64 pid = sc0(PR_NR_fork);
    if (pid == 0) { sc1(PR_NR_exit_group, 0); for (;;) {} }
    show("fork parent ok", pid > 0);
    static u32 status;
    i64 w = sc4(PR_NR_wait4, pid, &status, 0, 0);
    show("wait4 ok", w > 0);
    puts_("  status="); putu(status); putc_(10);
}

GEN(vfork) {
    i64 pid = sc0(PR_NR_vfork);
    if (pid == 0) { sc1(PR_NR_exit_group, 0); for (;;) {} }
    show("vfork parent ok", pid > 0);
    static u32 status;
    i64 w = sc4(PR_NR_wait4, pid, &status, 0, 0);
    show("wait4 ok", w > 0);
    puts_("  status="); putu(status); putc_(10);
}

GEN(execveat) {
    static const char *av[] = { "/bin/true", 0 };
    const char **avp = av;
    show("execveat missing", sc5(PR_NR_execveat, -100, "/no/such/file", (i64)avp, 0, 0));
    show("execveat dir", sc5(PR_NR_execveat, -100, "/fixture", (i64)avp, 0, 0));
    show("execveat AT_EMPTY_PATH", sc5(PR_NR_execveat, -100, "", (i64)avp, 1024, 0));
    show("execveat bad dirfd", sc5(PR_NR_execveat, 77, "/bin/true", (i64)avp, 0, 0));
}

GEN(wait4) {
    i64 pid = sc0(PR_NR_fork);
    if (pid == 0) { sc1(PR_NR_exit_group, 7); for (;;) {} }
    static u32 status;
    i64 w = sc4(PR_NR_wait4, pid, &status, 0, 0);
    show("wait4 ok", w > 0);
    puts_("  status="); putu(status); putc_(10);
    show("wait4 none", sc4(PR_NR_wait4, 0, &status, WNOHANG, 0));
    show("wait4 bad pid", sc4(PR_NR_wait4, 999999, &status, 0, 0));
}

GEN(waitid) {
    i64 pid = sc0(PR_NR_fork);
    if (pid == 0) { sc1(PR_NR_exit_group, 3); for (;;) {} }
    static u8 inf[64];
    memset_(inf, 0, sizeof inf);
    show("waitid", sc5(PR_NR_waitid, 0, pid, inf, 0, 0));
    show("waitid none", sc5(PR_NR_waitid, 0, 0, inf, 2, 0));
    show("waitid bad", sc5(PR_NR_waitid, 9, pid, inf, 0, 0));
}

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