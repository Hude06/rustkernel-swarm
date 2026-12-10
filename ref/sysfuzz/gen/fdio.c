/* The fd I/O syscalls: pread64, pwrite64, readv, writev, preadv, pwritev, preadv2, pwritev2,
 * fcntl, flock, fsync, fdatasync, sync, syncfs, sendfile, copy_file_range, close_range, pipe.
 *
 * Reads come from the read-only fixture (/fixture/a.txt is 85 bytes, /fixture/b.bin 256,
 * /fixture/empty 0) so no case can change what a later case reads.  Writes go to /scratch/fdw,
 * which fd_setup() recreates empty for every case and fd_teardown() removes, so no case sees
 * another's bytes.  The descriptor table starts empty above 2 and every case closes what it
 * opened, so the same sequence of calls always gets the same fd numbers; those numbers are
 * printed as they come back.  close_range() can close fd 1, which is where the runtime writes,
 * so fd_restore() opens /dev/console again and dups it over 0, 1 and 2 before the case goes on.
 * Never printed: addresses, times, inode numbers, device numbers. */
#ifndef AT_FDCWD
#define AT_FDCWD -100
#endif
#ifndef O_RDONLY
#define O_RDONLY 0
#define O_WRONLY 1
#define O_RDWR 2
#endif
#ifndef O_CREAT
#define O_CREAT 0100
#define O_EXCL 0200
#define O_TRUNC 01000
#define O_APPEND 02000
#endif
#ifndef O_NONBLOCK
#define O_NONBLOCK 04000
#endif
#ifndef O_DIRECTORY
#define O_DIRECTORY 0200000
#endif
#ifndef O_CLOEXEC
#define O_CLOEXEC 02000000
#endif

/* x86-64 numbers (ref/syscall_64.tbl). */
#define FD_NR_pread64 17
#define FD_NR_pwrite64 18
#define FD_NR_readv 19
#define FD_NR_writev 20
#define FD_NR_pipe 22
#define FD_NR_sendfile 40
#define FD_NR_fcntl 72
#define FD_NR_flock 73
#define FD_NR_fsync 74
#define FD_NR_fdatasync 75
#define FD_NR_sync 162
#define FD_NR_pipe2 293
#define FD_NR_preadv 295
#define FD_NR_pwritev 296
#define FD_NR_syncfs 306
#define FD_NR_copy_file_range 326
#define FD_NR_preadv2 327
#define FD_NR_pwritev2 328
#define FD_NR_close_range 436
#define FD_NR_unlink 87
#define FD_NR_creat 85

/* fcntl(2) commands, the flock(2) operations and the record-lock fields
   (include/uapi/asm-generic/fcntl.h, include/uapi/asm-generic/unistd.h). */
#define FD_F_DUPFD 0
#define FD_F_GETFD 1
#define FD_F_SETFD 2
#define FD_F_GETFL 3
#define FD_F_SETFL 4
#define FD_F_GETLK 5
#define FD_F_SETLK 6
#define FD_F_SETLKW 7
#define FD_F_SETOWN 8
#define FD_F_GETOWN 9
#define FD_F_SETSIG 10
#define FD_F_GETSIG 11
#define FD_F_OFD_GETLK 36
#define FD_F_OFD_SETLK 37
#define FD_F_OFD_SETLKW 38
#define FD_F_SETLEASE 1024
#define FD_F_GETLEASE 1025
#define FD_F_NOTIFY 1026
#define FD_F_DUPFD_CLOEXEC 1030
#define FD_FD_CLOEXEC 1
#define FD_LOCK_SH 1
#define FD_LOCK_EX 2
#define FD_LOCK_NB 4
#define FD_LOCK_UN 8
#define FD_F_RDLCK 0
#define FD_F_WRLCK 1
#define FD_F_UNLCK 2

#define FD_W "/scratch/fdw"

/* struct iovec: void *base, size_t len. */
struct fd_iov { i64 base; i64 len; };

/* struct flock as x86-64 lays it out: short, short, padding, loff_t, loff_t, pid_t. */
struct fd_flock { short type; short whence; i64 start; i64 len; i32 pid; };

