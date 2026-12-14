/* ioctl, readahead, fadvise64, fallocate, sync_file_range, splice, tee, vmsplice,
 * name_to_handle_at, open_by_handle_at (16, 213, 223, 285, 277, 275, 276, 278, 303,
 * 304).
 *
 * Every generator works on the fixture files, on pipes it creates and on its own tree
 * under /scratch/s (ms_setup), and prints return values, errno names and the bytes it
 * moved (hex).  ioctl uses FIONREAD on a pipe with known bytes, FIOCLEX/FIONCLEX and an
 * unknown request (ENOTTY); never a termios or window struct.  name_to_handle_at prints
 * the return and the handle length only (a handle can embed an inode number).
 *   /scratch/s/a "AAAA\n" 0644   b "" 0600
 * The fixture tree elsewhere (/fixture, /scratch, /tmp) is never modified. */
#define MS_AT_FDCWD -100
#define MS_O_RDONLY 0
#define MS_O_WRONLY 1
#define MS_O_RDWR 2
#define MS_O_CREAT 0100
#define MS_O_TRUNC 01000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MS_NR_ioctl 16
#define MS_NR_readahead 213
#define MS_NR_fadvise64 223
#define MS_NR_fallocate 285
#define MS_NR_sync_file_range 277
#define MS_NR_splice 275
#define MS_NR_tee 276
#define MS_NR_vmsplice 278
#define MS_NR_name_to_handle_at 303
#define MS_NR_open_by_handle_at 304

#define MS_ROOT "/scratch/s"

static void ms_file(const char *p, const char *data, u64 mode) {
    i64 fd = sc4(NR_openat, MS_AT_FDCWD, p, MS_O_RDWR | MS_O_CREAT | MS_O_TRUNC, mode);
    if (fd >= 0) {
        if (*data) sc3(NR_write, fd, data, strlen_(data));
        sc1(NR_close, fd);
    }
    sc2(90, p, mode); /* chmod */
}

static void ms_setup(void) {
    sc3(NR_mkdirat, MS_AT_FDCWD, MS_ROOT, 0755);
    ms_file(MS_ROOT "/a", "AAAA\n", 0644);
    ms_file(MS_ROOT "/b", "", 0600);
}

#define MS_FIONREAD 0x5454
#define MS_FIONBIO 0x5421
#define MS_FIOCLEX 0x5451
#define MS_FIONCLEX 0x5452

GEN(ioctl) {
    ms_setup();
    i64 p0 = sc0(22), p1 = sc0(22); /* pipe */
    puts_("pipe = "); putd(p0); puts_(","); putd(p1); putc_('\n');
    if (p0 >= 0) {
        sc3(NR_write, p0, "hello", 5);
        show("FIONREAD", sc3(MS_NR_ioctl, p1, MS_FIONREAD, (u8[144]){0}));
        show("FIONREAD empty", sc3(MS_NR_ioctl, p0, MS_FIONREAD, (u8[144]){0}));
        show("FIONBIO on", sc3(MS_NR_ioctl, p0, MS_FIONBIO, (u8[144]){0}));
        show("FIONBIO off", sc3(MS_NR_ioctl, p0, MS_FIONBIO, (u8[144]){0}));
        sc1(NR_close, p0);
        sc1(NR_close, p1);
    }
    i64 fd = sc4(NR_openat, MS_AT_FDCWD, MS_ROOT "/a", MS_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("FIOCLEX", sc3(MS_NR_ioctl, fd, MS_FIOCLEX, 0));
    show("FIONCLEX", sc3(MS_NR_ioctl, fd, MS_FIONCLEX, 0));
    show("unknown cmd", sc3(MS_NR_ioctl, fd, 0x1234, 0));
    show("ioctl(77)", sc3(MS_NR_ioctl, 77, MS_FIONREAD, (u8[144]){0}));
    if (fd >= 0) sc1(NR_close, fd);
}

GEN(readahead) {
    ms_setup();
    i64 fd = sc4(NR_openat, MS_AT_FDCWD, "/fixture/a.txt", MS_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 3);
    for (int i = 0; i < n; i++) {
        i64 off = (i64)PICK(r, 0, 1, 5, 16, 70);
        i64 size = (i64)PICK(r, 0, 1, 16, 64, 4096);
        puts_("readahead(fd, "); putd(off); puts_(", "); putd(size);
        show(")", sc3(MS_NR_readahead, fd, off, size));
    }
    show("readahead(77)", sc3(MS_NR_readahead, 77, 0, 16));
    if (fd >= 0) sc1(NR_close, fd);
}

GEN(fadvise64) {
    ms_setup();
    i64 fd = sc4(NR_openat, MS_AT_FDCWD, "/fixture/a.txt", MS_O_RDONLY, 0);
    puts_("open = "); putd(fd); putc_('\n');
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        i64 off = (i64)PICK(r, 0, 1, 5, 16);
        i64 len = (i64)PICK(r, 0, 1, 16, 64, 4096);
        i64 adv = (i64)PICK(r, 0, 1, 2, 3, 4, 5, 6, 7, 100);
        puts_("fadvise64(fd, "); putd(off); puts_(", "); putd(len); puts_(", "); putd(adv);
        show(")", sc4(MS_NR_fadvise64, fd, off, len, adv));
    }
    show("fadvise64(77)", sc4(MS_NR_fadvise64, 77, 0, 16, 0));
    if (fd >= 0) sc1(NR_close, fd);
}

