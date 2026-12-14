/* fd I/O: pread64, pwrite64, readv, writev, preadv, pwritev, preadv2, pwritev2,
 * fcntl, flock, fsync, fdatasync, sync, syncfs, sendfile, copy_file_range,
 * close_range, pipe (17, 18, 19, 20, 295, 296, 327, 328, 72, 73, 74, 75, 162, 306,
 * 40, 326, 436, 22).
 *
 * Every generator works on the fixture files and on its own tree under /scratch/i
 * (io_setup), prints return values, errno names and the bytes it read or wrote
 * (hex), and the tree it left behind (io_tree: sorted names, type, mode, size).
 * fd numbers are controlled: generators open files in a fixed order and close them
 * again, so dup/close_range results are deterministic.  Never printed: addresses,
 * inode numbers, times.
 *   /scratch/i/a "AAAA\n" 0644   b "" 0600   d/ 0755
 * The fixture tree elsewhere (/fixture, /scratch, /tmp) is never modified. */
#define IO_AT_FDCWD -100
#define IO_O_RDONLY 0
#define IO_O_WRONLY 1
#define IO_O_RDWR 2
#define IO_O_CREAT 0100
#define IO_O_TRUNC 01000
#define IO_O_DIRECTORY 0200000
#define IO_O_APPEND 02000
#define IO_O_NONBLOCK 04000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define IO_NR_pread64 17
#define IO_NR_pwrite64 18
#define IO_NR_readv 19
#define IO_NR_writev 20
#define IO_NR_preadv 295
#define IO_NR_pwritev 296
#define IO_NR_preadv2 327
#define IO_NR_pwritev2 328
#define IO_NR_fcntl 72
#define IO_NR_flock 73
#define IO_NR_fsync 74
#define IO_NR_fdatasync 75
#define IO_NR_sync 162
#define IO_NR_syncfs 306
#define IO_NR_sendfile 40
#define IO_NR_copy_file_range 326
#define IO_NR_close_range 436
#define IO_NR_pipe 22

#define IO_ROOT "/scratch/i"

/* struct stat (x86-64): mode @24, size @48. */
#define IO_MODE(st) (*(u32 *)((st) + 24))
#define IO_FMT(st) (IO_MODE(st) & 0170000)

static void io_lstat(const char *p, u8 *st) {
    memset_(st, 0, 144);
    sc4(NR_newfstatat, IO_AT_FDCWD, p, st, 0x100);
}

static int io_list(const char *p, char names[][40]) {
    int cnt = 0;
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, p, IO_O_RDONLY | IO_O_DIRECTORY, 0);
    if (fd < 0) return 0;
    static u8 buf[2048];
    for (;;) {
        i64 got = sc3(NR_getdents64, fd, buf, sizeof buf);
        if (got <= 0) break;
        for (i64 off = 0; off < got;) {
            u8 *e = buf + off;
            unsigned short reclen = *(unsigned short *)(e + 16);
            const char *nm = (const char *)(e + 19);
            int dot = nm[0] == '.' && (!nm[1] || (nm[1] == '.' && !nm[2]));
            if (!dot && cnt < 32) {
                size_t L = strlen_(nm); if (L > 39) L = 39;
                for (size_t k = 0; k < L; k++) names[cnt][k] = nm[k];
                names[cnt][L] = 0; cnt++;
            }
            if (!reclen) break;
            off += reclen;
        }
    }
    sc1(NR_close, fd);
    for (int a = 0; a < cnt; a++)
        for (int b = a + 1; b < cnt; b++) {
            const char *x = names[a], *y = names[b];
            while (*x && *x == *y) { x++; y++; }
            if ((u8)*x > (u8)*y) {
                char t[40];
                for (int k = 0; k < 40; k++) { t[k] = names[a][k]; names[a][k] = names[b][k]; names[b][k] = t[k]; }
            }
        }
    return cnt;
}