static char fd_buf[1024];   /* read destination and write source, filled by fd_setup */
static i64 fd_opened[64];
static int fd_nopened;

static i64 fd_badfd(rng_t *r) { return (i64)PICK(r, -1, 77, 1023, 1024, 0x7fffffff); }

/* One of n values held in xs, chosen with the seeded rng. */
static i64 fd_from(rng_t *r, const i64 *xs, int n) { return xs[below(r, (u64)n)]; }

static i64 fd_track(i64 fd) {
    if (fd >= 0 && fd_nopened < 64) fd_opened[fd_nopened++] = fd;
    return fd;
}

static void fd_closeall(void) {
    while (fd_nopened) sc1(NR_close, fd_opened[--fd_nopened]);
    fd_nopened = 0;
}

/* An empty, mode 0600 /scratch/fdw, and a known pattern in fd_buf so that what a case writes
   or reads back does not depend on what an earlier case left behind. */
static void fd_setup(void) {
    sc1(NR_umask, 022);
    sc1(FD_NR_unlink, FD_W);
    i64 fd = sc2(FD_NR_creat, FD_W, 0600);
    if (fd >= 0) sc1(NR_close, fd);
    for (int i = 0; i < (int)sizeof fd_buf; i++) fd_buf[i] = (char)('A' + i % 26);
}

static void fd_teardown(void) {
    sc1(FD_NR_unlink, FD_W);
    sc1(NR_umask, 022);
}

/* The size of a path, or a negative errno.  struct stat: st_size @48. */
static i64 fd_size(const char *p) {
    u8 st[144];
    memset_(st, 0, sizeof st);
    i64 r = sc4(NR_newfstatat, AT_FDCWD, p, st, 0);
    if (r) return r;
    return *(i64 *)(st + 48);
}

/* "label = result", plus the first bytes a read returned. */
static void fd_showret(const char *label, i64 got, const void *data, i64 n) {
    puts_(label); puts_(" = "); putret(got);
    if (n > 0) {
        puts_(" \"");
        puthex_bytes((const u8 *)data, n > 24 ? 24 : (size_t)n);
        if (n > 24) puts_("...");
        puts_("\"");
    }
    putc_('\n');
}

static void fd_showread(const char *label, i64 got) { fd_showret(label, got, fd_buf, got); }

/* Which of fds 3..9 are open: one character each, '1' open, '.' closed. */
static void fd_openmap(const char *label) {
    puts_(label); puts_(" open=");
    for (i64 fd = 3; fd <= 9; fd++) putc_(sc2(FD_NR_fcntl, fd, FD_F_GETFD) >= 0 ? '1' : '.');
    putc_('\n');
}

/* close_range() can close fd 1, and the runtime writes its output to fd 1: open the console
   again and dup it over 0, 1 and 2 so the rest of the case still prints. */
static void fd_restore(void) {
    if (sc2(FD_NR_fcntl, 1, FD_F_GETFD) >= 0) return;
    i64 c = sc4(NR_openat, AT_FDCWD, "/dev/console", O_RDWR, 0);
    if (c < 0) return;
    sc2(NR_dup2, c, 1);
    sc2(NR_dup2, c, 2);
    sc2(NR_dup2, 1, 0);
}

/* ---- generators ---- */

GEN(pread64) {
    fd_setup();
    i64 a = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    i64 b = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/b.bin", O_RDONLY, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[5] = { a, a, a, b, e }; fd = c[below(r, 5)]; }
        i64 cnt = (i64)PICK(r, 0, 1, 5, 16, 17, 84, 85, 86, 256, 1000, 0x7fffffff, -1);
        i64 off = (i64)PICK(r, 0, 1, 16, 68, 84, 85, 86, 255, 256, 1000, 0x7fffffff, -1, -5);
        memset_(fd_buf, 0, sizeof fd_buf);
        puts_("pread64(fd"); putd(fd); puts_(", buf, "); putd(cnt); puts_(", "); putd(off);
        i64 got = sc4(FD_NR_pread64, fd, fd_buf, cnt, off);
        fd_showread(")", got);
    }
    fd_closeall();
    fd_teardown();
}

