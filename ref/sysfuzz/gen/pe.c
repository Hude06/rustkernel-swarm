/* poll, select and epoll: poll, ppoll, select, pselect6, epoll_create, epoll_create1,
 * epoll_ctl, epoll_wait, epoll_pwait, epoll_pwait2 (7, 271, 23, 270, 213, 291, 233,
 * 232, 281, 441).
 *
 * Every wait uses a zero timeout so it returns at once.  poll/select watch a pipe read
 * end with no data (returns 0).  epoll_create1 makes an epoll fd; epoll_ctl adds the
 * pipe read end; epoll_wait/pwait/pwait2 with timeout 0 return 0.  Addresses of the
 * fd_set/pollfd arrays are not printed.  The fixture tree (/fixture, /scratch, /tmp) is
 * not touched. */
#define PE_INPUT 1
#define PE_OUTPUT 4
#define PE_EPOLL_CLOEXEC 0x80000
#define PE_ADD 1
#define PE_CTL 3

/* x86-64 numbers (ref/syscall_64.tbl). */
#define PE_NR_poll 7
#define PE_NR_ppoll 271
#define PE_NR_select 23
#define PE_NR_pselect6 270
#define PE_NR_epoll_create 213
#define PE_NR_epoll_create1 291
#define PE_NR_epoll_ctl 233
#define PE_NR_epoll_wait 232
#define PE_NR_epoll_pwait 281
#define PE_NR_epoll_pwait2 441

struct pe_pollfd { i32 fd; short events; short revents; };
static u8 pe_cev[16];

static i64 pe_pipe(void) {
    static i64 p[2];
    sc2(22, p, 0);
    sc3(NR_write, p[1], "x", 1);
    return p[0];
}

GEN(poll) {
    i64 pr = pe_pipe();
    static struct pe_pollfd pfd[1];
    pfd[0].fd = pr; pfd[0].events = PE_INPUT; pfd[0].revents = 0;
    show("poll 0", sc3(PE_NR_poll, pfd, 1, 0));
    show("poll bad fd", sc3(PE_NR_poll, pfd, 1, 0));
    pfd[0].fd = 99;
    show("poll 99", sc3(PE_NR_poll, pfd, 1, 0));
    sc1(NR_close, pr);
}

GEN(ppoll) {
    i64 pr = pe_pipe();
    static struct pe_pollfd pfd[1];
    pfd[0].fd = pr; pfd[0].events = PE_INPUT; pfd[0].revents = 0;
    static u64 ts[2];
    memset_(ts, 0, 16);
    show("ppoll 0", sc4(PE_NR_ppoll, pfd, 1, ts, 0));
    show("ppoll bad", sc4(PE_NR_ppoll, pfd, 1, ts, 0));
    sc1(NR_close, pr);
}

GEN(select) {
    static u8 inf[64], outf[64], exc[64];
    static u64 tv[2];
    memset_(inf, 0, sizeof inf);
    memset_(outf, 0, sizeof outf);
    memset_(exc, 0, sizeof exc);
    memset_(tv, 0, 16);
    show("select empty", sc5(PE_NR_select, 0, inf, outf, exc, (i64)tv));
    show("select bad nfds", sc5(PE_NR_select, 99, inf, outf, exc, (i64)tv));
}

GEN(pselect6) {
    static u8 inf[64], outf[64], exc[64];
    static u64 ts[2], sig[2];
    memset_(inf, 0, sizeof inf);
    memset_(outf, 0, sizeof outf);
    memset_(exc, 0, sizeof exc);
    memset_(ts, 0, 16);
    memset_(sig, 0, 16);
    show("pselect6 empty", sc6(PE_NR_pselect6, 0, (i64)inf, (i64)outf, (i64)exc, (i64)ts, (i64)sig));
    show("pselect6 bad", sc6(PE_NR_pselect6, 99, (i64)inf, (i64)outf, (i64)exc, (i64)ts, (i64)sig));
}

GEN(epoll_create) {
    i64 fd = sc1(PE_NR_epoll_create, 16);
    puts_("epoll_create = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("epoll_create bad", sc1(PE_NR_epoll_create, 0));
}

GEN(epoll_create1) {
    i64 fd = sc1(PE_NR_epoll_create1, PE_EPOLL_CLOEXEC);
    puts_("epoll_create1 = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("epoll_create1 bad flag", sc1(PE_NR_epoll_create1, 0x100));
}

GEN(epoll_ctl) {
    i64 ep = sc1(PE_NR_epoll_create1, 0);
    i64 pr = pe_pipe();
    puts_("ep = "); putd(ep); putc_('\n');
    if (ep >= 0) {
        show("ctl ADD", sc4(PE_NR_epoll_ctl, ep, PE_ADD, pr, (i64)pe_cev));
        show("ctl MOD", sc4(PE_NR_epoll_ctl, ep, PE_CTL, pr, (i64)pe_cev));
        show("ctl DEL", sc4(PE_NR_epoll_ctl, ep, 2, pr, (i64)pe_cev));
        show("ctl bad op", sc4(PE_NR_epoll_ctl, ep, 9, pr, (i64)pe_cev));
        sc1(NR_close, ep);
    }
    sc1(NR_close, pr);
}

GEN(epoll_wait) {
    i64 ep = sc1(PE_NR_epoll_create1, 0);
    i64 pr = pe_pipe();
    if (ep >= 0) {
        sc4(PE_NR_epoll_ctl, ep, PE_ADD, pr, (i64)pe_cev);
        static u8 ev[64];
        show("epoll_wait 0", sc4(PE_NR_epoll_wait, ep, ev, 4, 0));
        show("epoll_wait bad", sc4(PE_NR_epoll_wait, 99, ev, 4, 0));
        sc1(NR_close, ep);
    }
    sc1(NR_close, pr);
}

GEN(epoll_pwait) {
    i64 ep = sc1(PE_NR_epoll_create1, 0);
    i64 pr = pe_pipe();
    if (ep >= 0) {
        sc4(PE_NR_epoll_ctl, ep, PE_ADD, pr, (i64)pe_cev);
        static u8 ev[64], sig[8];
        memset_(sig, 0, 8);
        show("epoll_pwait 0", sc6(PE_NR_epoll_pwait, ep, (i64)ev, 4, 0, (i64)sig, 8));
        show("epoll_pwait bad", sc6(PE_NR_epoll_pwait, 99, (i64)ev, 4, 0, (i64)sig, 8));
        sc1(NR_close, ep);
    }
    sc1(NR_close, pr);
}

GEN(epoll_pwait2) {
    i64 ep = sc1(PE_NR_epoll_create1, 0);
    i64 pr = pe_pipe();
    if (ep >= 0) {
        sc4(PE_NR_epoll_ctl, ep, PE_ADD, pr, (i64)pe_cev);
        static u8 ev[64], ts[16];
        memset_(ts, 0, 16);
        show("epoll_pwait2 0", sc5(PE_NR_epoll_pwait2, ep, ev, 4, ts, 0));
        show("epoll_pwait2 bad", sc5(PE_NR_epoll_pwait2, 99, ev, 4, ts, 0));
        sc1(NR_close, ep);
    }
    sc1(NR_close, pr);
}