static void io_rmrf(const char *p) {
    u8 st[144];
    io_lstat(p, st);
    if (IO_FMT(st) == 0040000) {
        static char names[32][40];
        int n = io_list(p, names);
        for (int i = 0; i < n; i++) {
            char c[160]; char *o = c;
            const char *a = p;
            while (*a) *o++ = *a++;
            *o++ = '/';
            const char *b = names[i];
            while (*b) *o++ = *b++;
            *o = 0;
            io_rmrf(c);
        }
        sc1(84, p); /* rmdir */
    } else {
        sc1(87, p); /* unlink */
    }
}

static void io_file(const char *p, const char *data, u64 mode) {
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, p, IO_O_RDWR | IO_O_CREAT | IO_O_TRUNC, mode);
    if (fd >= 0) {
        if (*data) sc3(NR_write, fd, data, strlen_(data));
        sc1(NR_close, fd);
    }
    sc2(90, p, mode); /* chmod */
}

static void io_setup(void) {
    io_rmrf(IO_ROOT);
    sc3(NR_mkdirat, IO_AT_FDCWD, IO_ROOT, 0755);
    io_file(IO_ROOT "/a", "AAAA\n", 0644);
    io_file(IO_ROOT "/b", "", 0600);
    sc3(NR_mkdirat, IO_AT_FDCWD, IO_ROOT "/d", 0755);
}

static void io_tree(const char *p, const char *rel) {
    u8 st[144];
    io_lstat(p, st);
    puts_("  "); puts_(rel);
    u32 fmt = IO_FMT(st);
    puts_(fmt == 0100000 ? " file" : fmt == 0040000 ? " dir" : fmt == 0120000 ? " link"
         : fmt == 0010000 ? " fifo" : fmt == 0020000 ? " chr" : fmt == 0060000 ? " blk"
         : fmt == 0140000 ? " sock" : " ?");
    puts_(" mode="); putx(IO_MODE(st) & 07777);
    if (fmt == 0100000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    putc_('\n');
    if (fmt == 0040000) {
        static char names[32][40];
        int cnt = io_list(p, names);
        for (int i = 0; i < cnt; i++) {
            char c[160]; char *o = c;
            const char *a = p;
            while (*a) *o++ = *a++;
            *o++ = '/';
            const char *b = names[i];
            while (*b) *o++ = *b++;
            *o = 0;
            char r[160]; char *q = r;
            const char *a2 = rel;
            while (*a2) *q++ = *a2++;
            *q++ = '/';
            const char *b2 = names[i];
            while (*b2) *q++ = *b2++;
            *q = 0;
            io_tree(c, r);
        }
    }
}

static void io_done(void) {
    puts_("tree:\n");
    io_tree(IO_ROOT, "i");
}

static void io_showbytes(const char *lab, const u8 *b, i64 n) {
    puts_(lab); putd(n); puts_(" ");
    if (n > 0) puthex_bytes(b, (size_t)(n > 32 ? 32 : n));
    putc_('\n');
}

GEN(pread64) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, "/fixture/a.txt", IO_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 3 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70, 90, 100, (u64)-1);
        size_t len = (size_t)PICK(r, 0, 1, 7, 16, 64, 96);
        int bad = chance(r, 10);
        static u8 buf[128];
        puts_("pread64(fd, "); if (bad) puts_("BAD"); else { puts_("buf"); }
        puts_(", "); putu(len); puts_(", "); putd(off);
        i64 got = bad ? sc4(IO_NR_pread64, fd, BADPTR, len, off) : sc4(IO_NR_pread64, fd, buf, len, off);
        if (got < 0) { puts_(") = "); putret(got); putc_('\n'); }
        else io_showbytes(") = ", buf, got);
    }
    show("pread64(77)", sc4(IO_NR_pread64, 77, (u8[144]){0}, 4, 0));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(pwrite64) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70, 90);
        static u8 wbuf[64];
        for (size_t k = 0; k < sizeof wbuf; k++) wbuf[k] = (u8)('0' + (k % 10));
        size_t len = (size_t)PICK(r, 1, 4, 16, 64);
        int bad = chance(r, 10);
        puts_("pwrite64(fd, "); if (bad) puts_("BAD"); else puts_("wbuf");
        puts_(", "); putu(len); puts_(", "); putd(off);
        i64 got = bad ? sc4(IO_NR_pwrite64, fd, BADPTR, len, off) : sc4(IO_NR_pwrite64, fd, wbuf, len, off);
        show(")", got);
    }
    /* read the whole file back */
    sc3(8, fd, 0, 0); /* lseek(fd, 0, SEEK_SET) */
    static u8 rbuf[128];
    i64 got = sc3(NR_read, fd, rbuf, sizeof rbuf);
    io_showbytes("readback = ", rbuf, got);
    show("pwrite64(77)", sc4(IO_NR_pwrite64, 77, (u8[144]){0}, 4, 0));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