GEN(pwrite64) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { w, w, w, e }; fd = c[below(r, 4)]; }
        i64 cnt = (i64)PICK(r, 0, 1, 5, 16, 63, 64, 65, 512, 1000, 0x7fffffff, -1);
        i64 off = (i64)PICK(r, 0, 1, 16, 63, 64, 100, 511, 1000, 0x7fffffff, -1, -5);
        int bad = chance(r, 6);
        puts_(bad ? "pwrite64(BAD, " : "pwrite64(src, ");
        puts_("fd"); putd(fd); puts_(", "); putd(cnt); puts_(", "); putd(off);
        i64 got = sc4(FD_NR_pwrite64, fd, bad ? (void *)BADPTR : fd_buf, cnt, off);
        fd_showret(")", got, 0, 0);
    }
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(readv) {
    fd_setup();
    i64 a = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    i64 b = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/b.bin", O_RDONLY, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { a, a, b, e }; fd = c[below(r, 4)]; }
        int iovc = (int)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 8);
        struct fd_iov v[8];
        for (int k = 0; k < iovc; k++) {
            v[k].base = chance(r, 8) ? (i64)BADPTR : (i64)(fd_buf + 48 * k);
            v[k].len = (i64)PICK(r, 0, 1, 4, 16, 17, 40, 48, 1000, -1);
        }
        i64 arg = chance(r, 6) ? (i64)BADPTR : (i64)v;
        puts_("readv(fd"); putd(fd); puts_(", iov"); putd(iovc); puts_(" lens[");
        for (int k = 0; k < iovc; k++) {
            if (k) putc_(' ');
            putd(v[k].len);
            if (v[k].base == (i64)BADPTR) putc_('!');
        }
        puts_("]");
        i64 got = sc3(FD_NR_readv, fd, arg, iovc);
        fd_showread(")", got);
    }
    fd_closeall();
    fd_teardown();
}

GEN(writev) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { w, w, w, e }; fd = c[below(r, 4)]; }
        int iovc = (int)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 8);
        struct fd_iov v[8];
        for (int k = 0; k < iovc; k++) {
            v[k].base = chance(r, 8) ? (i64)BADPTR : (i64)(fd_buf + 48 * k);
            v[k].len = (i64)PICK(r, 0, 1, 4, 16, 17, 40, 48, 1000, -1);
        }
        i64 arg = chance(r, 6) ? (i64)BADPTR : (i64)v;
        puts_("writev(fd"); putd(fd); puts_(", iov"); putd(iovc); puts_(" lens[");
        for (int k = 0; k < iovc; k++) {
            if (k) putc_(' ');
            putd(v[k].len);
            if (v[k].base == (i64)BADPTR) putc_('!');
        }
        puts_("]");
        i64 got = sc3(FD_NR_writev, fd, arg, iovc);
        fd_showret(")", got, 0, 0);
    }
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(preadv) {
    fd_setup();
    i64 a = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    i64 b = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/b.bin", O_RDONLY, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { a, a, b, e }; fd = c[below(r, 4)]; }
        int iovc = (int)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 8);
        struct fd_iov v[8];
        for (int k = 0; k < iovc; k++) {
            v[k].base = chance(r, 8) ? (i64)BADPTR : (i64)(fd_buf + 48 * k);
            v[k].len = (i64)PICK(r, 0, 1, 4, 16, 17, 40, 48, 1000, -1);
        }
        i64 arg = chance(r, 6) ? (i64)BADPTR : (i64)v;
        i64 off = (i64)PICK(r, 0, 1, 16, 68, 84, 85, 86, 255, 256, 1000, 0x7fffffff, -1, -5);
        memset_(fd_buf, 0, sizeof fd_buf);
        puts_("preadv(fd"); putd(fd); puts_(", iov"); putd(iovc); puts_(" lens[");
        for (int k = 0; k < iovc; k++) {
            if (k) putc_(' ');
            putd(v[k].len);
            if (v[k].base == (i64)BADPTR) putc_('!');
        }
        puts_("], "); putd(off);
        i64 got = sc4(FD_NR_preadv, fd, arg, iovc, off);
        fd_showread(")", got);
    }
    fd_closeall();
    fd_teardown();
}