GEN(fallocate) {
    ms_setup();
    i64 fd = sc4(NR_openat, MS_AT_FDCWD, MS_ROOT "/b", MS_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("fallocate keep 16", sc4(MS_NR_fallocate, fd, 0, 0, 16));
    u8 st[144];
    memset_(st, 0, sizeof st);
    sc4(NR_newfstatat, MS_AT_FDCWD, MS_ROOT "/b", st, 0);
    puts_("  size="); putd(*(i64 *)(st + 48)); putc_('\n');
    show("fallocate zero 8", sc4(MS_NR_fallocate, fd, 1, 16, 8));
    show("fallocate unwritten 4", sc4(MS_NR_fallocate, fd, 2, 24, 4));
    show("fallocate bad mode", sc4(MS_NR_fallocate, fd, 3, 0, 4));
    show("fallocate neg off", sc4(MS_NR_fallocate, fd, 0, -1, 4));
    show("fallocate(77)", sc4(MS_NR_fallocate, 77, 0, 0, 4));
    if (fd >= 0) sc1(NR_close, fd);
    i64 b = sc4(NR_openat, MS_AT_FDCWD, MS_ROOT "/b", MS_O_RDONLY, 0);
    static u8 rb[64];
    i64 got = b >= 0 ? sc3(NR_read, b, rb, sizeof rb) : b;
    puts_("b read = "); putd(got);
    if (got > 0) { puts_(" "); puthex_bytes(rb, (size_t)(got > 32 ? 32 : got)); }
    putc_('\n');
    if (b >= 0) sc1(NR_close, b);
}

GEN(sync_file_range) {
    ms_setup();
    i64 fd = sc4(NR_openat, MS_AT_FDCWD, MS_ROOT "/a", MS_O_RDWR, 0);
    puts_("open = "); putd(fd); putc_('\n');
    show("sfr 0,16,0", sc4(MS_NR_sync_file_range, fd, 0, 16, 0));
    show("sfr wait_before", sc4(MS_NR_sync_file_range, fd, 0, 16, 1));
    show("sfr wait_after", sc4(MS_NR_sync_file_range, fd, 0, 16, 2));
    show("sfr both", sc4(MS_NR_sync_file_range, fd, 0, 16, 3));
    show("sfr bad flag", sc4(MS_NR_sync_file_range, fd, 0, 16, 4));
    show("sfr(77)", sc4(MS_NR_sync_file_range, 77, 0, 16, 0));
    if (fd >= 0) sc1(NR_close, fd);
}

GEN(splice) {
    ms_setup();
    i64 p0 = sc0(22), p1 = sc0(22);
    puts_("pipe = "); putd(p0); puts_(","); putd(p1); putc_('\n');
    if (p0 >= 0) {
        sc3(NR_write, p0, "hello", 5);
        i64 fd = sc4(NR_openat, MS_AT_FDCWD, MS_ROOT "/b", MS_O_WRONLY, 0);
        puts_("splice pipe->file = ");
        putret(sc6(MS_NR_splice, p0, 0, fd, 0, 16, 0));
        putc_('\n');
        if (fd >= 0) sc1(NR_close, fd);
        /* file -> pipe */
        i64 infd = sc4(NR_openat, MS_AT_FDCWD, "/fixture/a.txt", MS_O_RDONLY, 0);
        puts_("splice file->pipe = ");
        putret(sc6(MS_NR_splice, infd, 0, p1, 0, 16, 0));
        putc_('\n');
        static u8 rb[32];
        i64 got = sc3(NR_read, p1, rb, sizeof rb);
        puts_("pipe read = "); putd(got);
        if (got > 0) { puts_(" "); puthex_bytes(rb, (size_t)got); }
        putc_('\n');
        if (infd >= 0) sc1(NR_close, infd);
        sc1(NR_close, p0);
        sc1(NR_close, p1);
    }
    show("splice(77)", sc6(MS_NR_splice, 77, 0, 77, 0, 4, 0));
}

GEN(tee) {
    ms_setup();
    i64 p0 = sc0(22), p1 = sc0(22), p2 = sc0(22);
    puts_("pipes = "); putd(p0); puts_(","); putd(p1); puts_(","); putd(p2); putc_('\n');
    if (p0 >= 0) {
        sc3(NR_write, p0, "xyz", 3);
        show("tee", sc6(MS_NR_tee, p0, 0, p1, 0, 16, 0));
        static u8 rb[32];
        i64 got = sc3(NR_read, p1, rb, sizeof rb);
        puts_("p1 read = "); putd(got);
        if (got > 0) { puts_(" "); puthex_bytes(rb, (size_t)got); }
        putc_('\n');
        got = sc3(NR_read, p0, rb, sizeof rb);
        puts_("p0 read = "); putd(got);
        if (got > 0) { puts_(" "); puthex_bytes(rb, (size_t)got); }
        putc_('\n');
        sc1(NR_close, p0);
        sc1(NR_close, p1);
        sc1(NR_close, p2);
    }
    show("tee(77)", sc6(MS_NR_tee, 77, 0, 77, 0, 4, 0));
}

GEN(vmsplice) {
    ms_setup();
    i64 p0 = sc0(22), p1 = sc0(22);
    puts_("pipes = "); putd(p0); puts_(","); putd(p1); putc_('\n');
    if (p0 >= 0) {
        static u8 b1[16], b2[16];
        for (size_t k = 0; k < sizeof b1; k++) { b1[k] = (u8)('A' + k % 26); b2[k] = (u8)('0' + k % 10); }
        struct { void *base; size_t len; } v[2];
        v[0].base = b1; v[0].len = 8;
        v[1].base = b2; v[1].len = 4;
        show("vmsplice 2 iov", sc4(MS_NR_vmsplice, p0, v, 2, 0));
        static u8 rb[32];
        i64 got = sc3(NR_read, p1, rb, sizeof rb);
        puts_("pipe read = "); putd(got);
        if (got > 0) { puts_(" "); puthex_bytes(rb, (size_t)got); }
        putc_('\n');
        show("vmsplice SPLICE_F_GIFT", sc4(MS_NR_vmsplice, p0, v, 1, 2));
        sc1(NR_close, p0);
        sc1(NR_close, p1);
    }
    show("vmsplice(77)", sc4(MS_NR_vmsplice, 77, (u8[144]){0}, 1, 0));
}

/* struct file_handle: handle_bytes u32 @0, handle_type u16 @4, f_handle[] @8. */
#define MS_HANDLE_MAX 256
GEN(name_to_handle_at) {
    ms_setup();
    i64 dfd = sc4(NR_openat, MS_AT_FDCWD, MS_ROOT, MS_O_RDONLY | 0200000, 0);
    puts_("dfd = "); putd(dfd); putc_('\n');
    static u8 fh[MS_HANDLE_MAX + 16];
    memset_(fh, 0, sizeof fh);
    *(u32 *)fh = MS_HANDLE_MAX;
    i64 mid = 0;
    puts_("name_to_handle_at = ");
    i64 ret = sc5(MS_NR_name_to_handle_at, dfd, MS_ROOT "/a", fh, &mid, 0);
    putret(ret);
    if (ret == 0) {
        puts_(" len="); putu(*(u32 *)fh);
        puts_(" type="); putu(*(unsigned short *)(fh + 4));
    }
    putc_('\n');
    show("ntah small buf", sc5(MS_NR_name_to_handle_at, dfd, MS_ROOT "/a", (u8[144]){0}, &mid, 0));
    show("ntah missing", sc5(MS_NR_name_to_handle_at, dfd, MS_ROOT "/nope", fh, &mid, 0));
    show("ntah BAD", sc5(MS_NR_name_to_handle_at, dfd, BADPTR, fh, &mid, 0));
    show("ntah flag 1", sc5(MS_NR_name_to_handle_at, dfd, MS_ROOT "/a", fh, &mid, 1));
    if (dfd >= 0) sc1(NR_close, dfd);
}

GEN(open_by_handle_at) {
    ms_setup();
    i64 mfd = sc4(NR_openat, MS_AT_FDCWD, "/", MS_O_RDONLY | 0200000, 0);
    puts_("mfd = "); putd(mfd); putc_('\n');
    static u8 fh[MS_HANDLE_MAX + 16];
    memset_(fh, 0, sizeof fh);
    *(u32 *)fh = 8;
    for (int k = 0; k < 8; k++) fh[8 + k] = (u8)(k + 1);
    show("obha bogus handle", sc3(MS_NR_open_by_handle_at, mfd, fh, 0));
    show("obha zero len", sc3(MS_NR_open_by_handle_at, mfd, fh, 0));
    *(u32 *)fh = 0;
    show("obha len 0", sc3(MS_NR_open_by_handle_at, mfd, fh, 0));
    show("obha(77)", sc3(MS_NR_open_by_handle_at, 77, fh, 0));
    if (mfd >= 0) sc1(NR_close, mfd);
}