struct io_iov { void *base; size_t len; };

GEN(readv) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, "/fixture/a.txt", IO_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static u8 b1[40], b2[40], b3[40];
        static struct io_iov v[3];
        int cnt = (int)PICK(r, 1, 2, 3);
        v[0].base = b1; v[0].len = (size_t)PICK(r, 1, 7, 16);
        v[1].base = b2; v[1].len = (size_t)PICK(r, 0, 4, 16);
        v[2].base = b3; v[2].len = (size_t)PICK(r, 0, 1, 8);
        int bad = chance(r, 10);
        puts_("readv(fd, "); puts_(bad ? "BAD" : "iov"); puts_(", "); putu(cnt);
        i64 got = bad ? sc3(IO_NR_readv, fd, BADPTR, cnt) : sc3(IO_NR_readv, fd, v, cnt);
        if (got < 0) { puts_(") = "); putret(got); putc_('\n'); }
        else {
            puts_(") = "); putd(got);
            i64 rem = got;
            for (int k = 0; k < cnt && rem > 0; k++) {
                size_t take = v[k].len < (size_t)rem ? v[k].len : (size_t)rem;
                rem -= (i64)take;
                
                for (size_t j = 0; j < take; j++) {
                    const u8 *p = k == 0 ? b1 : k == 1 ? b2 : b3;
                    putc_("0123456789abcdef"[(p[j] >> 4) & 15]);
                    putc_("0123456789abcdef"[p[j] & 15]);
                }
                puts_("]");
            }
            putc_('\n');
        }
    }
    show("readv(77)", sc3(IO_NR_readv, 77, (u8[144]){0}, 1));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(writev) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static u8 b1[32], b2[32], b3[32];
        for (size_t k = 0; k < sizeof b1; k++) { b1[k] = (u8)('A' + k % 26); b2[k] = (u8)('0' + k % 10); b3[k] = (u8)('z' - k % 26); }
        static struct io_iov v[3];
        int cnt = (int)PICK(r, 1, 2, 3);
        v[0].base = b1; v[0].len = (size_t)PICK(r, 1, 7, 16);
        v[1].base = b2; v[1].len = (size_t)PICK(r, 0, 4, 16);
        v[2].base = b3; v[2].len = (size_t)PICK(r, 0, 1, 8);
        int bad = chance(r, 10);
        puts_("writev(fd, "); puts_(bad ? "BAD" : "iov"); puts_(", "); putu(cnt);
        i64 got = bad ? sc3(IO_NR_writev, fd, BADPTR, cnt) : sc3(IO_NR_writev, fd, v, cnt);
        show(")", got);
    }
    sc3(8, fd, 0, 0);
    static u8 rbuf[128];
    i64 got = sc3(NR_read, fd, rbuf, sizeof rbuf);
    io_showbytes("readback = ", rbuf, got);
    show("writev(77)", sc3(IO_NR_writev, 77, (u8[144]){0}, 1));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(preadv) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, "/fixture/a.txt", IO_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static u8 b1[40], b2[40];
        static struct io_iov v[2];
        int cnt = (int)PICK(r, 1, 2);
        v[0].base = b1; v[0].len = (size_t)PICK(r, 1, 7, 16);
        v[1].base = b2; v[1].len = (size_t)PICK(r, 0, 4, 8);
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70, 100);
        puts_("preadv(fd, iov, "); putu(cnt); puts_(", "); putd(off);
        i64 got = sc4(IO_NR_preadv, fd, v, cnt, off);
        if (got < 0) { puts_(") = "); putret(got); putc_('\n'); }
        else {
            puts_(") = "); putd(got);
            i64 rem = got;
            for (int k = 0; k < cnt && rem > 0; k++) {
                size_t take = v[k].len < (size_t)rem ? v[k].len : (size_t)rem;
                rem -= (i64)take;
                const u8 *p = k == 0 ? b1 : b2;
                puts_(" [");
                for (size_t j = 0; j < take; j++) {
                    putc_("0123456789abcdef"[(p[j] >> 4) & 15]);
                    putc_("0123456789abcdef"[p[j] & 15]);
                }
                puts_("]");
            }
            putc_('\n');
        }
    }
    show("preadv(77)", sc4(IO_NR_preadv, 77, (u8[144]){0}, 1, 0));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(pwritev) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static u8 b1[32], b2[32];
        for (size_t k = 0; k < sizeof b1; k++) { b1[k] = (u8)('A' + k % 26); b2[k] = (u8)('0' + k % 10); }
        static struct io_iov v[2];
        int cnt = (int)PICK(r, 1, 2);
        v[0].base = b1; v[0].len = (size_t)PICK(r, 1, 7, 16);
        v[1].base = b2; v[1].len = (size_t)PICK(r, 0, 4, 8);
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70);
        puts_("pwritev(fd, iov, "); putu(cnt); puts_(", "); putd(off);
        show(")", sc4(IO_NR_pwritev, fd, v, cnt, off));
    }
    sc3(8, fd, 0, 0);
    static u8 rbuf[128];
    i64 got = sc3(NR_read, fd, rbuf, sizeof rbuf);
    io_showbytes("readback = ", rbuf, got);
    show("pwritev(77)", sc4(IO_NR_pwritev, 77, (u8[144]){0}, 1, 0));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

