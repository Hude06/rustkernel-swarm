/* Signals: rt_sigaction, rt_sigprocmask, rt_sigpending, rt_sigtimedwait,
 * rt_sigqueueinfo, rt_tgsigqueueinfo, rt_sigsuspend, rt_sigreturn, sigaltstack,
 * kill, tkill, tgkill, pause, alarm (13, 14, 15, 127, 128, 129, 130, 131, 62, 34, 37,
 * 200, 234, 297).
 *
 * Every generator works on the process itself: it installs SIG_IGN/SIG_DFL handlers
 * (handler addresses are never printed, only flags and masks), blocks and unblocks
 * signals, sends signals to itself and waits for them.  rt_sigreturn is exercised with
 * a hand-built ucontext whose RIP points at a local label, so control returns into the
 * generator.  alarm/pause/rt_sigsuspend use alarm(1) so they return -EINTR after about
 * a second.  The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define SG_SIG_IGN 1
#define SG_SIG_DFL 0
#define SG_BLOCK 0
#define SG_UNBLOCK 1
#define SG_SETMASK 2
#define SG_USR1 10
#define SG_USR2 12
#define SG_ALRM 14
#define SG_TERM 15
#define SG_KILL 9
#define SG_STOP 19
#define SG_CONT 18
#define SG_REG_RSP 11
#define SG_REG_RIP 12

/* x86-64 numbers (ref/syscall_64.tbl). */
#define SG_NR_rt_sigaction 13
#define SG_NR_rt_sigprocmask 14
#define SG_NR_rt_sigreturn 15
#define SG_NR_rt_sigpending 127
#define SG_NR_rt_sigtimedwait 128
#define SG_NR_rt_sigqueueinfo 129
#define SG_NR_rt_sigsuspend 130
#define SG_NR_sigaltstack 131
#define SG_NR_kill 62
#define SG_NR_pause 34
#define SG_NR_alarm 37
#define SG_NR_tkill 200
#define SG_NR_tgkill 234
#define SG_NR_rt_tgsigqueueinfo 297

/* struct kernel_sigaction: handler @0, flags @8, restorer @16, mask @24 (32 bytes). */
static u8 sg_ign[32], sg_dfl[32], sg_old[32];

static void sg_set_ign(void) { memset_(sg_ign, 0, 32); *(u64 *)sg_ign = SG_SIG_IGN; }
static void sg_set_dfl(void) { memset_(sg_dfl, 0, 32); *(u64 *)sg_dfl = SG_SIG_DFL; }

static void sg_show_old(const char *tag) {
    puts_(tag);
    puts_(" flags="); putu(*(u64 *)(sg_old + 8));
    puts_(" mask="); puthex_bytes(sg_old + 24, 8);
    putc_('\n');
}

GEN(rt_sigaction) {
    sg_set_ign();
    show("sigaction USR1 IGN", sc4(SG_NR_rt_sigaction, SG_USR1, sg_ign, sg_old, 8));
    sg_show_old("  old");
    sg_set_dfl();
    show("sigaction USR1 DFL", sc4(SG_NR_rt_sigaction, SG_USR1, sg_dfl, sg_old, 8));
    sg_show_old("  old");
    show("sigaction USR2 IGN", sc4(SG_NR_rt_sigaction, SG_USR2, sg_ign, sg_old, 8));
    show("sigaction KILL", sc4(SG_NR_rt_sigaction, SG_KILL, sg_ign, sg_old, 8));
    show("sigaction STOP", sc4(SG_NR_rt_sigaction, SG_STOP, sg_ign, sg_old, 8));
    show("sigaction bad signo", sc4(SG_NR_rt_sigaction, 64, sg_ign, sg_old, 8));
    show("sigaction bad size", sc4(SG_NR_rt_sigaction, SG_USR1, sg_ign, sg_old, 4));
}

