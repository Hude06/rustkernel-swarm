/* eventfd, signalfd, timerfd, inotify, fanotify: eventfd, eventfd2, signalfd,
 * signalfd4, timerfd_create, timerfd_settime, timerfd_gettime, inotify_init,
 * inotify_init1, inotify_add_watch, inotify_rm_watch, fanotify_init, fanotify_mark
 * (284, 290, 282, 289, 283, 286, 287, 253, 294, 254, 255, 300, 301).
 *
 * Each fd is created, exercised and closed within one generator.  eventfd is read back
 * as 8 zero bytes; timerfd_settime/gettime use a zeroed itspec; inotify watches
 * /fixture and removes the watch; fanotify runs as root so fanotify_init succeeds.
 * The fixture tree (/fixture, /scratch, /tmp) is not otherwise modified. */
#define EV_IN 1
#define EV_OUT 2
#define EV_CLOEXEC 0x80000
#define EV_NONBLOCK 0x800
#define EV_TFD_MONOTONIC 1
#define EV_TIMER_ABSTIME 1
#define EV_IN_MOVED 8
#define EV_IN_CREATE 256
#define EV_FAN_CLOEXEC 0x80000
#define EV_FAN_MARK_ADD 1
#define EV_FAN_MARK_ON 2
#define EV_FAN_CREATE 256

/* x86-64 numbers (ref/syscall_64.tbl). */
#define EV_NR_eventfd 284
#define EV_NR_eventfd2 290
#define EV_NR_signalfd 282
#define EV_NR_signalfd4 289
#define EV_NR_timerfd_create 283
#define EV_NR_timerfd_settime 286
#define EV_NR_timerfd_gettime 287
#define EV_NR_inotify_init 253
#define EV_NR_inotify_init1 294
#define EV_NR_inotify_add_watch 254
#define EV_NR_inotify_rm_watch 255
#define EV_NR_fanotify_init 300
#define EV_NR_fanotify_mark 301

GEN(eventfd) {
    i64 fd = sc2(EV_NR_eventfd, 0, 0);
    puts_("eventfd = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("write 1", sc3(NR_write, fd, "abcdefgh", 8));
        static u8 b[8];
        show("read", sc3(NR_read, fd, b, 8));
        sc1(NR_close, fd);
    }
    show("eventfd2", sc2(EV_NR_eventfd2, 1, EV_CLOEXEC));
    i64 fd2 = sc2(EV_NR_eventfd2, 0, EV_NONBLOCK);
    puts_("eventfd2 nb = "); putd(fd2); putc_('\n');
    if (fd2 >= 0) sc1(NR_close, fd2);
    show("eventfd2 bad flag", sc2(EV_NR_eventfd2, 0, 0x100));
}

GEN(eventfd2) {
    i64 fd = sc2(EV_NR_eventfd2, 0, EV_CLOEXEC | EV_OUT);
    puts_("eventfd2 = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("write 1", sc3(NR_write, fd, "abcdefgh", 8));
        static u8 b[8];
        show("read", sc3(NR_read, fd, b, 8));
        sc1(NR_close, fd);
    }
    show("eventfd2 sem", sc2(EV_NR_eventfd2, 0, 0x1000));
}

