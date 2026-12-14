/* AIO and io_uring: io_setup, io_destroy, io_getevents, io_submit, io_cancel,
 * io_pgetevents, io_uring_setup, io_uring_enter, io_uring_register
 * (206, 207, 208, 209, 210, 333, 425, 426, 427).
 *
 * io_setup creates an aio context; io_getevents uses a zeroed timespec so it returns at
 * once; io_submit/io_cancel use a zeroed iocb (which fails with EINVAL, deterministically);
 * io_destroy tears the context down.  io_uring_setup creates a ring, io_uring_enter and
 * io_uring_register are exercised with zero arguments.  The fixture tree (/fixture,
 * /scratch, /tmp) is not touched. */
#define UR_IOCB_SIZE 64
#define UR_PARAMS_SIZE 120

/* x86-64 numbers (ref/syscall_64.tbl). */
#define UR_NR_io_setup 206
#define UR_NR_io_destroy 207
#define UR_NR_io_getevents 208
#define UR_NR_io_submit 209
#define UR_NR_io_cancel 210
#define UR_NR_io_pgetevents 333
#define UR_NR_io_uring_setup 425
#define UR_NR_io_uring_enter 426
#define UR_NR_io_uring_register 427

GEN(io_setup) {
    static u32 ctx;
    show("io_setup", sc2(UR_NR_io_setup, 8, (i64)&ctx));
    puts_("  ctx ok = "); putd(ctx != 0); putc_('\n');
    show("io_destroy", sc1(UR_NR_io_destroy, ctx));
    show("io_setup bad", sc2(UR_NR_io_setup, 0, (i64)&ctx));
}

GEN(io_destroy) {
    static u32 ctx;
    sc2(UR_NR_io_setup, 8, (i64)&ctx);
    show("io_destroy", sc1(UR_NR_io_destroy, ctx));
    show("io_destroy again", sc1(UR_NR_io_destroy, ctx));
    show("io_destroy bad", sc1(UR_NR_io_destroy, 999999));
}

GEN(io_getevents) {
    static u32 ctx;
    sc2(UR_NR_io_setup, 8, (i64)&ctx);
    static u8 ev[64], ts[16];
    memset_(ev, 0, sizeof ev);
    memset_(ts, 0, 16);
    show("io_getevents", sc5(UR_NR_io_getevents, ctx, 0, 1, (i64)ev, (i64)ts));
    show("io_getevents bad", sc5(UR_NR_io_getevents, 999999, 0, 1, (i64)ev, (i64)ts));
    sc1(UR_NR_io_destroy, ctx);
}

GEN(io_submit) {
    static u32 ctx;
    sc2(UR_NR_io_setup, 8, (i64)&ctx);
    static u8 iocb[UR_IOCB_SIZE];
    memset_(iocb, 0, sizeof iocb);
    show("io_submit", sc3(UR_NR_io_submit, ctx, 1, (i64)iocb));
    show("io_submit bad", sc3(UR_NR_io_submit, 999999, 1, (i64)iocb));
    sc1(UR_NR_io_destroy, ctx);
}

GEN(io_cancel) {
    static u32 ctx;
    sc2(UR_NR_io_setup, 8, (i64)&ctx);
    static u8 iocb[UR_IOCB_SIZE], ev[64];
    memset_(iocb, 0, sizeof iocb);
    memset_(ev, 0, sizeof ev);
    show("io_cancel", sc3(UR_NR_io_cancel, ctx, (i64)iocb, (i64)ev));
    show("io_cancel bad", sc3(UR_NR_io_cancel, 999999, (i64)iocb, (i64)ev));
    sc1(UR_NR_io_destroy, ctx);
}

GEN(io_pgetevents) {
    static u32 ctx;
    sc2(UR_NR_io_setup, 8, (i64)&ctx);
    static u8 ev[64], ts[16], sig[8];
    memset_(ev, 0, sizeof ev);
    memset_(ts, 0, 16);
    memset_(sig, 0, 8);
    show("io_pgetevents", sc6(UR_NR_io_pgetevents, ctx, 0, 1, (i64)ev, (i64)ts, (i64)sig));
    show("io_pgetevents bad", sc6(UR_NR_io_pgetevents, 999999, 0, 1, (i64)ev, (i64)ts, (i64)sig));
    sc1(UR_NR_io_destroy, ctx);
}

GEN(io_uring_setup) {
    static u8 params[UR_PARAMS_SIZE];
    memset_(params, 0, sizeof params);
    i64 fd = sc2(UR_NR_io_uring_setup, 8, (i64)params);
    puts_("io_uring_setup = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("io_uring_setup bad", sc2(UR_NR_io_uring_setup, 0, (i64)params));
}

GEN(io_uring_enter) {
    static u8 params[UR_PARAMS_SIZE];
    memset_(params, 0, sizeof params);
    i64 fd = sc2(UR_NR_io_uring_setup, 8, (i64)params);
    if (fd >= 0) {
        show("io_uring_enter", sc6(UR_NR_io_uring_enter, fd, 0, 0, 0, 0, 0));
        show("io_uring_enter bad", sc6(UR_NR_io_uring_enter, 77, 0, 0, 0, 0, 0));
        sc1(NR_close, fd);
    }
}

GEN(io_uring_register) {
    static u8 params[UR_PARAMS_SIZE];
    memset_(params, 0, sizeof params);
    i64 fd = sc2(UR_NR_io_uring_setup, 8, (i64)params);
    if (fd >= 0) {
        show("io_uring_register", sc4(UR_NR_io_uring_register, fd, 0, 0, 0));
        show("io_uring_register bad", sc4(UR_NR_io_uring_register, 77, 0, 0, 0));
        sc1(NR_close, fd);
    }
}