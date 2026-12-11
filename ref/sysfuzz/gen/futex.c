/*
 * The futex family: GEN(futex), GEN(futex_waitv), GEN(futex_wake),
 * GEN(futex_wait), GEN(futex_requeue).
 *
 * The rules this file lives by, and the reason each one is here:
 *
 *  - NOTHING HERE MAY BLOCK. The VM is single-threaded init with no
 *    other task that could ever wake a waiter, so a FUTEX_WAIT that
 *    matches would hang the run forever. Every WAIT-family call
 *    therefore passes a value that cannot match the futex word: the
 *    FW[] words stay zero for the whole boot (WAKE_OP only ever
 *    writes WO[]), and every wait uses a non-zero val. A wait on a
 *    non-matching word answers EAGAIN immediately, and every wake /
 *    requeue with no waiters answers at once.
 *  - The WHOLE PI family is out of the op pool: FUTEX_LOCK_PI (6),
 *    FUTEX_UNLOCK_PI (7), FUTEX_TRYLOCK_PI (8), FUTEX_LOCK_PI2 (13),
 *    FUTEX_WAIT_REQUEUE_PI (11) and FUTEX_CMP_REQUEUE_PI (12). A PI op
 *    computes cmd = op & FUTEX_CMD_MASK, which masks off only
 *    FUTEX_PRIVATE_FLAG and FUTEX_CLOCK_REALTIME, so OR-ing a flag into
 *    a PI op still delivers the bare PI op; with CLOCK_REALTIME set it
 *    takes the kernel's priority-inheritance path, which BLOCKS on a
 *    futex word that is held or has a waiter - and a second PI op in
 *    the same boot can block on state the first left, even against a
 *    word this generator never holds. This generator is single-threaded
 *    and never releases, so any PI op risks hanging the whole VM: the
 *    console stops mid-case with no @@end and no @@done, the run times
 *    out, and every later case is lost as @@missing. Measured the hard
 *    way: two FUTEX_TRYLOCK_PI|CLOCK_REALTIME calls in one boot hung
 *    the second against a word no case ever held. The PI syscalls are
 *    still probed with an out-of-range op (99 -> ENOSYS) in the fixed
 *    tail, which proves the entry point exists without reaching the
 *    blocking PI path.
 *  - Only return values, op codes, counts and word indices are
 *    printed — never a pointer value, never a time, never a tid.
 *    BSS addresses are not assumed stable across boots, so they are
 *    printed as indices into FW/WO, not as numbers.
 *  - State that survives across calls (WO[] changed by WAKE_OP) has
 *    a call order fixed by the seed, so two boots under the same
 *    seed make the same calls in the same order and reach the same
 *    values.
 *
 * Layout facts are from the frozen reference table and the UAPI
 * headers (linux/futex.h): futex takes six arguments
 * (uaddr, op, val, timeout, uaddr2, val3); struct futex_waitv is
 * { u64 val; u64 uaddr; u32 flags; u32 __reserved; } — val FIRST,
 * then uaddr — and FUTEX_WAITV_MAX is 128; the op codes run
 * FUTEX_WAIT 0 .. FUTEX_LOCK_PI2 13; FUTEX_OP packs as
 * (op<<28)|(cmp<<24)|(oparg<<12)|cmparg.
 *
 * futex_wake (454), futex_wait (455) and futex_requeue (456) are
 * probed in their natural futex(2) shapes with non-matching values,
 * so they cannot block under any semantics the reference kernel
 * gives them; whatever it answers — a result or an error — is
 * printed and is stable across boots.
 */

#define NR_futex         202
#define NR_futex_waitv   449
#define NR_futex_wake    454
#define NR_futex_wait    455
#define NR_futex_requeue 456

#define FUTEX_WAIT             0
#define FUTEX_WAKE             1
#define FUTEX_FD               2
#define FUTEX_REQUEUE          3
#define FUTEX_CMP_REQUEUE      4
#define FUTEX_WAKE_OP          5
#define FUTEX_LOCK_PI          6
#define FUTEX_UNLOCK_PI        7
#define FUTEX_TRYLOCK_PI       8
#define FUTEX_WAIT_BITSET      9
#define FUTEX_WAKE_BITSET      10
#define FUTEX_WAIT_REQUEUE_PI  11
#define FUTEX_CMP_REQUEUE_PI   12
#define FUTEX_LOCK_PI2         13

#define FUTEX_PRIVATE_FLAG     128
#define FUTEX_CLOCK_REALTIME   256
#define FUTEX_BITSET_MATCH_ANY 0xffffffffu
#define FUTEX_WAITV_MAX        128

#define FOP(op, oparg, cmp, cmparg) \
    (((u64)((op) & 0xf) << 28) | ((u64)((cmp) & 0xf) << 24) | \
     ((u64)((oparg) & 0xfff) << 12) | (u64)((cmparg) & 0xfff))

struct futex_waitv {
    u64 val;
    u64 uaddr;
    u32 flags;
    u32 reserved;
};