#define IO_RWF_NOWAIT 0x80
#define IO_RWF_APPEND 0x400
#define IO_RWF_DSYNC 0x100
#define IO_RWF_SYNC 0x200

GEN(preadv2) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, "/fixture/a.txt", IO_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static u8 b1[40];
        static struct io_iov v[1];
        v[0].base = b1; v[0].len = (size_t)PICK(r, 1, 7, 16);
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70);
        u64 fl = PICK(r, 0, IO_RWF_NOWAIT, IO_RWF_DSYNC, IO_RWF_SYNC, 0x1000);
        puts_("preadv2(fd, iov, 1, "); putd(off); puts_(", "); putx(fl);
        i64 got = sc5(IO_NR_preadv2, fd, v, 1, off, fl);
        if (got < 0) { puts_(") = "); putret(got); putc_('\n'); }
        else {
            puts_(") = "); putd(got); puts_(" ");
            puthex_bytes(b1, (size_t)(got > 32 ? 32 : got));
            putc_('\n');
        }
    }
    show("preadv2(77)", sc5(IO_NR_preadv2, 77, (u8[144]){0}, 1, 0, 0));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(pwritev2) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static u8 b1[32];
        for (size_t k = 0; k < sizeof b1; k++) b1[k] = (u8)('A' + k % 26);
        static struct io_iov v[1];
        v[0].base = b1; v[0].len = (size_t)PICK(r, 1, 7, 16);
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70);
        u64 fl = PICK(r, 0, IO_RWF_NOWAIT, IO_RWF_APPEND, IO_RWF_DSYNC, IO_RWF_SYNC, 0x1000);
        puts_("pwritev2(fd, iov, 1, "); putd(off); puts_(", "); putx(fl);
        show(")", sc5(IO_NR_pwritev2, fd, v, 1, off, fl));
    }
    sc3(8, fd, 0, 0);
    static u8 rbuf[128];
    i64 got = sc3(NR_read, fd, rbuf, sizeof rbuf);
    io_showbytes("readback = ", rbuf, got);
    show("pwritev2(77)", sc5(IO_NR_pwritev2, 77, (u8[144]){0}, 1, 0, 0));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(fcntl) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("F_DUPFD(0)", sc2(IO_NR_fcntl, fd, 0));
    show("F_DUPFD(100)", sc2(IO_NR_fcntl, fd, 100));
    show("F_DUPFD_CLOEXEC", sc2(IO_NR_fcntl, fd, 1024));
    show("F_GETFD", sc2(IO_NR_fcntl, fd, 1));
    show("F_SETFD(FD_CLOEXEC)", sc3(IO_NR_fcntl, fd, 2, 1));
    show("F_GETFD", sc2(IO_NR_fcntl, fd, 1));
    show("F_SETFD(0)", sc3(IO_NR_fcntl, fd, 2, 0));
    show("F_GETFL", sc2(IO_NR_fcntl, fd, 3));
    show("F_SETFL(O_APPEND)", sc3(IO_NR_fcntl, fd, 4, IO_O_APPEND));
    show("F_GETFL", sc2(IO_NR_fcntl, fd, 3));
    show("F_SETFL(O_NONBLOCK)", sc3(IO_NR_fcntl, fd, 4, IO_O_NONBLOCK));
    show("F_GETFL", sc2(IO_NR_fcntl, fd, 3));
    show("F_SETFL(0)", sc3(IO_NR_fcntl, fd, 4, 0));
    show("F_GETFL after write", (sc3(NR_write, fd, "x", 1), sc2(IO_NR_fcntl, fd, 3)));
    show("F_SETFL bad bit", sc3(IO_NR_fcntl, fd, 4, 0x100000));
    show("F_GETLK", sc3(IO_NR_fcntl, fd, 5, (u8[144]){0}));
    show("fcntl(77, F_GETFD)", sc2(IO_NR_fcntl, 77, 1));
    show("fcntl(-1, F_GETFD)", sc2(IO_NR_fcntl, -1, 1));
    /* close the dup'd fds */
    show("close dup", sc1(NR_close, 100));
    if (fd >= 0) sc1(NR_close, fd);
    io_done();
}

