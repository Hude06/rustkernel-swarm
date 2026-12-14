/* More identity syscalls: getpgrp, setsid, getpgid, setpgid, getsid, setresuid,
 * setresgid, setreuid, setregid, setuid, setgid, setgroups, getgroups
 * (111, 112, 121, 109, 124, 117, 119, 113, 114, 105, 106, 116, 115).
 *
 * The process runs as root (uid 0), so every set* call can restore the original ids
 * immediately after, keeping later cases deterministic.  setsid/start-new-session is
 * done once and its result printed; pgid/sid values equal the pid and are printed as
 * booleans plus the raw value only where it is the pid.  getgroups/setgroups use an
 * empty group list.  The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define ID2_SETGID_SELF 0

/* x86-64 numbers (ref/syscall_64.tbl). */
#define ID2_NR_setuid 105
#define ID2_NR_setgid 106
#define ID2_NR_setpgid 109
#define ID2_NR_getpgrp 111
#define ID2_NR_setsid 112
#define ID2_NR_setreuid 113
#define ID2_NR_setregid 114
#define ID2_NR_getgroups 115
#define ID2_NR_setgroups 116
#define ID2_NR_setresuid 117
#define ID2_NR_setresgid 119
#define ID2_NR_getpgid 121
#define ID2_NR_getsid 124

GEN(getpgrp) {
    i64 p = sc0(ID2_NR_getpgrp);
    puts_("getpgrp = "); putd(p); putc_('\n');
    show("getpgrp == getpid", p == sc0(NR_getpid));
}

GEN(setsid) {
    i64 s = sc0(ID2_NR_setsid);
    puts_("setsid = "); putd(s); putc_('\n');
    show("setsid again", sc0(ID2_NR_setsid));
}

GEN(getpgid) {
    i64 p = sc0(ID2_NR_getpgid);
    puts_("getpgid = "); putd(p); putc_('\n');
    show("getpgid self", sc2(ID2_NR_getpgid, sc0(NR_getpid), 0) == p);
    show("getpgid bad", sc2(ID2_NR_getpgid, 999999, 0));
}

GEN(setpgid) {
    i64 pid = sc0(NR_getpid);
    show("setpgid self", sc2(ID2_NR_setpgid, pid, pid));
    show("getpgid", sc2(ID2_NR_getpgid, pid, 0));
    show("setpgid bad", sc2(ID2_NR_setpgid, 999999, pid));
}

GEN(getsid) {
    i64 s = sc0(ID2_NR_getsid);
    puts_("getsid = "); putd(s); putc_('\n');
    show("getsid self", sc2(ID2_NR_getsid, sc0(NR_getpid), 0) == s);
    show("getsid bad", sc2(ID2_NR_getsid, 999999, 0));
}

GEN(setresuid) {
    show("setresuid 0", sc3(ID2_NR_setresuid, 0, 0, 0));
    show("setresuid 1000", sc3(ID2_NR_setresuid, 1000, 1000, 1000));
    show("setresuid back", sc3(ID2_NR_setresuid, 0, 0, 0));
    show("setresuid bad", sc3(ID2_NR_setresuid, -1, -1, -1) >= 0);
}

GEN(setresgid) {
    show("setresgid 0", sc3(ID2_NR_setresgid, 0, 0, 0));
    show("setresgid 1000", sc3(ID2_NR_setresgid, 1000, 1000, 1000));
    show("setresgid back", sc3(ID2_NR_setresgid, 0, 0, 0));
    show("setresgid bad", sc3(ID2_NR_setresgid, -1, -1, -1) >= 0);
}

GEN(setreuid) {
    show("setreuid 0", sc2(ID2_NR_setreuid, 0, 0));
    show("setreuid 1000", sc2(ID2_NR_setreuid, 1000, -1));
    show("setreuid back", sc2(ID2_NR_setreuid, 0, 0));
}

GEN(setregid) {
    show("setregid 0", sc2(ID2_NR_setregid, 0, 0));
    show("setregid 1000", sc2(ID2_NR_setregid, 1000, -1));
    show("setregid back", sc2(ID2_NR_setregid, 0, 0));
}

GEN(setuid) {
    show("setuid 0", sc1(ID2_NR_setuid, 0));
    show("setuid 1000", sc1(ID2_NR_setuid, 1000));
    show("setuid back", sc1(ID2_NR_setuid, 0));
}

GEN(setgid) {
    show("setgid 0", sc1(ID2_NR_setgid, 0));
    show("setgid 1000", sc1(ID2_NR_setgid, 1000));
    show("setgid back", sc1(ID2_NR_setgid, 0));
}

GEN(setgroups) {
    show("setgroups 0", sc2(ID2_NR_setgroups, 0, 0));
    static u32 g[8];
    g[0] = 1000;
    show("setgroups 1", sc2(ID2_NR_setgroups, 1, (i64)g));
    show("setgroups back", sc2(ID2_NR_setgroups, 0, 0));
    show("setgroups bad", sc2(ID2_NR_setgroups, 99, (i64)g));
}

GEN(getgroups) {
    static u32 g[8];
    show("getgroups", sc2(ID2_NR_getgroups, 8, (i64)g));
    puts_("  g0="); putu(g[0]); putc_('\n');
    show("getgroups bad size", sc2(ID2_NR_getgroups, 1, (i64)g));
}