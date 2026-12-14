/* Host administration: reboot, sethostname, setdomainname, settimeofday, clock_settime,
 * adjtimex, clock_adjtime, acct, syslog, vhangup, iopl, ioperm, sysfs, ustat,
 * personality, uretprobe, map_shadow_stack (169, 170, 171, 164, 227, 159, 305, 163,
 * 103, 153, 172, 173, 139, 136, 135, 335, 453).
 *
 * reboot uses wrong magic bytes (EINVAL).  sethostname/setdomainname set short names.
 * settimeofday/clock_settime use a zeroed timespec.  adjtimex/clock_adjtime report a
 * status.  acct/syslog/vhangup/iopl/ioperm/sysfs/ustat are exercised with arguments that
 * fail or succeed deterministically.  personality sets the identity.  uretprobe and
 * map_shadow_stack are exercised and their errno printed.  The fixture tree (/fixture,
 * /scratch, /tmp) is not touched. */
#define HA_REBOOT_MAGIC1 0xfee1dead
#define HA_REBOOT_MAGIC2 672201
#define HA_LOG_READ 2
#define HA_PER_LINUX 0

/* x86-64 numbers (ref/syscall_64.tbl). */
#define HA_NR_reboot 169
#define HA_NR_sethostname 170
#define HA_NR_setdomainname 171
#define HA_NR_settimeofday 164
#define HA_NR_clock_settime 227
#define HA_NR_adjtimex 159
#define HA_NR_clock_adjtime 305
#define HA_NR_acct 163
#define HA_NR_syslog 103
#define HA_NR_vhangup 153
#define HA_NR_iopl 172
#define HA_NR_ioperm 173
#define HA_NR_sysfs 139
#define HA_NR_ustat 136
#define HA_NR_personality 135
#define HA_NR_uretprobe 335
#define HA_NR_map_shadow_stack 453

GEN(reboot) {
    show("reboot bad magic", sc4(HA_NR_reboot, 1, 2, HA_REBOOT_MAGIC1, 0));
    show("reboot bad cmd", sc4(HA_NR_reboot, HA_REBOOT_MAGIC1, HA_REBOOT_MAGIC2, 99, 0));
}

GEN(sethostname) {
    show("sethostname", sc2(HA_NR_sethostname, "rk", 2));
    show("sethostname long", sc2(HA_NR_sethostname, "abcdefghij", 10));
    show("sethostname empty", sc2(HA_NR_sethostname, "", 0));
}

GEN(setdomainname) {
    show("setdomainname", sc2(HA_NR_setdomainname, "rk", 2));
    show("setdomainname empty", sc2(HA_NR_setdomainname, "", 0));
}

GEN(settimeofday) {
    static u64 tv[2];
    memset_(tv, 0, 16);
    show("settimeofday", sc2(HA_NR_settimeofday, tv, 0));
    show("settimeofday tz", sc2(HA_NR_settimeofday, tv, (i64)tv));
}

GEN(clock_settime) {
    static u64 ts[2];
    memset_(ts, 0, 16);
    show("clock_settime mono", sc2(HA_NR_clock_settime, 1, ts));
    show("clock_settime bad", sc2(HA_NR_clock_settime, 99, ts));
}

GEN(adjtimex) {
    static u8 tx[176];
    memset_(tx, 0, sizeof tx);
    show("adjtimex", sc1(HA_NR_adjtimex, tx));
    show("adjtimex bad", sc1(HA_NR_adjtimex, (void *)77));
}

GEN(clock_adjtime) {
    static u8 tx[176];
    memset_(tx, 0, sizeof tx);
    show("clock_adjtime", sc2(HA_NR_clock_adjtime, 1, tx));
    show("clock_adjtime bad", sc2(HA_NR_clock_adjtime, 99, tx));
}

GEN(acct) {
    show("acct missing", sc1(HA_NR_acct, "/no/acct"));
    show("acct off", sc1(HA_NR_acct, 0));
}

GEN(syslog) {
    static u8 buf[64];
    show("syslog read", sc3(HA_NR_syslog, HA_LOG_READ, buf, 1));
    show("syslog bad type", sc3(HA_NR_syslog, 99, buf, 1));
}

GEN(vhangup) {
    show("vhangup", sc0(HA_NR_vhangup));
}

GEN(iopl) {
    show("iopl 0", sc1(HA_NR_iopl, 0));
    show("iopl 3", sc1(HA_NR_iopl, 3));
}

GEN(ioperm) {
    show("ioperm", sc3(HA_NR_ioperm, 0, 0, 0));
    show("ioperm bad", sc3(HA_NR_ioperm, 999999, 1, 0));
}

GEN(sysfs) {
    show("sysfs", sc1(HA_NR_sysfs, "/no/sysfs"));
    show("sysfs off", sc1(HA_NR_sysfs, 0));
}

GEN(ustat) {
    static u8 buf[64];
    memset_(buf, 0, sizeof buf);
    show("ustat", sc2(HA_NR_ustat, 0, buf));
    show("ustat bad", sc2(HA_NR_ustat, 999999, buf));
}

GEN(personality) {
    show("personality", sc1(HA_NR_personality, HA_PER_LINUX));
    show("personality bad", sc1(HA_NR_personality, 0xdeadbeef));
}

static void ha_fn(void) { }

GEN(uretprobe) {
    i64 pid = sc0(NR_getpid);
    show("uretprobe self", sc4(HA_NR_uretprobe, pid, (i64)ha_fn, 0, 0));
    show("uretprobe bad pid", sc4(HA_NR_uretprobe, 999999, (i64)ha_fn, 0, 0));
}

GEN(map_shadow_stack) {
    i64 a = sc2(HA_NR_map_shadow_stack, 4096, 0);
    puts_("map_shadow_stack ok = "); putd(a != 0 && (i64)a > -4095); putc_('\n');
    show("map_shadow_stack bad", sc2(HA_NR_map_shadow_stack, 0, 0));
}