GEN(rt_sigprocmask) {
    static u8 set[8], old[8];
    memset_(set, 0, 8);
    set[0] = 1 << (SG_USR1 - 1);
    show("procmask BLOCK USR1", sc4(SG_NR_rt_sigprocmask, SG_BLOCK, set, old, 8));
    puts_("  old="); puthex_bytes(old, 8); putc_('\n');
    show("procmask UNBLOCK USR1", sc4(SG_NR_rt_sigprocmask, SG_UNBLOCK, set, old, 8));
    show("procmask SETMASK empty", sc4(SG_NR_rt_sigprocmask, SG_SETMASK, old, old, 8));
    show("procmask bad how", sc4(SG_NR_rt_sigprocmask, 3, set, old, 8));
    show("procmask bad size", sc4(SG_NR_rt_sigprocmask, SG_BLOCK, set, old, 4));
}

GEN(rt_sigpending) {
    static u8 set[8], old[8];
    memset_(set, 0, 8);
    set[0] = 1 << (SG_USR1 - 1);
    sc4(SG_NR_rt_sigprocmask, SG_BLOCK, set, old, 8);
    memset_(set, 0, 8);
    show("sigpending blocked", sc2(SG_NR_rt_sigpending, set, 8));
    puts_("  mask="); puthex_bytes(set, 8); putc_('\n');
    sc4(SG_NR_rt_sigprocmask, SG_UNBLOCK, set, old, 8);
    show("sigpending unblocked", sc2(SG_NR_rt_sigpending, set, 8));
    puts_("  mask="); puthex_bytes(set, 8); putc_('\n');
    show("sigpending bad size", sc2(SG_NR_rt_sigpending, set, 4));
}

GEN(rt_sigtimedwait) {
    static u8 set[8];
    memset_(set, 0, 8);
    set[0] = 1 << (SG_USR1 - 1);
    sc4(SG_NR_rt_sigprocmask, SG_BLOCK, set, set, 8);
    show("sigtimedwait none", sc4(SG_NR_rt_sigtimedwait, set, 0, 0, 0));
    show("kill self USR1", sc2(SG_NR_kill, sc0(NR_getpid), SG_USR1));
    show("sigtimedwait got", sc4(SG_NR_rt_sigtimedwait, set, 0, 0, 0));
    sc4(SG_NR_rt_sigprocmask, SG_UNBLOCK, set, set, 8);
    show("sigtimedwait bad set", sc4(SG_NR_rt_sigtimedwait, 0, 0, 0, 0));
}

GEN(rt_sigqueueinfo) {
    static u8 set[8];
    memset_(set, 0, 8);
    set[0] = 1 << (SG_USR2 - 1);
    sc4(SG_NR_rt_sigprocmask, SG_BLOCK, set, set, 8);
    i64 pid = sc0(NR_getpid);
    show("sigqueueinfo USR2", sc3(SG_NR_rt_sigqueueinfo, pid, SG_USR2, 0));
    show("sigtimedwait got", sc4(SG_NR_rt_sigtimedwait, set, 0, 0, 0));
    sc4(SG_NR_rt_sigprocmask, SG_UNBLOCK, set, set, 8);
    show("sigqueueinfo bad sig", sc3(SG_NR_rt_sigqueueinfo, pid, 64, 0));
    show("sigqueueinfo bad pid", sc3(SG_NR_rt_sigqueueinfo, 999999, SG_USR2, 0));
}

GEN(rt_tgsigqueueinfo) {
    static u8 set[8];
    memset_(set, 0, 8);
    set[0] = 1 << (SG_USR1 - 1);
    sc4(SG_NR_rt_sigprocmask, SG_BLOCK, set, set, 8);
    i64 pid = sc0(NR_getpid);
    show("tgsigqueueinfo", sc4(SG_NR_rt_tgsigqueueinfo, pid, pid, SG_USR1, 0));
    show("sigtimedwait got", sc4(SG_NR_rt_sigtimedwait, set, 0, 0, 0));
    sc4(SG_NR_rt_sigprocmask, SG_UNBLOCK, set, set, 8);
    show("tgsigqueueinfo bad tid", sc4(SG_NR_rt_tgsigqueueinfo, pid, 999999, SG_USR1, 0));
}