GEN(flock) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("LOCK_EX", sc2(IO_NR_flock, fd, 2));
    show("LOCK_EX|NB same desc", sc2(IO_NR_flock, fd, 2 | 4));
    show("LOCK_SH|NB same desc", sc2(IO_NR_flock, fd, 1 | 4));
    show("LOCK_UN", sc2(IO_NR_flock, fd, 8));
    show("LOCK_SH", sc2(IO_NR_flock, fd, 1));
    show("LOCK_EX same desc", sc2(IO_NR_flock, fd, 2));
    show("LOCK_UN", sc2(IO_NR_flock, fd, 8));
    i64 fd2 = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open2 = "); putd(fd2); putc_('\n');
    show("fd2 LOCK_EX|NB (EAGAIN?)", sc2(IO_NR_flock, fd2, 2 | 4));
    show("fd2 LOCK_UN", sc2(IO_NR_flock, fd2, 8));
    show("flock(77)", sc2(IO_NR_flock, 77, 2));
    show("flock bad op", sc2(IO_NR_flock, fd, 0x100));
    if (fd >= 0) sc1(NR_close, fd);
    if (fd2 >= 0) sc1(NR_close, fd2);
    io_done();
}

GEN(fsync) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("fsync", sc1(IO_NR_fsync, fd));
    show("fdatasync", sc1(IO_NR_fdatasync, fd));
    if (fd >= 0) sc1(NR_close, fd);
    i64 p[2];
    show("pipe", sc0(IO_NR_pipe));
    p[0] = sc0(IO_NR_pipe);
    puts_("pipe2 = "); putd(p[0]); putc_('\n');
    if (p[0] >= 0) {
        show("fsync(pipe)", sc1(IO_NR_fsync, p[0]));
        show("fdatasync(pipe)", sc1(IO_NR_fdatasync, p[0]));
        sc1(NR_close, p[0]);
        if (p[1] >= 0) sc1(NR_close, p[1]);
    }
    show("fsync(77)", sc1(IO_NR_fsync, 77));
    show("fdatasync(77)", sc1(IO_NR_fdatasync, 77));
    io_done();
}

