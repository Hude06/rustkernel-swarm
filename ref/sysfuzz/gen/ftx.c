/* Futexes and threads: futex, set_tid_address, set_robust_list, get_robust_list,
 * rseq, futex_waitv (202, 218, 273, 274, 334, 449).
 *
 * futex is exercised with FUTEX_WAKE on an unused word (returns 0) and FUTEX_WAIT on a
 * word whose value does not match (returns -EAGAIN), so nothing blocks.  set_tid_address
 * returns the pid; set/get_robust_list round-trip a zeroed list; rseq registers a zeroed
 * area; futex_waitv uses a zero timeout.  The fixture tree (/fixture, /scratch, /tmp) is
 * not touched. */
#define FX_PRIVATE 128
#define FX_WAKE 1
#define FX_WAIT 9
#define FX_COMPARE_REQUEUE 12

/* x86-64 numbers (ref/syscall_64.tbl). */
#define FX_NR_futex 202
#define FX_NR_set_tid_address 218
#define FX_NR_set_robust_list 273
#define FX_NR_get_robust_list 274
#define FX_NR_rseq 334
#define FX_NR_futex_waitv 449

static u32 fx_word;

GEN(futex) {
    fx_word = 0;
    show("futex WAKE none", sc4(FX_NR_futex, &fx_word, FX_WAKE, 0, 0));
    fx_word = 5;
    show("futex WAIT mismatch", sc5(FX_NR_futex, &fx_word, FX_WAIT | FX_PRIVATE, 6, 0, 0));
    fx_word = 6;
    show("futex WAIT match", sc5(FX_NR_futex, &fx_word, FX_WAIT | FX_PRIVATE, 5, 0, 0));
    show("futex WAKE", sc4(FX_NR_futex, &fx_word, FX_WAKE, 1, 0));
    show("futex bad op", sc4(FX_NR_futex, &fx_word, 99, 0, 0));
    show("futex bad addr", sc4(FX_NR_futex, (void *)77, FX_WAKE, 0, 0));
}

GEN(set_tid_address) {
    static u32 tid;
    tid = 0;
    i64 rr = sc1(FX_NR_set_tid_address, &tid);
    puts_("set_tid_address = "); putd(rr); putc_('\n');
    show("set_tid_address again", sc1(FX_NR_set_tid_address, &tid));
    show("set_tid_address bad", sc1(FX_NR_set_tid_address, (void *)77));
}

GEN(set_robust_list) {
    static u8 list[32];
    memset_(list, 0, sizeof list);
    show("set_robust_list", sc2(FX_NR_set_robust_list, list, 16));
    show("set_robust_list bad len", sc2(FX_NR_set_robust_list, list, 3));
    show("set_robust_list bad addr", sc2(FX_NR_set_robust_list, (void *)77, 16));
}

GEN(get_robust_list) {
    static u8 list[32], *head;
    memset_(list, 0, sizeof list);
    sc2(FX_NR_set_robust_list, list, 16);
    static u64 len;
    show("get_robust_list", sc3(FX_NR_get_robust_list, 0, (i64)&head, (i64)&len));
    puts_("  len="); putu(len); putc_('\n');
    show("get_robust_list bad", sc3(FX_NR_get_robust_list, 999999, (i64)&head, (i64)&len));
}

GEN(rseq) {
    static u8 area[256];
    memset_(area, 0, sizeof area);
    show("rseq register", sc4(FX_NR_rseq, area, sizeof area, 1, 0));
    show("rseq again", sc4(FX_NR_rseq, area, sizeof area, 1, 0));
    show("rseq bad size", sc4(FX_NR_rseq, area, 4, 1, 0));
    show("rseq bad addr", sc4(FX_NR_rseq, (void *)77, sizeof area, 1, 0));
}

struct fx_wv { u64 addr; i32 op; u32 flags; u64 val; };

GEN(futex_waitv) {
    static struct fx_wv wv[2];
    memset_(wv, 0, sizeof wv);
    wv[0].addr = (u64)(void *)&fx_word;
    wv[0].op = FX_WAIT;
    wv[0].val = 99;
    fx_word = 0;
    show("futex_waitv timeout0", sc4(FX_NR_futex_waitv, wv, 2, 0, 0));
    show("futex_waitv bad", sc4(FX_NR_futex_waitv, (struct fx_wv *)77, 2, 0, 0));
}