GEN(pwritev) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { w, w, w, e }; fd = c[below(r, 4)]; }
        int iovc = (int)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 8);
        struct fd_iov v[8];
        for (int k = 0; k < iovc; k++) {
            v[k].base = chance(r, 8) ? (i64)BADPTR : (i64)(fd_buf + 48 * k);
            v[k].len = (i64)PICK(r, 0, 1, 4, 16, 17, 40, 48, 1000, -1);
        }
        i64 arg = chance(r, 6) ? (i64)BADPTR : (i64)v;
        i64 off = (i64)PICK(r, 0, 1, 16, 63, 64, 100, 511, 1000, 0x7fffffff, -1, -5);
        puts_("pwritev(fd"); putd(fd); puts_(", iov"); putd(iovc); puts_(" lens[");
        for (int k = 0; k < iovc; k++) {
            if (k) putc_(' ');
            putd(v[k].len);
            if (v[k].base == (i64)BADPTR) putc_('!');
        }
        puts_("], "); putd(off);
        i64 got = sc4(FD_NR_pwritev, fd, arg, iovc, off);
        fd_showret(")", got, 0, 0);
    }
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(preadv2) {
    fd_setup();
    i64 a = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    i64 b = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/b.bin", O_RDONLY, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { a, a, b, e }; fd = c[below(r, 4)]; }
        int iovc = (int)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 8);
        struct fd_iov v[8];
        for (int k = 0; k < iovc; k++) {
            v[k].base = chance(r, 8) ? (i64)BADPTR : (i64)(fd_buf + 48 * k);
            v[k].len = (i64)PICK(r, 0, 1, 4, 16, 17, 40, 48, 1000, -1);
        }
        i64 arg = chance(r, 6) ? (i64)BADPTR : (i64)v;
        i64 pos = (i64)PICK(r, 0, 1, 16, 68, 84, 85, 86, 255, 256, 1000, 0x7fffffff, -1, -5);
        i64 fl = (i64)PICK(r, 0, 0, 8, 0x40, 0x10000, 0x20000, 0x40000, -1, 0x7fffffff);
        memset_(fd_buf, 0, sizeof fd_buf);
        puts_("preadv2(fd"); putd(fd); puts_(", iov"); putd(iovc); puts_(" lens[");
        for (int k = 0; k < iovc; k++) {
            if (k) putc_(' ');
            putd(v[k].len);
            if (v[k].base == (i64)BADPTR) putc_('!');
        }
        puts_("], "); putd(pos); puts_(" flags="); putx(fl);
        i64 got = sc6(FD_NR_preadv2, fd, arg, iovc, pos, fl, 0);
        fd_showread(")", got);
    }
    fd_closeall();
    fd_teardown();
}