GEN(signalfd) {
    static u8 mask[8];
    memset_(mask, 0, 8);
    mask[0] = 1;
    i64 fd = sc3(EV_NR_signalfd, -100, mask, 8);
    puts_("signalfd = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("signalfd4", sc4(EV_NR_signalfd4, -100, mask, 8, EV_CLOEXEC));
    i64 fd2 = sc4(EV_NR_signalfd4, -100, mask, 8, 0);
    puts_("signalfd4 nb = "); putd(fd2); putc_('\n');
    if (fd2 >= 0) sc1(NR_close, fd2);
}

GEN(signalfd4) {
    static u8 mask[8];
    memset_(mask, 0, 8);
    mask[0] = 1 << 9;
    i64 fd = sc4(EV_NR_signalfd4, -100, mask, 8, EV_NONBLOCK);
    puts_("signalfd4 = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("signalfd4 bad", sc4(EV_NR_signalfd4, -100, mask, 4, 0));
}

GEN(timerfd_create) {
    i64 fd = sc2(EV_NR_timerfd_create, EV_TFD_MONOTONIC, 0);
    puts_("timerfd = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("timerfd cloexec", sc2(EV_NR_timerfd_create, EV_TFD_MONOTONIC, EV_CLOEXEC));
    i64 fd2 = sc2(EV_NR_timerfd_create, EV_TFD_MONOTONIC, EV_CLOEXEC);
    if (fd2 >= 0) sc1(NR_close, fd2);
    show("timerfd bad clock", sc2(EV_NR_timerfd_create, 99, 0));
}

GEN(timerfd_settime) {
    i64 fd = sc2(EV_NR_timerfd_create, EV_TFD_MONOTONIC, 0);
    puts_("timerfd = "); putd(fd); putc_('\n');
    static u8 spec[16], old[16];
    memset_(spec, 0, 16);
    memset_(old, 0, 16);
    if (fd >= 0) {
        show("settime", sc4(EV_NR_timerfd_settime, fd, 0, spec, old));
        show("gettime", sc2(EV_NR_timerfd_gettime, fd, spec));
        sc1(NR_close, fd);
    }
    show("settime bad fd", sc4(EV_NR_timerfd_settime, 77, 0, spec, old));
}

GEN(timerfd_gettime) {
    i64 fd = sc2(EV_NR_timerfd_create, EV_TFD_MONOTONIC, 0);
    static u8 spec[16];
    memset_(spec, 0, 16);
    if (fd >= 0) {
        show("gettime", sc2(EV_NR_timerfd_gettime, fd, spec));
        sc1(NR_close, fd);
    }
    show("gettime bad fd", sc2(EV_NR_timerfd_gettime, 77, spec));
}

GEN(inotify_init) {
    i64 fd = sc0(EV_NR_inotify_init);
    puts_("inotify = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("inotify_init1", sc1(EV_NR_inotify_init1, EV_CLOEXEC));
    i64 fd2 = sc1(EV_NR_inotify_init1, 0);
    puts_("inotify1 = "); putd(fd2); putc_('\n');
    if (fd2 >= 0) sc1(NR_close, fd2);
}

GEN(inotify_init1) {
    i64 fd = sc1(EV_NR_inotify_init1, EV_NONBLOCK);
    puts_("inotify1 = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("inotify_init1 bad", sc1(EV_NR_inotify_init1, 0x100));
}

GEN(inotify_add_watch) {
    i64 fd = sc0(EV_NR_inotify_init);
    if (fd >= 0) {
        i64 wd = sc3(EV_NR_inotify_add_watch, fd, "/fixture", EV_IN_MOVED | EV_IN_CREATE);
        puts_("wd = "); putd(wd); putc_('\n');
        if (wd >= 0) show("rm_watch", sc2(EV_NR_inotify_rm_watch, fd, wd));
        show("rm again", sc2(EV_NR_inotify_rm_watch, fd, wd));
        sc1(NR_close, fd);
    }
    show("add_watch bad", sc3(EV_NR_inotify_add_watch, 77, "/fixture", EV_IN));
}

GEN(inotify_rm_watch) {
    i64 fd = sc0(EV_NR_inotify_init);
    if (fd >= 0) {
        i64 wd = sc3(EV_NR_inotify_add_watch, fd, "/fixture", EV_IN);
        if (wd >= 0) show("rm_watch", sc2(EV_NR_inotify_rm_watch, fd, wd));
        sc1(NR_close, fd);
    }
    show("rm_watch bad", sc2(EV_NR_inotify_rm_watch, 77, 1));
}

GEN(fanotify_init) {
    i64 fd = sc2(EV_NR_fanotify_init, EV_FAN_CLOEXEC, EV_FAN_CREATE);
    puts_("fanotify = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("mark", sc5(EV_NR_fanotify_mark, fd, EV_FAN_MARK_ADD | EV_FAN_MARK_ON, EV_FAN_CREATE, -100, "/fixture"));
        sc1(NR_close, fd);
    }
    show("fanotify bad flag", sc2(EV_NR_fanotify_init, 0x100, 0));
}

GEN(fanotify_mark) {
    i64 fd = sc2(EV_NR_fanotify_init, 0, EV_FAN_CREATE);
    if (fd >= 0) {
        show("mark", sc5(EV_NR_fanotify_mark, fd, EV_FAN_MARK_ADD, EV_FAN_CREATE, -100, "/fixture"));
        show("mark bad", sc5(EV_NR_fanotify_mark, 77, EV_FAN_MARK_ADD, EV_FAN_CREATE, -100, "/fixture"));
        sc1(NR_close, fd);
    }
}