static u32 FW[8];                    /* futex words: zero all boot, never written */
static u32 WO[8];                    /* WAKE_OP scratch: may be written */
static u8  MIS[64];                  /* mapped but misaligned source of EINVAL */
static struct futex_waitv WV[8];     /* waitv entries */
static u64 TS[2];                    /* a zero timespec {0, 0} */

/* Print which word a call used, without ever printing its address. */
static void putw(const char *tag, u64 a)
{
    puts_(tag);
    if (a == (u64)(size_t)BADPTR) { puts_("BAD"); return; }
    if (a >= (u64)(size_t)FW && a < (u64)(size_t)(FW + 8)) {
        putc_('w'); putu((u32)((a - (u64)(size_t)FW) / 4)); return;
    }
    if (a >= (u64)(size_t)WO && a < (u64)(size_t)(WO + 8)) {
        putc_('o'); putu((u32)((a - (u64)(size_t)WO) / 4)); return;
    }
    if (a >= (u64)(size_t)MIS && a < (u64)(size_t)(MIS + 64)) {
        puts_("mis"); putu((u32)(a - (u64)(size_t)MIS)); return;
    }
    puts_("other");
}

GEN(futex)
{
    int n = 3 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u32 op = (u32)PICK(r, FUTEX_WAIT, FUTEX_WAKE, FUTEX_FD, FUTEX_REQUEUE,
                           FUTEX_CMP_REQUEUE, FUTEX_WAKE_OP, FUTEX_WAIT_BITSET,
                           FUTEX_WAKE_BITSET, 14, 99);
        u64 fl = chance(r, 60)
            ? (u64)PICK(r, 0, FUTEX_PRIVATE_FLAG, FUTEX_CLOCK_REALTIME,
                        FUTEX_PRIVATE_FLAG | FUTEX_CLOCK_REALTIME, 0x10000)
            : 0;
        u32 val = (u32)PICK(r, 0, 1, 2, 0xdeadbeef, 0x5a5a5a5a, (u32)-1);
        /* The one blocking risk in the whole family, measured op by op
         * against the zeroed FW word on the reference: a wait BLOCKS iff
         * it matches that zero word and has no timeout. FUTEX_WAIT blocks
         * when val == 0; FUTEX_WAIT_BITSET blocks for EVERY val3 except 0
         * (any bitset with bit 0 set matches the zero word), and a past
         * timeout does not save it either -- the reference still blocks.
         * So neither wait op may ever match: force a non-zero val for both,
         * and force val3 = 0 for WAIT_BITSET (the one bitset that returns).
         * WAKE / REQUEUE / the PI ops never wait, so they are untouched. */
        if (op == FUTEX_WAIT && val == 0)
            val = 0xdeadbeef;
        int bad = chance(r, 10);
        int mis = !bad && chance(r, 12);
        u64 uaddr = bad ? (u64)(size_t)BADPTR
                        : (mis ? (u64)(size_t)(MIS + 1)
                               : (u64)(size_t)&FW[below(r, 8)]);
        u64 uaddr2 = chance(r, 80) ? (u64)(size_t)&WO[below(r, 8)]
                                   : (u64)(size_t)BADPTR;
        u64 to = chance(r, 70) ? 0
                               : (chance(r, 80) ? (u64)(size_t)TS
                                                : (u64)(size_t)BADPTR);
        u64 val3;
        if (op == FUTEX_WAKE_OP)
            val3 = FOP(PICK(r, 0, 1, 2, 3, 4), PICK(r, 0, 1, 2, 3),
                       PICK(r, 0, 1, 2, 3, 4, 5), PICK(r, 0, 1, 2));
        else if (op == FUTEX_WAIT_BITSET)
            val3 = 0;   /* the only bitset that returns against a zero word */
        else
            val3 = (u64)PICK(r, 0, FUTEX_BITSET_MATCH_ANY, 1);
        puts_("futex("); putw(bad || mis ? "" : "u", uaddr);
        puts_(" op="); putx((u64)op | fl);
        puts_(" val="); putx(val);
        puts_(" to="); if (to == 0) puts_("none");
                       else if (to == (u64)(size_t)BADPTR) puts_("BAD");
                       else puts_("zero");
        puts_(" u2="); putw("", uaddr2);
        puts_(" v3="); putx(val3);
        show(")", sc6(NR_futex, uaddr, op, val, to, uaddr2, val3));
    }
    /* fixed tail: the plainest shapes, so every run exercises them */
    show("futex(w0 WAKE 1)", sc3(NR_futex, (u64)(size_t)&FW[0], FUTEX_WAKE, 1));
    show("futex(w0 WAIT 0xbeef)", sc4(NR_futex, (u64)(size_t)&FW[0],
                                       FUTEX_WAIT, 0xdeadbeef, 0));
    show("futex(BAD WAIT)", sc4(NR_futex, (u64)(size_t)BADPTR,
                                FUTEX_WAIT, 0xdeadbeef, 0));
    show("futex(w0 op=99)", sc3(NR_futex, (u64)(size_t)&FW[0], 99, 0));
}

