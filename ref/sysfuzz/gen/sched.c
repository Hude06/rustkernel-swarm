/* The scheduling and priority syscalls: getpriority, setpriority,
 * sched_setparam, sched_getparam, sched_setscheduler, sched_getscheduler,
 * sched_get_priority_max, sched_get_priority_min, sched_rr_get_interval,
 * sched_setaffinity, sched_getaffinity, sched_setattr, sched_getattr,
 * ioprio_set, ioprio_get, getcpu.
 *
 * Everything acts on the calling process (init) or on ids that do not
 * exist, so nothing one case does can be seen by the next except the
 * process's own nice value and affinity, which every case restores to
 * what it found. The guest has one CPU on one node, but even that is
 * never printed: affinity results show only the syscall return, the
 * getcpu results only the return, and the RR interval is never printed
 * (its value depends on kernel configuration). No RT policy is ever
 * installed: only SCHED_OTHER/BATCH round-trips and error paths, so the
 * init can never starve the console. Nothing printed depends on
 * addresses, times or pids, so the same seed gives the same lines on
 * any kernel. */
#define SC_NR_getpriority 140
#define SC_NR_setpriority 141
#define SC_NR_sched_setparam 142
#define SC_NR_sched_getparam 143
#define SC_NR_sched_setscheduler 144
#define SC_NR_sched_getscheduler 145
#define SC_NR_sched_get_priority_max 146
#define SC_NR_sched_get_priority_min 147
#define SC_NR_sched_rr_get_interval 148
#define SC_NR_sched_setaffinity 203
#define SC_NR_sched_getaffinity 204
#define SC_NR_ioprio_set 251
#define SC_NR_ioprio_get 252
#define SC_NR_getcpu 309
#define SC_NR_sched_setattr 314
#define SC_NR_sched_getattr 315

#define SC_PRIO_PROCESS 0
#define SC_PRIO_PGRP 1
#define SC_PRIO_USER 2

#define SC_SCHED_OTHER 0
#define SC_SCHED_BATCH 3

#define SC_IOPRIO_WHO_PROCESS 1
#define SC_IOPRIO_WHO_PGRP 2
#define SC_IOPRIO_WHO_USER 3
#define SC_IOPRIO_CLASS_NONE 0

/* struct sched_attr, as the kernel sees it (48 bytes). */
struct sc_attr {
    u32 size;
    u32 policy;
    u64 flags;
    i32 nice;
    u32 priority;
    u64 runtime;
    u64 deadline;
    u64 period;
};

GEN(getpriority) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 which = PICK(r, SC_PRIO_PROCESS, SC_PRIO_PGRP, SC_PRIO_USER, 99, (u64)-1);
        u64 who = PICK(r, 0, 0, 4040);
        if (which != SC_PRIO_PROCESS && which != SC_PRIO_PGRP && which != SC_PRIO_USER) who = 0;
        puts_("getpriority("); putu(which); puts_(", "); putu(who); puts_(") = ");
        i64 got = sc3(SC_NR_getpriority, (i64)which, (i64)who, 0);
        putret(got);
        putc_('\n');
    }
}

GEN(setpriority) {
    /* Read the current nice so the case can put it back: cases share the
       process, but the same seed always takes the same path. */
    i64 save = sc3(SC_NR_getpriority, SC_PRIO_PROCESS, 0, 0);
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 which = PICK(r, SC_PRIO_PROCESS, SC_PRIO_PGRP, SC_PRIO_USER, 99);
        u64 who = PICK(r, 0, 0, 4040);
        i64 nice = (i64)(i32)PICK(r, 0, 1, 5, 19, -1, -20, (u64)-1);
        if (which == 99) who = 0;
        puts_("setpriority("); putu(which); puts_(", "); putu(who); puts_(", "); putd(nice); puts_(") = ");
        i64 got = sc3(SC_NR_setpriority, (i64)which, (i64)who, (i64)nice);
        putret(got);
        putc_('\n');
    }
    /* restore our own nice (PGRP/USER changes die with the process group
       accounting only insofar as init is alone; process nice is the one
       that could leak into later cases) */
    if (save >= -20 && save <= 19)
        sc3(SC_NR_setpriority, SC_PRIO_PROCESS, 0, save);
}

GEN(sched_setparam) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        i32 prio = (i32)PICK(r, 0, 0, 1, 99);
        int bad = chance(r, 8);
        i64 p = bad ? (i64)BADPTR : (i64)(i32[]){prio, 0, 0, 0};
        u64 pid = PICK(r, 0, 0, 4040);
        puts_("sched_setparam("); putu(pid); puts_(", prio="); putd(prio);
        if (bad) puts_(" BAD) = "); else puts_(") = ");
        i64 got = sc3(SC_NR_sched_setparam, (i64)pid, p, 0);
        putret(got);
        putc_('\n');
    }
}

