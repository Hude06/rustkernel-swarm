/* pidfds and POSIX message queues: pidfd_open, pidfd_send_signal, pidfd_getfd,
 * mq_open, mq_timedsend, mq_timedreceive, mq_notify, mq_getsetattr, mq_unlink
 * (434, 424, 438, 240, 242, 243, 244, 245, 241).
 *
 * pidfd_open opens a fd for the process itself; pidfd_send_signal sends signal 0 (an
 * error check only); pidfd_getfd duplicates a fd.  mq_open creates a queue under
 * /mqueue (the mqueuefs mount point the fixture provides); send/receive round-trip a
 * short message with a zero timeout; mq_notify and mq_getsetattr are exercised with a
 * zeroed sigevent.  The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define MQ_O_CLOEXEC 0x80000
#define MQ_O_NONBLOCK 0x800

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MQ_NR_pidfd_open 434
#define MQ_NR_pidfd_send_signal 424
#define MQ_NR_pidfd_getfd 438
#define MQ_NR_mq_open 240
#define MQ_NR_mq_timedsend 242
#define MQ_NR_mq_timedreceive 243
#define MQ_NR_mq_notify 244
#define MQ_NR_mq_getsetattr 245
#define MQ_NR_mq_unlink 241

GEN(pidfd_open) {
    i64 pid = sc0(NR_getpid);
    i64 fd = sc2(MQ_NR_pidfd_open, pid, 0);
    puts_("pidfd_open = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("pidfd_open bad pid", sc2(MQ_NR_pidfd_open, 999999, 0));
    show("pidfd_open bad flag", sc2(MQ_NR_pidfd_open, pid, 0x100));
}

GEN(pidfd_send_signal) {
    i64 pid = sc0(NR_getpid);
    i64 fd = sc2(MQ_NR_pidfd_open, pid, 0);
    puts_("pidfd = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("send signal 0", sc4(MQ_NR_pidfd_send_signal, fd, 0, 0, 0));
        show("send bad sig", sc4(MQ_NR_pidfd_send_signal, fd, 64, 0, 0));
        sc1(NR_close, fd);
    }
    show("send on non-pidfd", sc4(MQ_NR_pidfd_send_signal, 77, 0, 0, 0));
}

GEN(pidfd_getfd) {
    i64 pid = sc0(NR_getpid);
    i64 fd = sc2(MQ_NR_pidfd_open, pid, 0);
    puts_("pidfd = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("getfd 1", sc3(MQ_NR_pidfd_getfd, fd, 1, 0));
        show("getfd bad", sc3(MQ_NR_pidfd_getfd, fd, 99, 0));
        sc1(NR_close, fd);
    }
    show("getfd on non-pidfd", sc3(MQ_NR_pidfd_getfd, 77, 1, 0));
}

GEN(mq_open) {
    i64 fd = sc3(MQ_NR_mq_open, "/qtest", MQ_O_CLOEXEC, 0644);
    puts_("mq_open = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("mq_open again", sc3(MQ_NR_mq_open, "/qtest", MQ_O_CLOEXEC, 0644));
    show("mq_open bad name", sc3(MQ_NR_mq_open, "noSLASH", MQ_O_CLOEXEC, 0644));
    show("mq_open unlink", sc1(MQ_NR_mq_unlink, "/qtest"));
}

GEN(mq_timedsend) {
    i64 fd = sc3(MQ_NR_mq_open, "/qsend", MQ_O_CLOEXEC | MQ_O_NONBLOCK, 0644);
    puts_("mq_open = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("timedsend", sc5(MQ_NR_mq_timedsend, fd, "hi", 2, 1, 0));
        static u8 buf[16];
        show("timedreceive", sc5(MQ_NR_mq_timedreceive, fd, buf, sizeof buf, 0, 0));
        puts_("  bytes=");
        for (int i = 0; i < 2; i++) putu(buf[i]);
        putc_('\n');
        sc1(NR_close, fd);
    }
    sc1(MQ_NR_mq_unlink, "/qsend");
    show("timedsend bad fd", sc5(MQ_NR_mq_timedsend, 77, "x", 1, 0, 0));
}

GEN(mq_timedreceive) {
    i64 fd = sc3(MQ_NR_mq_open, "/qrecv", MQ_O_CLOEXEC | MQ_O_NONBLOCK, 0644);
    puts_("mq_open = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        static u8 buf[16];
        show("recv empty", sc5(MQ_NR_mq_timedreceive, fd, buf, sizeof buf, 0, 0));
        show("send", sc5(MQ_NR_mq_timedsend, fd, "ab", 2, 0, 0));
        show("recv", sc5(MQ_NR_mq_timedreceive, fd, buf, sizeof buf, 0, 0));
        puts_("  b0="); putu(buf[0]); putc_('\n');
        sc1(NR_close, fd);
    }
    sc1(MQ_NR_mq_unlink, "/qrecv");
}

GEN(mq_notify) {
    i64 fd = sc3(MQ_NR_mq_open, "/qnotify", MQ_O_CLOEXEC, 0644);
    puts_("mq_open = "); putd(fd); putc_('\n');
    static u8 se[64];
    memset_(se, 0, sizeof se);
    if (fd >= 0) {
        show("notify", sc2(MQ_NR_mq_notify, fd, se));
        show("notify again", sc2(MQ_NR_mq_notify, fd, se));
        sc1(NR_close, fd);
    }
    sc1(MQ_NR_mq_unlink, "/qnotify");
    show("notify bad fd", sc2(MQ_NR_mq_notify, 77, se));
}

GEN(mq_getsetattr) {
    i64 fd = sc3(MQ_NR_mq_open, "/qattr", MQ_O_CLOEXEC, 0644);
    puts_("mq_open = "); putd(fd); putc_('\n');
    static u8 attr[32];
    memset_(attr, 0, sizeof attr);
    if (fd >= 0) {
        show("getsetattr", sc3(MQ_NR_mq_getsetattr, fd, attr, 0));
        sc1(NR_close, fd);
    }
    sc1(MQ_NR_mq_unlink, "/qattr");
    show("getsetattr bad fd", sc3(MQ_NR_mq_getsetattr, 77, attr, 0));
}

GEN(mq_unlink) {
    sc3(MQ_NR_mq_open, "/qunl", MQ_O_CLOEXEC, 0644);
    show("unlink", sc1(MQ_NR_mq_unlink, "/qunl"));
    show("unlink again", sc1(MQ_NR_mq_unlink, "/qunl"));
    show("unlink bad", sc1(MQ_NR_mq_unlink, "x"));
}