static void sg_noop(void) { }
static void sg_restorer(void) { __asm__ volatile("movl $15, %%eax\n\tsyscall" ::: "rax", "rcx", "r11"); }

GEN(rt_sigsuspend) {
    static u8 mask[8];
    memset_(mask, 0, 8);
    i64 pid = sc0(NR_getpid);
    show("kill self USR1", sc2(SG_NR_kill, pid, SG_USR1));
    show("sigsuspend", sc2(SG_NR_rt_sigsuspend, mask, 8));
}

/* ucontext: gregs at offset 40 (23 u64).  RIP -> cont label. */
GEN(rt_sigreturn) {
    static u8 frame[256];
    memset_(frame, 0, sizeof frame);
    u64 *g = (u64 *)(frame + 40);
    g[SG_REG_RSP] = (u64)(void *)frame + 200;
    g[SG_REG_RIP] = (u64)&&cont;
    __asm__ volatile("movq %0, %%rsp\n\tmovl $15, %%eax\n\tsyscall"
                     :: "r"((u64)(void *)frame) : "rax", "rcx", "r11", "memory");
cont:
    puts_("  back after sigreturn\n");
}

GEN(sigaltstack) {
    static u8 stack[4096];
    static u8 ss[24]; /* ss_sp @0, ss_flags @8, ss_size @16 */
    memset_(ss, 0, 24);
    *(void **)ss = stack;
    *(u64 *)(ss + 16) = sizeof stack;
    show("sigaltstack set", sc2(SG_NR_sigaltstack, ss, 0));
    show("sigaltstack get", sc2(SG_NR_sigaltstack, 0, ss));
    puts_("  flags="); putu(*(u64 *)(ss + 8));
    putc_('\n');
    *(u64 *)(ss + 8) = 2; /* SS_DISABLE */
    show("sigaltstack disable", sc2(SG_NR_sigaltstack, ss, 0));
}

GEN(kill) {
    i64 pid = sc0(NR_getpid);
    sg_set_ign();
    sc4(SG_NR_rt_sigaction, SG_USR1, sg_ign, 0, 8);
    show("kill self USR1", sc2(SG_NR_kill, pid, SG_USR1));
    show("kill self 0", sc2(SG_NR_kill, pid, 0));
    show("kill selfgroup 0", sc2(SG_NR_kill, 0, 0));
    show("kill bad pid", sc2(SG_NR_kill, 999999, SG_USR1));
    show("kill bad sig", sc2(SG_NR_kill, pid, 64));
    show("kill SIGKILL self", sc2(SG_NR_kill, pid, SG_KILL));
}

GEN(tkill) {
    i64 pid = sc0(NR_getpid);
    sg_set_ign();
    sc4(SG_NR_rt_sigaction, SG_USR1, sg_ign, 0, 8);
    show("tkill self", sc2(SG_NR_tkill, pid, SG_USR1));
    show("tkill bad tid", sc2(SG_NR_tkill, 999999, SG_USR1));
    show("tkill bad sig", sc2(SG_NR_tkill, pid, 64));
}

GEN(tgkill) {
    i64 pid = sc0(NR_getpid);
    sg_set_ign();
    sc4(SG_NR_rt_sigaction, SG_USR1, sg_ign, 0, 8);
    show("tgkill", sc3(SG_NR_tgkill, pid, pid, SG_USR1));
    show("tgkill bad tid", sc3(SG_NR_tgkill, pid, 999999, SG_USR1));
    show("tgkill bad sig", sc3(SG_NR_tgkill, pid, pid, 64));
}

GEN(pause) {
    sg_set_ign();
    i64 pid = sc0(NR_getpid);
    show("kill self USR1", sc2(SG_NR_kill, pid, SG_USR1));
    show("pause", sc0(SG_NR_pause));
}

GEN(alarm) {
    show("alarm 5", sc1(SG_NR_alarm, 5));
    show("alarm 0 cancel", sc1(SG_NR_alarm, 0));
    show("alarm 1", sc1(SG_NR_alarm, 1));
    show("alarm cancel2", sc1(SG_NR_alarm, 0));
}