GEN(sched_getparam) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 pid = PICK(r, 0, 0, 4040);
        int bad = chance(r, 8);
        u32 param[4] = {0x5a5a5a5a, 0, 0, 0};
        i64 p = bad ? (i64)BADPTR : (i64)param;
        puts_("sched_getparam("); putu(pid); puts_(") = ");
        i64 got = bad ? sc2(SC_NR_sched_getparam, (i64)pid, p)
                      : sc2(SC_NR_sched_getparam, (i64)pid, p);
        putret(got);
        if (got == 0 && !bad) { puts_("  prio="); putd((i64)(i32)param[0]); }
        puts_("\n");
    }
}

GEN(sched_setscheduler) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        /* never install an RT policy: only OTHER/BATCH and error paths */
        /* SCHED_IDLE is never installed either: on a busy host it could
           starve the console out from under the case. */
        u64 pol = PICK(r, SC_SCHED_OTHER, SC_SCHED_OTHER, SC_SCHED_BATCH, 99, (u64)-1);
        i32 prio = (i32)PICK(r, 0, 0, 1);
        int nullp = chance(r, 15);
        u64 pid = PICK(r, 0, 0, 4040);
        u32 param[4] = {(u32)prio, 0, 0, 0};
        i64 p = nullp ? 0 : (i64)param;
        puts_("sched_setscheduler("); putu(pid); puts_(", pol="); putu(pol);
        puts_(nullp ? ", NULL) = " : ", param) = ");
        i64 got = sc4(SC_NR_sched_setscheduler, (i64)pid, (i64)pol, p, 0);
        putret(got);
        putc_('\n');
    }
    /* make sure we are back on OTHER no matter what the case tried */
    sc4(SC_NR_sched_setscheduler, 0, SC_SCHED_OTHER, 0, 0);
}

GEN(sched_getscheduler) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 pid = PICK(r, 0, 0, 4040);
        puts_("sched_getscheduler("); putu(pid); puts_(") = ");
        i64 got = sc2(SC_NR_sched_getscheduler, (i64)pid, 0);
        putret(got);
        putc_('\n');
    }
}

GEN(sched_get_priority_max) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 pol = PICK(r, SC_SCHED_OTHER, SC_SCHED_BATCH, 1, 2, 5, 99, (u64)-1);
        puts_("sched_get_priority_max("); putu(pol); puts_(") = ");
        i64 got = sc1(SC_NR_sched_get_priority_max, (i64)pol);
        putret(got);
        putc_('\n');
    }
}

GEN(sched_get_priority_min) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 pol = PICK(r, SC_SCHED_OTHER, SC_SCHED_BATCH, 1, 2, 5, 99, (u64)-1);
        puts_("sched_get_priority_min("); putu(pol); puts_(") = ");
        i64 got = sc1(SC_NR_sched_get_priority_min, (i64)pol);
        putret(got);
        putc_('\n');
    }
}

GEN(sched_rr_get_interval) {
    int n = 1 + (int)below(r, 3);
    for (int i = 0; i < n; i++) {
        u64 pid = PICK(r, 0, 0, 4040);
        int bad = chance(r, 10);
        u64 tsbuf[2] = {0, 0};
        i64 ts = bad ? (i64)BADPTR : (i64)tsbuf;
        puts_("sched_rr_get_interval("); putu(pid);
        if (bad) puts_(" BADPTR) = "); else puts_(") = ");
        /* the interval itself is never printed: it depends on kernel config */
        i64 got = sc3(SC_NR_sched_rr_get_interval, (i64)pid, ts, 0);
        putret(got);
        putc_('\n');
    }
}

GEN(sched_setaffinity) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 pid = PICK(r, 0, 0, 4040);
        u64 kind = PICK(r, 0, 1, 2, 3); /* ok, size 0, BADPTR, empty mask */
        u64 mask[2] = {1, 0};
        u64 size = 8;
        if (kind == 1) size = 0;
        if (kind == 3) { mask[0] = 0; mask[1] = 0; }
        i64 m = kind == 2 ? (i64)BADPTR : (i64)mask;
        puts_("sched_setaffinity("); putu(pid); puts_(", size="); putu(size); puts_(") = ");
        i64 got = sc4(SC_NR_sched_setaffinity, (i64)pid, (i64)size, m, 0);
        putret(got);
        putc_('\n');
    }
    /* stay on the full default mask */
    u64 mask[2] = {(u64)-1, (u64)-1};
    sc4(SC_NR_sched_setaffinity, 0, 8, (i64)mask, 0);
}

GEN(sched_getaffinity) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 pid = PICK(r, 0, 0, 4040);
        int bad = chance(r, 8);
        u64 size = PICK(r, 8, 8, 0, 16);
        u64 mask[4] = {0x5a5a5a5a5a5a5a5a, 0, 0, 0};
        i64 m = bad ? (i64)BADPTR : (i64)mask;
        puts_("sched_getaffinity("); putu(pid); puts_(", size="); putu(size); puts_(") = ");
        i64 got = sc4(SC_NR_sched_getaffinity, (i64)pid, (i64)size, m, 0);
        putret(got);
        /* the mask itself depends on the CPU count, so it is never printed */
        putc_('\n');
    }
}