GEN(fdatasync) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("fdatasync", sc1(IO_NR_fdatasync, fd));
    show("fsync", sc1(IO_NR_fsync, fd));
    if (fd >= 0) sc1(NR_close, fd);
    show("fdatasync(77)", sc1(IO_NR_fdatasync, 77));
    io_done();
}

GEN(sync) {
    io_setup();
    show("sync", sc0(IO_NR_sync));
    show("syncfs(/)", sc1(IO_NR_syncfs, sc4(NR_openat, IO_AT_FDCWD, "/", IO_O_RDONLY | IO_O_DIRECTORY, 0)));
    show("syncfs(/tmp)", sc1(IO_NR_syncfs, sc4(NR_openat, IO_AT_FDCWD, "/tmp", IO_O_RDONLY | IO_O_DIRECTORY, 0)));
    show("syncfs(77)", sc1(IO_NR_syncfs, 77));
    io_done();
}

GEN(syncfs) {
    io_setup();
    i64 fd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT, IO_O_RDONLY | IO_O_DIRECTORY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("syncfs", sc1(IO_NR_syncfs, fd));
    if (fd >= 0) sc1(NR_close, fd);
    show("syncfs(77)", sc1(IO_NR_syncfs, 77));
    show("syncfs(-1)", sc1(IO_NR_syncfs, -1));
    io_done();
}

GEN(sendfile) {
    io_setup();
    i64 infd = sc4(NR_openat, IO_AT_FDCWD, "/fixture/a.txt", IO_O_RDONLY, 0);
    i64 outfd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/b", IO_O_WRONLY, 0);
    puts_("in="); putd(infd); puts_(" out="); putd(outfd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        i64 cnt = (i64)PICK(r, 0, 1, 7, 16, 64, 96, 200);
        i64 off = chance(r, 50) ? 0 : (i64)PICK(r, 1, 5, 16);
        i64 o = off;
        puts_("sendfile(out, in, "); if (chance(r, 30)) puts_("NULL"); else { puts_("&off"); }
        puts_(", "); putd(cnt);
        i64 got = chance(r, 30) ? sc4(IO_NR_sendfile, outfd, infd, (u8[144]){0}, cnt)
                                : sc4(IO_NR_sendfile, outfd, infd, &o, cnt);
        show(")", got);
        
    }
    /* read b back */
    i64 b = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/b", IO_O_RDONLY, 0);
    static u8 rb[128];
    i64 got = b >= 0 ? sc3(NR_read, b, rb, sizeof rb) : b;
    io_showbytes("b = ", rb, got);
    if (b >= 0) sc1(NR_close, b);
    show("sendfile(77)", sc4(IO_NR_sendfile, 77, infd, (u8[144]){0}, 4));
    show("sendfile self", sc4(IO_NR_sendfile, infd, infd, (u8[144]){0}, 4));
    if (infd >= 0) sc1(NR_close, infd);
    if (outfd >= 0) sc1(NR_close, outfd);
    io_done();
}

