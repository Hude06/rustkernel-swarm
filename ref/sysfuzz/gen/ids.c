/* getpid, getppid, gettid, getuid, geteuid, getgid, getegid: identity of /init (pid 1, root). */
static void ids_show(const char *name, int nr, rng_t *r) {
    int n = 1 + (int)below(r, 3);
    for (int i = 0; i < n; i++) show(name, sc0(nr));
}
GEN(getpid)  { ids_show("getpid()", NR_getpid, r); }
GEN(getppid) { ids_show("getppid()", NR_getppid, r); }
GEN(gettid)  { ids_show("gettid()", NR_gettid, r); }
GEN(getuid)  { ids_show("getuid()", NR_getuid, r); }
GEN(geteuid) { ids_show("geteuid()", NR_geteuid, r); }
GEN(getgid)  { ids_show("getgid()", NR_getgid, r); }
GEN(getegid) { ids_show("getegid()", NR_getegid, r); }
GEN(sched_yield) { ids_show("sched_yield()", NR_sched_yield, r); }