GEN(sched_setattr) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        struct sc_attr at;
        memset_(&at, 0, sizeof at);
        at.size = (u32)PICK(r, 48, 48, 48, 0, 8, (u32)-1);
        at.policy = (u32)PICK(r, SC_SCHED_OTHER, SC_SCHED_OTHER, SC_SCHED_BATCH, 99);
        at.nice = (i32)PICK(r, 0, 1, -1);
        int bad = chance(r, 8);
        u64 pid = PICK(r, 0, 0, 4040);
        puts_("sched_setattr("); putu(pid); puts_(", size="); putu(at.size);
        puts_(", pol="); putu(at.policy);
        if (bad) puts_(" BAD) = "); else puts_(") = ");
        i64 got = bad ? sc4(SC_NR_sched_setattr, (i64)pid, (i64)BADPTR, 0, 0)
                      : sc4(SC_NR_sched_setattr, (i64)pid, (i64)&at, 0, 0);
        putret(got);
        putc_('\n');
    }
    /* back to OTHER/0 nice */
    struct sc_attr at;
    memset_(&at, 0, sizeof at);
    at.size = 48; at.policy = SC_SCHED_OTHER; at.nice = 0;
    sc4(SC_NR_sched_setattr, 0, (i64)&at, 0, 0);
}

GEN(sched_getattr) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        struct sc_attr at;
        memset_(&at, 0xCC, sizeof at);
        at.size = (u32)PICK(r, 48, 48, 0, 16, (u32)-1);
        u64 pid = PICK(r, 0, 0, 4040);
        int bad = chance(r, 8);
        puts_("sched_getattr("); putu(pid); puts_(", size="); putu(at.size);
        if (bad) puts_(" BAD) = "); else puts_(") = ");
        i64 got = bad ? sc4(SC_NR_sched_getattr, (i64)pid, (i64)BADPTR, (i64)at.size, 0)
                      : sc4(SC_NR_sched_getattr, (i64)pid, (i64)&at, (i64)at.size, 0);
        putret(got);
        if (got == 0 && !bad) { puts_("  pol="); putu(at.policy); }
        puts_("\n");
    }
}

GEN(ioprio_set) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 which = PICK(r, SC_IOPRIO_WHO_PROCESS, SC_IOPRIO_WHO_PGRP, SC_IOPRIO_WHO_USER, 99);
        u64 who = PICK(r, 0, 0, 4040);
        u64 cls = PICK(r, SC_IOPRIO_CLASS_NONE, SC_IOPRIO_CLASS_NONE, 4, 99);
        u64 prio = PICK(r, 0, 0, 3, 7, 8, 99);
        /* class NONE with prio>7 is EINVAL; keep the pair legal mostly */
        if (cls == SC_IOPRIO_CLASS_NONE && prio > 7) prio = (u64)below(r, 8);
        if (which == 99) who = 0;
        i64 data = (i64)((cls << 13) | prio);
        puts_("ioprio_set("); putu(which); puts_(", "); putu(who); puts_(", 0x"); putx((u64)data); puts_(") = ");
        i64 got = sc3(SC_NR_ioprio_set, (i64)which, (i64)who, data);
        putret(got);
        putc_('\n');
    }
    sc3(SC_NR_ioprio_set, SC_IOPRIO_WHO_PROCESS, 0, 0); /* back to NONE/0 */
}

GEN(ioprio_get) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 which = PICK(r, SC_IOPRIO_WHO_PROCESS, SC_IOPRIO_WHO_PGRP, SC_IOPRIO_WHO_USER, 99);
        u64 who = PICK(r, 0, 0, 4040);
        if (which == 99) who = 0;
        puts_("ioprio_get("); putu(which); puts_(", "); putu(who); puts_(") = ");
        i64 got = sc3(SC_NR_ioprio_get, (i64)which, (i64)who, 0);
        putret(got);
        putc_('\n');
    }
}

GEN(getcpu) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 kind = PICK(r, 0, 0, 0, 1, 2, 3);
        u64 cpu = 0x5a5a, node = 0x5a5a;
        i64 c = kind == 1 || kind == 3 ? (i64)BADPTR : (i64)&cpu;
        i64 nd = kind == 2 || kind == 3 ? (i64)BADPTR : (i64)&node;
        puts_("getcpu(");
        if (kind) puts_("BAD"); else puts_("ok");
        puts_(") = ");
        i64 got = sc3(SC_NR_getcpu, c, nd, 0);
        putret(got);
        /* cpu and node numbers depend on the machine, so they are never
           printed; only whether the call answered is */
        putc_('\n');
    }
}