GEN(pwritev2) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 e = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/empty", O_RDONLY, 0));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[4] = { w, w, w, e }; fd = c[below(r, 4)]; }
        int iovc = (int)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 8);
        struct fd_iov v[8];
        for (int k = 0; k < iovc; k++) {
            v[k].base = chance(r, 8) ? (i64)BADPTR : (i64)(fd_buf + 48 * k);
            v[k].len = (i64)PICK(r, 0, 1, 4, 16, 17, 40, 48, 1000, -1);
        }
        i64 arg = chance(r, 6) ? (i64)BADPTR : (i64)v;
        i64 pos = (i64)PICK(r, 0, 1, 16, 63, 64, 100, 511, 1000, 0x7fffffff, -1, -5);
        i64 fl = (i64)PICK(r, 0, 0, 8, 0x40, 0x10000, 0x20000, 0x40000, -1, 0x7fffffff);
        puts_("pwritev2(fd"); putd(fd); puts_(", iov"); putd(iovc); puts_(" lens[");
        for (int k = 0; k < iovc; k++) {
            if (k) putc_(' ');
            putd(v[k].len);
            if (v[k].base == (i64)BADPTR) putc_('!');
        }
        puts_("], "); putd(pos); puts_(" flags="); putx(fl);
        i64 got = sc6(FD_NR_pwritev2, fd, arg, iovc, pos, fl, 0);
        fd_showret(")", got, 0, 0);
    }
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(fcntl) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 d = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY | O_DIRECTORY, 0));
    i64 rd = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    static i32 pp[2];
    sc2(FD_NR_pipe2, (i64)pp, 0);
    i64 p0 = fd_track(pp[0]), p1 = fd_track(pp[1]);
    int cases = 5 + (int)below(r, 10);
    for (int i = 0; i < cases; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[6] = { w, w, d, rd, p0, p1 }; fd = c[below(r, 6)]; }
        i64 cmd = (i64)PICK(r, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 6, 6, 7, 8, 9, 10, 11,
                            36, 37, 38, 1024, 1025, 1026, 1030, 99, -1);
        int lock = cmd == FD_F_GETLK || cmd == FD_F_SETLK || cmd == FD_F_SETLKW ||
                   cmd == FD_F_OFD_GETLK || cmd == FD_F_OFD_SETLK || cmd == FD_F_OFD_SETLKW;
        struct fd_flock fl;
        memset_(&fl, 0, sizeof fl);
        i64 arg;
        if (lock) {
            fl.type = (short)PICK(r, 0, 0, 0, 1, 1, 2, 3, -1);
            fl.whence = (short)PICK(r, 0, 0, 0, 1, 2, 3, -1);
            fl.start = (i64)PICK(r, 0, 0, 1, 5, 20, 100, -1, 0x7fffffff);
            fl.len = (i64)PICK(r, 0, 0, 1, 5, 20, -1, 0x7fffffff);
            arg = chance(r, 6) ? (i64)BADPTR : (i64)&fl;
        } else {
            arg = (i64)PICK(r, 0, 0, 1, 2, 7, 50, 1023, 1024, -1, 0x7fffffff);
        }
        puts_("fcntl(fd"); putd(fd); puts_(", "); putd(cmd); puts_(", ");
        if (lock) {
            puts_(arg == (i64)BADPTR ? "BAD" : "fl");
            if (arg != (i64)BADPTR) {
                puts_(" type="); putd(fl.type); puts_(" whence="); putd(fl.whence);
                puts_(" start="); putd(fl.start); puts_(" len="); putd(fl.len);
            }
        } else putd(arg);
        i64 got = sc3(FD_NR_fcntl, fd, cmd, arg);
        puts_(") = "); putret(got);
        if (lock && got == 0 && arg != (i64)BADPTR) {
            puts_(" type="); putd(fl.type); puts_(" whence="); putd(fl.whence);
            puts_(" start="); putd(fl.start); puts_(" len="); putd(fl.len);
            puts_(" pid="); putd(fl.pid);
        }
        putc_('\n');
        if ((cmd == FD_F_DUPFD || cmd == FD_F_DUPFD_CLOEXEC) && got >= 0 && got < 1000) fd_track(got);
    }
    fd_closeall();
    fd_teardown();
}

GEN(flock) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 d = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY | O_DIRECTORY, 0));
    i64 rd = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    static i32 pp[2];
    sc2(FD_NR_pipe2, (i64)pp, 0);
    i64 p0 = fd_track(pp[0]), p1 = fd_track(pp[1]);
    int cases = 3 + (int)below(r, 9);
    for (int i = 0; i < cases; i++) {
        i64 fd;
        if (chance(r, 15)) fd = fd_badfd(r);
        else { i64 c[6] = { w, w, w, d, rd, p0 }; fd = c[below(r, 6)]; }
        i64 op = (i64)PICK(r, 0, 1, 1, 2, 2, 4, 5, 6, 8, 9, 16, 32, 128, -1);
        puts_("flock(fd"); putd(fd); puts_(", "); putd(op);
        show(")", sc2(FD_NR_flock, fd, op));
    }
    fd_closeall();
    fd_teardown();
}

