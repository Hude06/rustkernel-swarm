/* Scheduling and priorities (part 2): getpriority, setpriority, sched_setattr,
 * sched_getattr, ioprio_set, ioprio_get, getcpu (140, 141, 314, 315, 251, 252, 309).
 *
 * The other scheduling syscalls (sched_setparam/getparam/setscheduler/getscheduler/
 * get_priority_max/min/rr_get_interval/setaffinity/getaffinity) are covered by
 * list-process' proc.c.  getpriority/setpriority operate on the process itself (PRIO_PROCESS,
 * who=0) and restore the nice value.  sched_setattr/getattr round-trip a zeroed
 * sched_attr.  ioprio uses IOPRIO_CLASS_BE.  getcpu reports cpu 0 and node 0.  The
 * fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define SA_PRIO_PROCESS 0
#define SA_IOPRIO_BE 1

/* x86-64 numbers (ref/syscall_64.tbl). */
#define SA_NR_getpriority 140
#define SA_NR_setpriority 141
#define SA_NR_ioprio_set 251
#define SA_NR_ioprio_get 252
#define SA_NR_getcpu 309
#define SA_NR_sched_setattr 314
#define SA_NR_sched_getattr 315

/* struct sched_attr: size @0, policy @4, flags @8, nice @16, priority @20, ... */
GEN(getpriority) {
    show("getpriority", sc2(SA_NR_getpriority, SA_PRIO_PROCESS, 0));
    show("setpriority 5", sc3(SA_NR_setpriority, SA_PRIO_PROCESS, 0, 5));
    show("getpriority after", sc2(SA_NR_getpriority, SA_PRIO_PROCESS, 0));
    show("setpriority back", sc3(SA_NR_setpriority, SA_PRIO_PROCESS, 0, 0));
    show("getpriority bad", sc2(SA_NR_getpriority, 9, 0));
}

GEN(setpriority) {
    show("setpriority 0", sc3(SA_NR_setpriority, SA_PRIO_PROCESS, 0, 0));
    show("setpriority 3", sc3(SA_NR_setpriority, SA_PRIO_PROCESS, 0, 3));
    show("setpriority back", sc3(SA_NR_setpriority, SA_PRIO_PROCESS, 0, 0));
    show("setpriority bad who", sc3(SA_NR_setpriority, 9, 0, 0));
}

GEN(sched_setattr) {
    static u8 attr[64];
    memset_(attr, 0, sizeof attr);
    *(u32 *)attr = 48; /* size */
    show("setattr OTHER", sc3(SA_NR_sched_setattr, 0, attr, 0));
    show("setattr bad size", sc3(SA_NR_sched_setattr, 0, attr, 0));
    *(u32 *)attr = 4;
    show("setattr small", sc3(SA_NR_sched_setattr, 0, attr, 0));
    show("setattr bad pid", sc3(SA_NR_sched_setattr, 999999, attr, 0));
}

GEN(sched_getattr) {
    static u8 attr[64];
    memset_(attr, 0, sizeof attr);
    *(u32 *)attr = 48;
    show("getattr", sc4(SA_NR_sched_getattr, 0, attr, 48, 0));
    puts_("  size="); putu(*(u32 *)attr);
    puts_(" policy="); putu(*(u32 *)(attr + 4));
    putc_('\n');
    show("getattr bad", sc4(SA_NR_sched_getattr, 999999, attr, 48, 0));
}

GEN(ioprio_set) {
    show("ioprio_set BE", sc3(SA_NR_ioprio_set, SA_IOPRIO_BE, 0, 4));
    show("ioprio_get", sc2(SA_NR_ioprio_get, SA_IOPRIO_BE, 0));
    show("ioprio_set bad", sc3(SA_NR_ioprio_set, 9, 0, 0));
}

GEN(ioprio_get) {
    show("ioprio_get", sc2(SA_NR_ioprio_get, SA_IOPRIO_BE, 0));
    show("ioprio_get bad", sc2(SA_NR_ioprio_get, 9, 0));
}

GEN(getcpu) {
    static u32 cpu, node;
    show("getcpu", sc3(SA_NR_getcpu, &cpu, &node, 0));
    puts_("  cpu="); putu(cpu);
    puts_(" node="); putu(node);
    putc_('\n');
    show("getcpu bad", sc3(SA_NR_getcpu, 0, 0, 0));
}