GEN(copy_file_range) {
    io_setup();
    i64 infd = sc4(NR_openat, IO_AT_FDCWD, "/fixture/a.txt", IO_O_RDONLY, 0);
    i64 outfd = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/b", IO_O_WRONLY, 0);
    puts_("in="); putd(infd); puts_(" out="); putd(outfd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        i64 len = (i64)PICK(r, 0, 1, 7, 16, 64, 200);
        i64 io1 = chance(r, 50) ? 0 : (i64)PICK(r, 1, 5);
        i64 oo1 = chance(r, 50) ? 0 : (i64)PICK(r, 1, 5);
        puts_("copy_file_range(in, "); putd(io1); puts_(", out, "); putd(oo1); puts_(", "); putd(len);
        show(")", sc5(IO_NR_copy_file_range, infd, &io1, outfd, &oo1, len));
    }
    i64 b = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/b", IO_O_RDONLY, 0);
    static u8 rb[128];
    i64 got = b >= 0 ? sc3(NR_read, b, rb, sizeof rb) : b;
    io_showbytes("b = ", rb, got);
    if (b >= 0) sc1(NR_close, b);
    show("cfr same fd", sc5(IO_NR_copy_file_range, infd, (u8[144]){0}, infd, (u8[144]){0}, 4));
    show("cfr(77)", sc5(IO_NR_copy_file_range, 77, (u8[144]){0}, outfd, (u8[144]){0}, 4));
    if (infd >= 0) sc1(NR_close, infd);
    if (outfd >= 0) sc1(NR_close, outfd);
    io_done();
}

GEN(close_range) {
    io_setup();
    /* fds: 0,1,2 are the console; open three files to get 3,4,5. */
    i64 f3 = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDONLY, 0);
    i64 f4 = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDONLY, 0);
    i64 f5 = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDONLY, 0);
    puts_("fds="); putd(f3); puts_(","); putd(f4); puts_(","); putd(f5); putc_('\n');
    show("close_range(4,5,0)", sc3(IO_NR_close_range, 4, 5, 0));
    i64 f6 = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDONLY, 0);
    puts_("next fd = "); putd(f6); putc_('\n');
    show("close_range(3,100,0)", sc3(IO_NR_close_range, 3, 100, 0));
    f6 = sc4(NR_openat, IO_AT_FDCWD, IO_ROOT "/a", IO_O_RDONLY, 0);
    puts_("next fd = "); putd(f6); putc_('\n');
    show("close_range(1000,2000,0)", sc3(IO_NR_close_range, 1000, 2000, 0));
    show("close_range(5,3,0) (EINVAL)", sc3(IO_NR_close_range, 5, 3, 0));
    show("close_range bad flag", sc3(IO_NR_close_range, 3, 100, 0x100));
    if (f6 >= 0) sc1(NR_close, f6);
    io_done();
}

GEN(pipe) {
    io_setup();
    int n = 2 + (int)below(r, 3);
    for (int i = 0; i < n; i++) {
        i64 p0 = sc0(IO_NR_pipe);
        i64 p1 = sc0(IO_NR_pipe);
        puts_("pipe = "); putd(p0); puts_(","); putd(p1); putc_('\n');
        if (p0 >= 0) {
            show("write", sc3(NR_write, p0, "hello", 5));
            static u8 rb[32];
            i64 got = sc3(NR_read, p1, rb, sizeof rb);
            io_showbytes("read = ", rb, got);
            show("close r", sc1(NR_close, p0));
            show("close w", sc1(NR_close, p1));
        }
    }
    /* read on an empty pipe with O_NONBLOCK off would block; use a second pipe and
     * close the write end first so read returns 0. */
    i64 p0 = sc0(IO_NR_pipe);
    i64 p1 = sc0(IO_NR_pipe);
    if (p0 >= 0 && p1 >= 0) {
        sc1(NR_close, p0);
        static u8 rb[32];
        show("read after close w", sc3(NR_read, p1, rb, sizeof rb));
        sc1(NR_close, p1);
    }
    io_done();
}