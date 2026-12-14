/* Time and timers: nanosleep, clock_nanosleep, clock_getres, gettimeofday, time,
 * times, getitimer, setitimer, timer_create, timer_settime, timer_gettime,
 * timer_getoverrun, timer_delete, sysinfo (35, 230, 229, 96, 201, 100, 36, 38, 222,
 * 223, 224, 225, 226, 99).
 *
 * clock_gettime is covered by time.c.  Sleeps use a zero request so they return at once.
 * Values that move with the wall clock (gettimeofday's tv_sec, time()'s result,
 * sysinfo's uptime) are not printed; only return values and fixed fields (times' tick
 * count, sysinfo's procs, clock_getres' resolution) are.  timer_create returns a timer
 * id that is used and deleted within the generator.  The fixture tree (/fixture,
 * /scratch, /tmp) is not touched. */
#define TM_REALTIME 0
#define TM_MONOTONIC 1
#define TM_ITIMER_REAL 0
#define TM_ABSTIME 1
#define TM_TIMERFD 0

/* x86-64 numbers (ref/syscall_64.tbl). */
#define TM_NR_nanosleep 35
#define TM_NR_getitimer 36
#define TM_NR_setitimer 38
#define TM_NR_gettimeofday 96
#define TM_NR_sysinfo 99
#define TM_NR_times 100
#define TM_NR_time 201
#define TM_NR_timer_create 222
#define TM_NR_timer_settime 223
#define TM_NR_timer_gettime 224
#define TM_NR_timer_getoverrun 225
#define TM_NR_timer_delete 226
#define TM_NR_clock_getres 229
#define TM_NR_clock_nanosleep 230

GEN(nanosleep) {
    static u64 req[2], rem[2];
    memset_(req, 0, 16);
    memset_(rem, 0, 16);
    show("nanosleep 0", sc2(TM_NR_nanosleep, req, rem));
    req[0] = 1; /* 1s */
    show("nanosleep bad clock", sc2(TM_NR_nanosleep, req, rem));
}

GEN(clock_nanosleep) {
    static u64 req[2], rem[2];
    memset_(req, 0, 16);
    memset_(rem, 0, 16);
    show("cnanosleep 0", sc4(TM_NR_clock_nanosleep, TM_MONOTONIC, 0, req, rem));
    show("cnanosleep abstime", sc4(TM_NR_clock_nanosleep, TM_MONOTONIC, TM_ABSTIME, req, rem));
    show("cnanosleep bad clock", sc4(TM_NR_clock_nanosleep, 99, 0, req, rem));
}

GEN(clock_getres) {
    static u64 res[2];
    memset_(res, 0, 16);
    show("getres", sc2(TM_NR_clock_getres, TM_MONOTONIC, res));
    puts_("  sec="); putu(res[0]);
    puts_(" nsec="); putu(res[1]);
    putc_('\n');
    show("getres bad", sc2(TM_NR_clock_getres, 99, res));
}

GEN(gettimeofday) {
    static u64 tv[2], tz;
    show("gettimeofday", sc2(TM_NR_gettimeofday, tv, &tz));
    show("gettimeofday tz", sc2(TM_NR_gettimeofday, tv, 0));
}

GEN(time) {
    static u64 t;
    i64 rr = sc1(TM_NR_time, &t);
    puts_("time ok = "); putd(rr > 0); putc_('\n');
    show("time bad ok", sc1(TM_NR_time, 0) > 0);
}

GEN(times) {
    static u64 buf[40];
    memset_(buf, 0, sizeof buf);
    show("times ok", sc1(TM_NR_times, buf) > 0);
}

GEN(getitimer) {
    static u8 it[32];
    memset_(it, 0, sizeof it);
    show("getitimer", sc2(TM_NR_getitimer, TM_ITIMER_REAL, it));
    show("getitimer bad", sc2(TM_NR_getitimer, 9, it));
}

GEN(setitimer) {
    static u8 it[32], old[32];
    memset_(it, 0, sizeof it);
    memset_(old, 0, sizeof old);
    show("setitimer 0", sc3(TM_NR_setitimer, TM_ITIMER_REAL, it, old));
    show("setitimer bad", sc3(TM_NR_setitimer, 9, it, old));
}

GEN(timer_create) {
    static u8 sev[32];
    memset_(sev, 0, sizeof sev);
    static u64 tid;
    show("timer_create", sc3(TM_NR_timer_create, TM_MONOTONIC, sev, &tid));
    puts_("  tid ok = "); putd(tid != 0); putc_('\n');
    show("timer_delete", sc1(TM_NR_timer_delete, tid));
    show("timer_create bad clock", sc3(TM_NR_timer_create, 99, sev, &tid));
}

GEN(timer_settime) {
    static u8 sev[32], spec[32], old[32];
    memset_(sev, 0, sizeof sev);
    memset_(spec, 0, sizeof spec);
    memset_(old, 0, sizeof old);
    static u64 tid;
    sc3(TM_NR_timer_create, TM_MONOTONIC, sev, &tid);
    show("timer_settime", sc4(TM_NR_timer_settime, tid, 0, spec, old));
    show("timer_gettime", sc2(TM_NR_timer_gettime, tid, spec));
    show("timer_getoverrun", sc1(TM_NR_timer_getoverrun, tid));
    show("timer_delete", sc1(TM_NR_timer_delete, tid));
    show("settime bad tid", sc4(TM_NR_timer_settime, 999999, 0, spec, old));
}

GEN(timer_gettime) {
    static u8 sev[32], spec[32];
    memset_(sev, 0, sizeof sev);
    memset_(spec, 0, sizeof spec);
    static u64 tid;
    sc3(TM_NR_timer_create, TM_MONOTONIC, sev, &tid);
    show("timer_gettime", sc2(TM_NR_timer_gettime, tid, spec));
    show("timer_delete", sc1(TM_NR_timer_delete, tid));
    show("gettime bad tid", sc2(TM_NR_timer_gettime, 999999, spec));
}

GEN(timer_getoverrun) {
    static u8 sev[32];
    memset_(sev, 0, sizeof sev);
    static u64 tid;
    sc3(TM_NR_timer_create, TM_MONOTONIC, sev, &tid);
    show("getoverrun", sc1(TM_NR_timer_getoverrun, tid));
    show("timer_delete", sc1(TM_NR_timer_delete, tid));
    show("getoverrun bad", sc1(TM_NR_timer_getoverrun, 999999));
}

GEN(timer_delete) {
    static u8 sev[32];
    memset_(sev, 0, sizeof sev);
    static u64 tid;
    sc3(TM_NR_timer_create, TM_MONOTONIC, sev, &tid);
    show("timer_delete", sc1(TM_NR_timer_delete, tid));
    show("timer_delete again", sc1(TM_NR_timer_delete, tid));
    show("timer_delete bad", sc1(TM_NR_timer_delete, 999999));
}

GEN(sysinfo) {
    static u8 si[112];
    memset_(si, 0, sizeof si);
    show("sysinfo ok", sc1(TM_NR_sysinfo, si) == 0);
}