GEN(fsync) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 d = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY | O_DIRECTORY, 0));
    i64 rd = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    static i32 pp[2];
    sc2(FD_NR_pipe2, (i64)pp, 0);
    i64 p0 = fd_track(pp[0]), p1 = fd_track(pp[1]);
    int cases = 2 + (int)below(r, 7);
    for (int i = 0; i < cases; i++) {
        i64 fd;
        if (chance(r, 20)) fd = fd_badfd(r);
        else { i64 c[5] = { w, w, d, rd, p0 }; fd = c[below(r, 5)]; }
        puts_("fsync(fd"); putd(fd);
        show(")", sc1(FD_NR_fsync, fd));
    }
    fd_closeall();
    fd_teardown();
}

GEN(fdatasync) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 d = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY | O_DIRECTORY, 0));
    i64 rd = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    static i32 pp[2];
    sc2(FD_NR_pipe2, (i64)pp, 0);
    i64 p0 = fd_track(pp[0]), p1 = fd_track(pp[1]);
    int cases = 2 + (int)below(r, 7);
    for (int i = 0; i < cases; i++) {
        i64 fd;
        if (chance(r, 20)) fd = fd_badfd(r);
        else { i64 c[5] = { w, w, d, rd, p0 }; fd = c[below(r, 5)]; }
        puts_("fdatasync(fd"); putd(fd);
        show(")", sc1(FD_NR_fdatasync, fd));
    }
    fd_closeall();
    fd_teardown();
}

GEN(sync) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    if (w >= 0) sc4(FD_NR_pwrite64, w, "syncme\n", 7, 0);
    int cases = 1 + (int)below(r, 4);
    for (int i = 0; i < cases; i++) show("sync()", sc0(FD_NR_sync));
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(syncfs) {
    fd_setup();
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 d = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY | O_DIRECTORY, 0));
    i64 rd = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    static i32 pp[2];
    sc2(FD_NR_pipe2, (i64)pp, 0);
    i64 p0 = fd_track(pp[0]), p1 = fd_track(pp[1]);
    int cases = 2 + (int)below(r, 7);
    for (int i = 0; i < cases; i++) {
        i64 fd;
        if (chance(r, 20)) fd = fd_badfd(r);
        else { i64 c[5] = { w, w, d, rd, p0 }; fd = c[below(r, 5)]; }
        puts_("syncfs(fd"); putd(fd);
        show(")", sc1(FD_NR_syncfs, fd));
    }
    fd_closeall();
    fd_teardown();
}