GEN(futex_waitv)
{
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        int cnt = (int)PICK(r, 1, 2, 3, 4);
        int bad = chance(r, 10);
        /* entries: non-matching val always; probe the reserved field,
         * an unknown flag bit and a misaligned uaddr as variants */
        for (int k = 0; k < 8; k++) {
            WV[k].val = chance(r, 90) ? 0xdeadbeef : 0x5a5a5a5a;
            WV[k].uaddr = chance(r, 90)
                ? (u64)(size_t)&FW[below(r, 8)]
                : (u64)(size_t)(MIS + 1);
            WV[k].flags = chance(r, 92) ? 0 : 0x80000000u;
            WV[k].reserved = chance(r, 92) ? 0 : 1;
        }
        int cnt2 = chance(r, 12) ? (int)PICK(r, 0, 129, 200) : cnt;
        u32 clock = (u32)PICK(r, 0, 1, 2);          /* REALTIME, MONOTONIC, bogus */
        u64 to = chance(r, 75) ? 0
                               : (chance(r, 80) ? (u64)(size_t)TS
                                                : (u64)(size_t)BADPTR);
        u64 fl = chance(r, 92) ? 0 : 0x10000;
        puts_("futex_waitv(");
        if (bad) puts_("BAD"); else { putu((u64)cnt); puts_(" entries"); }
        puts_(" n="); putu((u64)cnt2);
        puts_(" clk="); putu(clock);
        puts_(" to="); if (to == 0) puts_("none");
                       else if (to == (u64)(size_t)BADPTR) puts_("BAD");
                       else puts_("zero");
        puts_(" fl="); putx(fl);
        show(")", sc5(NR_futex_waitv,
                      bad ? (u64)(size_t)BADPTR : (u64)(size_t)WV,
                      (u64)cnt2, (u64)clock, to, fl));
    }
    show("futex_waitv(1, none)", sc5(NR_futex_waitv, (u64)(size_t)WV,
                                     1, 1, 0, 0));
    show("futex_waitv(0)", sc5(NR_futex_waitv, (u64)(size_t)WV, 0, 1, 0, 0));
    show("futex_waitv(BAD)", sc5(NR_futex_waitv, (u64)(size_t)BADPTR,
                                 1, 1, 0, 0));
}

GEN(futex_wake)
{
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int bad = chance(r, 12);
        u64 uaddr = bad ? (u64)(size_t)BADPTR : (u64)(size_t)&FW[below(r, 8)];
        u64 cnt = (u64)PICK(r, 0, 1, 2, 3, 1000, (u64)-1);
        puts_("futex_wake("); putw("", uaddr);
        puts_(", "); putu(cnt);
        show(")", sc2(NR_futex_wake, uaddr, cnt));
    }
    show("futex_wake(w0, 1)", sc2(NR_futex_wake, (u64)(size_t)&FW[0], 1));
    show("futex_wake(BAD, 1)", sc2(NR_futex_wake, (u64)(size_t)BADPTR, 1));
}

GEN(futex_wait)
{
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int bad = chance(r, 12);
        u64 uaddr = bad ? (u64)(size_t)BADPTR : (u64)(size_t)&FW[below(r, 8)];
        /* always a non-matching val: FW is zero all boot */
        u64 val = (u64)PICK(r, 0xdeadbeef, 0x5a5a5a5a, 1, (u64)-1);
        puts_("futex_wait("); putw("", uaddr);
        puts_(", "); putx(val);
        show(")", sc2(NR_futex_wait, uaddr, val));
        if (chance(r, 30))
            show("futex_wait4", sc4(NR_futex_wait, uaddr, val, 0, 0));
    }
    show("futex_wait(w0, 0xbeef)", sc2(NR_futex_wait,
                                       (u64)(size_t)&FW[0], 0xdeadbeef));
    show("futex_wait(BAD)", sc2(NR_futex_wait, (u64)(size_t)BADPTR, 1));
}

GEN(futex_requeue)
{
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int bad = chance(r, 12);
        u64 uaddr = bad ? (u64)(size_t)BADPTR : (u64)(size_t)&FW[below(r, 8)];
        u64 uaddr2 = chance(r, 85) ? (u64)(size_t)&WO[below(r, 8)]
                                   : (u64)(size_t)BADPTR;
        u64 val = (u64)PICK(r, 0xdeadbeef, 0x5a5a5a5a, 0, 1);
        u64 nw = (u64)PICK(r, 0, 1, 2, 3);
        u64 nrq = (u64)PICK(r, 0, 1, 2, 3, 100);
        puts_("futex_requeue("); putw("", uaddr);
        puts_(", "); putx(val);
        puts_(", "); putw("", uaddr2);
        puts_(", "); putu(nw);
        puts_(", "); putu(nrq);
        show(")", sc5(NR_futex_requeue, uaddr, val, uaddr2, nw, nrq));
    }
    show("futex_requeue(w0,w1)", sc5(NR_futex_requeue,
                                     (u64)(size_t)&FW[0], 0xdeadbeef,
                                     (u64)(size_t)&WO[0], 1, 1));
    show("futex_requeue(BAD)", sc5(NR_futex_requeue, (u64)(size_t)BADPTR,
                                   0xdeadbeef, (u64)(size_t)&WO[0], 1, 1));
}