GEN(sendfile) {
    fd_setup();
    i64 r1 = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    static i32 pp[2];
    sc2(FD_NR_pipe2, (i64)pp, 0);
    i64 p0 = fd_track(pp[0]), p1 = fd_track(pp[1]);
    static i64 off, max;
    int cases = 3 + (int)below(r, 8);
    for (int i = 0; i < cases; i++) {
        i64 out, in;
        if (chance(r, 12)) out = fd_badfd(r);
        else { i64 c[4] = { w, w, p1, r1 }; out = c[below(r, 4)]; }
        if (chance(r, 12)) in = fd_badfd(r);
        else { i64 c[4] = { r1, r1, p0, w }; in = c[below(r, 4)]; }
        i64 cnt = (i64)PICK(r, 0, 1, 5, 16, 85, 86, 256, 1000, 0x7fffffff, -1);
        off = (i64)PICK(r, 0, 1, 16, 84, 85, 86, 255, 1000, -1);
        max = (i64)PICK(r, 0, 0x7fffffff, 85, -1);
        int badoff = chance(r, 6);
        i64 op = badoff ? (i64)BADPTR : (i64)&off;
        puts_("sendfile(out"); putd(out); puts_(", in"); putd(in); puts_(", ");
        puts_(badoff ? "BAD" : "off"); puts_(", "); putd(cnt); puts_(", max");
        i64 got = sc5(FD_NR_sendfile, out, in, op, cnt, (i64)&max);
        fd_showret(")", got, 0, 0);
        puts_("  *offp="); putd(off); puts_(" *maxp="); putd(max); putc_('\n');
    }
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(copy_file_range) {
    fd_setup();
    i64 r1 = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    i64 r2 = fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/b.bin", O_RDONLY, 0));
    i64 w = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    i64 w2 = fd_track(sc4(NR_openat, AT_FDCWD, FD_W, O_RDWR, 0));
    static i64 io, oo;
    int cases = 3 + (int)below(r, 8);
    for (int i = 0; i < cases; i++) {
        i64 in, out;
        if (chance(r, 12)) in = fd_badfd(r);
        else { i64 c[4] = { r1, r1, r2, w }; in = c[below(r, 4)]; }
        if (chance(r, 12)) out = fd_badfd(r);
        else { i64 c[4] = { w, w, w2, r1 }; out = c[below(r, 4)]; }
        i64 cnt = (i64)PICK(r, 0, 1, 5, 16, 85, 86, 256, 1000, 0x7fffffff, -1);
        io = (i64)PICK(r, 0, 1, 16, 84, 85, 86, 255, 1000, -1);
        oo = (i64)PICK(r, 0, 1, 16, 84, 85, 86, 255, 1000, -1);
        i64 fl = (i64)PICK(r, 0, 0, 0, 1, 0x10000, -1);
        int nul = chance(r, 15);
        i64 iop = nul ? 0 : (i64)&io;
        i64 oop = nul ? 0 : (i64)&oo;
        puts_("cfr(in"); putd(in); puts_(", "); puts_(nul ? "0" : "io");
        puts_(", out"); putd(out); puts_(", "); puts_(nul ? "0" : "oo");
        puts_(", "); putd(cnt); puts_(", flags="); putx(fl);
        i64 got = sc6(FD_NR_copy_file_range, in, iop, out, oop, cnt, fl);
        fd_showret(")", got, 0, 0);
        if (!nul) { puts_("  *inoffp="); putd(io); puts_(" *outoffp="); putd(oo); putc_('\n'); }
    }
    show("size fdw", fd_size(FD_W));
    fd_closeall();
    fd_teardown();
}

GEN(close_range) {
    fd_setup();
    for (int i = 0; i < 6; i++) fd_track(sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0));
    fd_openmap("before");
    int cases = 3 + (int)below(r, 6);
    for (int i = 0; i < cases; i++) {
        i64 first = (i64)PICK(r, 0, 1, 2, 3, 4, 5, 8, 20, 100, 0x7fffffff, -1);
        i64 last = (i64)PICK(r, 0, 2, 3, 5, 8, 20, 100, 0x7fffffff, 0xfffffffe, -1);
        i64 fl = (i64)PICK(r, 0, 0, 0, 1, 2, 3, 4, 8, -1, 0x7fffffff);
        puts_("close_range("); putd(first); puts_(", "); putd(last); puts_(", "); putx(fl);
        i64 got = sc3(FD_NR_close_range, first, last, fl);
        show(")", got);
        fd_restore();
        fd_openmap("after");
    }
    fd_closeall();
    fd_teardown();
}

GEN(pipe) {
    fd_setup();
    static i32 pp[2];
    int cases = 2 + (int)below(r, 6);
    for (int i = 0; i < cases; i++) {
        int bad = chance(r, 15);
        puts_("pipe(");
        puts_(bad ? "BAD" : "fds");
        i64 got = sc1(FD_NR_pipe, bad ? (i64)BADPTR : (i64)pp);
        show(")", got);
        if (got == 0) {
            puts_("  fds="); putd(pp[0]); putc_(' '); putd(pp[1]); putc_('\n');
            i64 nwr = (i64)PICK(r, 1, 5, 16, 40);
            i64 wr = sc3(NR_write, pp[1], fd_buf, nwr);
            show("write(pp[1])", wr);
            memset_(fd_buf, 0, sizeof fd_buf);
            i64 rd = sc3(NR_read, pp[0], fd_buf, nwr);
            fd_showread("read(pp[0])", rd);
            show("close(pp[0])", sc1(NR_close, pp[0]));
            show("close(pp[1])", sc1(NR_close, pp[1]));
        }
    }
    fd_teardown();
}
