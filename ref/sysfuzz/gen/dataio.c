/* Data-path syscalls: ioctl, readahead, fadvise64, fallocate, sync_file_range,
 * splice, tee, vmsplice, name_to_handle_at, open_by_handle_at.
 * The fixture tree the harness puts in the initramfs:
 *   /fixture/a.txt  /fixture/b.bin  /fixture/empty  /fixture/link -> a.txt
 *   /fixture/dir/{x,y,sub/}   /scratch/ (empty, writable)
 * Only return values, errno names, byte counts and fd numbers are printed;
 * addresses, times, inode numbers, device numbers and anything else that can
 * differ between runs are never printed. */
#define O_RDONLY 0
#define O_WRONLY 1
#define O_RDWR 2
#define O_CREAT 0100
#define O_TRUNC 01000
#define O_NONBLOCK 04000
#define AT_FDCWD -100
#define AT_EMPTY_PATH 0x1000
#define FIONREAD 0x541B
#define FIOCLEX 0x5451
#define FIONCLEX 0x5452
#define TIOCGWINSZ 0x5413
#define SPLICE_F_MOVE 1
#define SPLICE_F_MORE 2
#define SPLICE_F_NONBLOCK 4
#define SPLICE_F_GIFT 8
#define FALLOC_KEEP_SIZE 0x01
#define FALLOC_PUNCH_HOLE 0x02
#define FALLOC_ZERO_RANGE 0x40
#define SFR_WAIT_BEFORE 1
#define SFR_WAIT_AFTER 2
#define SFR_WRITE 4

#define NR_ioctl 16
#define NR_readahead 187
#define NR_fadvise64 221
#define NR_splice 275
#define NR_tee 276
#define NR_sync_file_range 277
#define NR_vmsplice 278
#define NR_fallocate 285
#define NR_name_to_handle_at 303
#define NR_open_by_handle_at 304
#define NR_open_tree 428

struct dio_iov { void *base; size_t len; };
struct dio_winsize { unsigned short row, col, xpixel, ypixel; };
struct dio_handle { i32 handle_bytes; i32 handle_type; u8 f_handle[64]; };

static const char *const DIO_PATHS[] = {
    "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty", "/fixture/dir", "/dev/console",
};
#define NDIO_PATHS (sizeof DIO_PATHS / sizeof DIO_PATHS[0])
static const char *dio_anypath(rng_t *r) { return DIO_PATHS[below(r, NDIO_PATHS)]; }

static unsigned dio_seq;
static void dio_scratch_name(char *nm) {
    static const char pre[] = "/scratch/d";
    size_t k = 0;
    while (pre[k]) { nm[k] = pre[k]; k++; }
    unsigned v = dio_seq++;
    nm[k++] = (char)('0' + v % 10);
    if (v >= 10) nm[k++] = (char)('0' + (v / 10) % 10);
    nm[k] = 0;
}

static void dio_fill(u8 *b, size_t n) { for (size_t i = 0; i < n; i++) b[i] = (u8)(i * 7 + 1); }

static void dio_hex(const char *label, i64 n, const u8 *b) {
    puts_(label);
    if (n >= 0) { if (n > 16) n = 16; if (n > 0) puthex_bytes(b, (size_t)n); }
    else putret(n);
    putc_('\n');
}

GEN(ioctl) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = dio_anypath(r);
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY, 0);
        puts_("ioctl(\""); puts_(p); puts_("\") ");
        u64 cmd = PICK(r, FIONREAD, FIOCLEX, FIONCLEX, TIOCGWINSZ, 0xdeadbeef);
        putx(cmd);
        struct dio_winsize ws; memset_(&ws, 0, sizeof ws);
        u32 nread = 0;
        int bad = chance(r, 8);
        i64 ret;
        if (cmd == FIONREAD) ret = bad ? sc3(NR_ioctl, fd, cmd, BADPTR) : sc3(NR_ioctl, fd, cmd, &nread);
        else if (cmd == TIOCGWINSZ) ret = bad ? sc3(NR_ioctl, fd, cmd, BADPTR) : sc3(NR_ioctl, fd, cmd, &ws);
        else ret = sc3(NR_ioctl, fd, cmd, 0);
        puts_(" = "); putret(ret); putc_('\n');
        if (ret == 0 && cmd == FIONREAD) { puts_("count = "); putu(nread); putc_('\n'); }
        if (ret == 0 && cmd == TIOCGWINSZ) {
            puts_("winsize "); putu(ws.row); putc_('x'); putu(ws.col); putc_(' '); putu(ws.xpixel); putc_('x'); putu(ws.ypixel); putc_('\n');
        }
        if (cmd == FIOCLEX && ret == 0) { show("ioctl(FIONCLEX)", sc3(NR_ioctl, fd, FIONCLEX, 0)); }
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("ioctl(77, FIOCLEX, 0)", sc3(NR_ioctl, 77, FIOCLEX, 0));
    {
        i64 f = sc4(NR_openat, AT_FDCWD, "/fixture/b.bin", O_RDONLY, 0);
        puts_("var open fd="); putd(f); puts_(" FIONCLEX(0)="); putret(sc3(NR_ioctl, f, FIONCLEX, 0)); putc_('\n');
        u32 x = 0;
        puts_("var FIONCLEX(&x)="); putret(sc3(NR_ioctl, f, FIONCLEX, &x)); putc_('\n');
        puts_("var FIOCLEX(0)="); putret(sc3(NR_ioctl, f, FIOCLEX, 0)); putc_('\n');
        int p[2];
        if (sc2(NR_pipe2, p, 0) == 0) {
            puts_("var pipe FIONCLEX(0)="); putret(sc3(NR_ioctl, p[0], FIONCLEX, 0)); putc_('\n');
            show("var close", sc1(NR_close, p[0]));
            show("var close", sc1(NR_close, p[1]));
        }
        i64 g = sc4(NR_openat, AT_FDCWD, "/dev/null", O_RDONLY, 0);
        if (g >= 0) {
            puts_("var devnull FIONCLEX(0)="); putret(sc3(NR_ioctl, g, FIONCLEX, 0)); putc_('\n');
            show("var close", sc1(NR_close, g));
        }
        if (f >= 0) show("var close", sc1(NR_close, f));
    }
}

GEN(readahead) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = DIO_PATHS[below(r, 3)];
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY, 0);
        u64 off = PICK(r, 0, 1, 64, 255, 256, 4096, 0x7fffffff, ~0ULL);
        u64 len = PICK(r, 0, 1, 64, 256, 4096, 0x100000, ~0ULL);
        puts_("readahead(fd, "); putd((i64)off); puts_(", "); putd((i64)len);
        puts_(") = "); putret(sc3(NR_readahead, fd, off, len)); putc_('\n');
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    int fds[2];
    if (sc2(NR_pipe2, fds, 0) == 0) {
        show("readahead(pipe)", sc3(NR_readahead, fds[0], 0, 0));
        show("close", sc1(NR_close, fds[0]));
        show("close", sc1(NR_close, fds[1]));
    }
    if (chance(r, 30)) show("readahead(77, 0, 0)", sc3(NR_readahead, 77, 0, 0));
}

GEN(fadvise64) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = dio_anypath(r);
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY, 0);
        u64 adv = PICK(r, 0, 1, 2, 3, 4, 5, 6, 99, 0x1000);
        u64 off = PICK(r, 0, 1, 64, 256, 4096, ~0ULL);
        u64 len = PICK(r, 0, 1, 64, 256, 4096, 0x100000, ~0ULL);
        puts_("fadvise64(fd, "); putd((i64)off); puts_(", "); putd((i64)len); puts_(", "); putu(adv);
        puts_(") = "); putret(sc4(NR_fadvise64, fd, off, len, adv)); putc_('\n');
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("fadvise64(77, 0, 0, 0)", sc4(NR_fadvise64, 77, 0, 0, 0));
}

GEN(fallocate) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        char nm[24]; dio_scratch_name(nm);
        i64 fd = sc4(NR_openat, AT_FDCWD, nm, O_RDWR | O_CREAT | O_TRUNC, 0644);
        puts_("fallocate(\""); puts_(nm); puts_("\")");
        u8 msg[64]; dio_fill(msg, 64);
        show("fill", sc3(NR_write, fd, msg, 64));
        u64 mode = PICK(r, 0, FALLOC_KEEP_SIZE, FALLOC_PUNCH_HOLE, FALLOC_PUNCH_HOLE | FALLOC_KEEP_SIZE,
                        FALLOC_ZERO_RANGE, FALLOC_ZERO_RANGE | FALLOC_KEEP_SIZE, 0x100);
        u64 off = PICK(r, 0, 1, 64, 4096, 8192, 0x100000);
        u64 len = PICK(r, 0, 1, 64, 4096, 8192, 0x100000);
        puts_("fallocate(mode "); putx(mode); puts_(", "); putd((i64)off); puts_(", "); putd((i64)len);
        puts_(") = "); putret(sc4(NR_fallocate, fd, mode, off, len)); putc_('\n');
        char st[144]; memset_(st, 0, sizeof st);
        i64 sr = sc4(NR_newfstatat, AT_FDCWD, nm, st, 0);
        if (sr == 0) { puts_("size = "); putu(*(u64 *)(st + 48)); putc_('\n'); }
        else show("fstat", sr);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    int fds[2];
    if (sc2(NR_pipe2, fds, 0) == 0) {
        show("fallocate(pipe, 0, 0, 0)", sc4(NR_fallocate, fds[0], 0, 0, 0));
        show("close", sc1(NR_close, fds[0])); show("close", sc1(NR_close, fds[1]));
    }
    i64 dirfd = sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY, 0);
    if (dirfd >= 0) { show("fallocate(dir, 0, 0, 0)", sc4(NR_fallocate, dirfd, 0, 0, 0)); show("close", sc1(NR_close, dirfd)); }
    if (chance(r, 30)) show("fallocate(77, 0, 0, 0)", sc4(NR_fallocate, 77, 0, 0, 0));
}

GEN(sync_file_range) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        char nm[24]; dio_scratch_name(nm);
        i64 fd = sc4(NR_openat, AT_FDCWD, nm, O_RDWR | O_CREAT | O_TRUNC, 0644);
        u8 msg[64]; dio_fill(msg, 64);
        show("fill", sc3(NR_write, fd, msg, 64));
        u64 flags = PICK(r, 0, SFR_WAIT_BEFORE, SFR_WAIT_AFTER, SFR_WRITE,
                         SFR_WAIT_BEFORE | SFR_WAIT_AFTER, SFR_WAIT_BEFORE | SFR_WRITE,
                         SFR_WAIT_AFTER | SFR_WRITE, SFR_WAIT_BEFORE | SFR_WAIT_AFTER | SFR_WRITE, 8, 0x100);
        u64 off = PICK(r, 0, 1, 64, 256, 4096, ~0ULL);
        u64 len = PICK(r, 0, 1, 64, 256, 4096, 0x100000, ~0ULL);
        puts_("sync_file_range(fd, "); putd((i64)off); puts_(", "); putd((i64)len); puts_(", "); putx(flags);
        puts_(") = "); putret(sc4(NR_sync_file_range, fd, off, len, flags)); putc_('\n');
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("sync_file_range(77, 0, 0, 0)", sc4(NR_sync_file_range, 77, 0, 0, 0));
}

GEN(splice) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int a[2], b[2];
        i64 pa = sc2(NR_pipe2, a, O_NONBLOCK);
        i64 pb = sc2(NR_pipe2, b, O_NONBLOCK);
        if (pa < 0 || pb < 0) { show("pipe2", pa < 0 ? pa : pb); continue; }
        u8 msg[64]; dio_fill(msg, 64);
        show("fill A", sc3(NR_write, a[1], msg, 32));
        const char *fp = DIO_PATHS[below(r, 3)];
        i64 src = sc4(NR_openat, AT_FDCWD, fp, O_RDONLY, 0);
        char nm[24]; dio_scratch_name(nm);
        i64 dst = sc4(NR_openat, AT_FDCWD, nm, O_RDWR | O_CREAT | O_TRUNC, 0644);
        int dir = (int)below(r, 5);
        u64 fl = PICK(r, 0, SPLICE_F_MOVE, SPLICE_F_MORE, SPLICE_F_NONBLOCK, SPLICE_F_GIFT,
                      SPLICE_F_MOVE | SPLICE_F_MORE, SPLICE_F_NONBLOCK | SPLICE_F_GIFT, 0x100);
        u64 len = PICK(r, 1, 16, 32, 64, 4096);
        i64 offv = (i64)PICK(r, 0, 0, 8);
        i64 *po = chance(r, 10) ? BADPTR : (chance(r, 30) ? &offv : NULL);
        i64 *qo = chance(r, 10) ? BADPTR : (chance(r, 30) ? &offv : NULL);
        i64 ret;
        if (dir == 4) show("fill B", sc3(NR_write, b[1], msg, 16));
        puts_("splice(dir "); putu(dir); puts_(" fl "); putx(fl); puts_(" len "); putu(len);
        puts_(", off_in "); if (po == BADPTR) puts_("BAD"); else if (po) puts_("&v"); else puts_("NULL");
        puts_(", off_out "); if (qo == BADPTR) puts_("BAD"); else if (qo) puts_("&v"); else puts_("NULL");
        if (dir == 0) ret = sc6(NR_splice, src, (i64)po, a[1], (i64)qo, len, fl);
        else if (dir == 1) ret = sc6(NR_splice, a[0], (i64)po, dst, (i64)qo, len, fl);
        else if (dir == 2) ret = sc6(NR_splice, a[0], (i64)po, b[1], (i64)qo, len, fl);
        else if (dir == 3) ret = sc6(NR_splice, src, (i64)po, a[1], (i64)qo, len, fl);
        else ret = sc6(NR_splice, b[0], (i64)po, a[1], (i64)qo, len, fl);
        puts_(") = "); putret(ret); putc_('\n');
        if (dir == 0 || dir == 3 || dir == 4) {
            u8 rb[64]; i64 nr = sc3(NR_read, a[0], rb, 48);
            dio_hex("read A", nr, rb);
        } else if (dir == 2) {
            u8 rb[64]; i64 nr = sc3(NR_read, b[0], rb, 48);
            dio_hex("read B", nr, rb);
        } else if (dst >= 0) {
            show("lseek", sc3(NR_lseek, dst, 0, 0));
            u8 rb[64]; i64 nr = sc3(NR_read, dst, rb, 48);
            dio_hex("read dst", nr, rb);
        }
        if (src >= 0) show("close", sc1(NR_close, src));
        if (dst >= 0) show("close", sc1(NR_close, dst));
        show("close", sc1(NR_close, a[0])); show("close", sc1(NR_close, a[1]));
        show("close", sc1(NR_close, b[0])); show("close", sc1(NR_close, b[1]));
    }
    int a[2];
    if (sc2(NR_pipe2, a, O_NONBLOCK) == 0) {
        i64 dirfd = sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY, 0);
        if (dirfd >= 0) {
            show("splice(dir->pipe)", sc6(NR_splice, dirfd, 0, a[1], 0, 16, 0));
            show("close", sc1(NR_close, dirfd));
        }
        show("splice(pipe->dir?)", sc6(NR_splice, a[0], 0, dirfd, 0, 16, 0));
        show("close", sc1(NR_close, a[0])); show("close", sc1(NR_close, a[1]));
    }
    if (chance(r, 30)) show("splice(77, NULL, 78, NULL, 4, 0)", sc6(NR_splice, 77, 0, 78, 0, 4, 0));
}

GEN(tee) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int a[2], b[2];
        i64 pa = sc2(NR_pipe2, a, O_NONBLOCK);
        i64 pb = sc2(NR_pipe2, b, O_NONBLOCK);
        if (pa < 0 || pb < 0) { show("pipe2", pa < 0 ? pa : pb); continue; }
        u8 msg[64]; dio_fill(msg, 64);
        show("fill A", sc3(NR_write, a[1], msg, 32));
        u64 fl = PICK(r, 0, SPLICE_F_MORE, SPLICE_F_NONBLOCK, SPLICE_F_GIFT, 0x100);
        u64 len = PICK(r, 1, 16, 32, 64, 4096);
        int same = chance(r, 10);
        puts_("tee(A->"); if (same) puts_("A"); else puts_("B");
        puts_(" len "); putu(len); puts_(" fl "); putx(fl);
        i64 ret = sc4(NR_tee, a[0], same ? a[0] : b[1], len, fl);
        puts_(") = "); putret(ret); putc_('\n');
        if (!same) { u8 rb[64]; i64 nr = sc3(NR_read, b[0], rb, 48); dio_hex("read B", nr, rb); }
        u8 ra[64]; i64 na = sc3(NR_read, a[0], ra, 48); dio_hex("read A", na, ra);
        show("close", sc1(NR_close, a[0])); show("close", sc1(NR_close, a[1]));
        show("close", sc1(NR_close, b[0])); show("close", sc1(NR_close, b[1]));
    }
    if (chance(r, 30)) show("tee(77, 78, 4, 0)", sc4(NR_tee, 77, 78, 4, 0));
}

GEN(vmsplice) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int a[2];
        i64 pa = sc2(NR_pipe2, a, O_NONBLOCK);
        if (pa < 0) { show("pipe2", pa); continue; }
        u8 m1[64], m2[64]; dio_fill(m1, 64); dio_fill(m2, 64);
        struct dio_iov iov[4];
        iov[0].base = m1; iov[0].len = 16 + (size_t)below(r, 48);
        iov[1].base = m2; iov[1].len = 8 + (size_t)below(r, 56);
        iov[2].base = m1; iov[2].len = 32;
        iov[3].base = m2; iov[3].len = 16;
        unsigned nr = (unsigned)PICK(r, 0, 1, 2, 3, 4);
        u64 fl = PICK(r, 0, SPLICE_F_GIFT, SPLICE_F_MORE, SPLICE_F_GIFT | SPLICE_F_MORE, SPLICE_F_NONBLOCK, 0x100);
        int bad = chance(r, 8);
        const void *ip = bad ? BADPTR : (const void *)iov;
        puts_("vmsplice(nr "); putu(nr); puts_(" fl "); putx(fl); if (bad) puts_(" BADPTR");
        puts_(") = "); putret(sc4(NR_vmsplice, a[1], ip, nr, fl)); putc_('\n');
        u8 rb[96]; i64 nrd = sc3(NR_read, a[0], rb, 96);
        dio_hex("read", nrd, rb);
        show("close", sc1(NR_close, a[0])); show("close", sc1(NR_close, a[1]));
    }
    i64 fd = sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0);
    if (fd >= 0) {
        u8 m[8]; dio_fill(m, 8);
        struct dio_iov iov; iov.base = m; iov.len = 8;
        show("vmsplice(file)", sc4(NR_vmsplice, fd, &iov, 1, 0));
        show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("vmsplice(77, NULL, 0, 0)", sc4(NR_vmsplice, 77, 0, 0, 0));
}

GEN(name_to_handle_at) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        static const char *const hp[] = {
            "/fixture/a.txt", "/fixture/dir", "/fixture", "/", "/missing", "/fixture/link",
        };
        const char *p = hp[below(r, 6)];
        i64 dfd = chance(r, 15) ? sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY, 0) : AT_FDCWD;
        struct dio_handle fh; memset_(&fh, 0, sizeof fh);
        fh.handle_bytes = 64;
        i32 mid = 0;
        u64 fl = PICK(r, 0, AT_EMPTY_PATH);
        int bad = chance(r, 8);
        puts_("name_to_handle_at("); if (dfd == AT_FDCWD) puts_("AT_FDCWD"); else putd(dfd);
        putc_('"'); if (!bad) puts_(p); else puts_("BAD"); putc_('"');
        puts_(", fh, &mid "); putx(fl); if (bad) puts_(" BADPTR");
        puts_(") = ");
        i64 ret;
        if (bad) ret = sc5(NR_name_to_handle_at, dfd, p, BADPTR, &mid, fl);
        else ret = sc5(NR_name_to_handle_at, dfd, p, &fh, &mid, fl);
        putret(ret); putc_('\n');
        if (ret == 0) {
            puts_("handle_bytes = "); putd(fh.handle_bytes);
            puts_(" handle_type = "); putd(fh.handle_type); putc_('\n');
            i64 nb = fh.handle_bytes; if (nb < 0) nb = 0; if (nb > 24) nb = 24;
            i64 foff = nb >= 4 ? 4 : 0;
            puts_("f_handle = "); puthex_bytes(fh.f_handle + foff, (size_t)(nb - foff)); putc_('\n');
            puts_("mount_id = "); putd(mid); putc_('\n');
        }
        if (dfd != AT_FDCWD) show("close", sc1(NR_close, dfd));
    }
    if (chance(r, 30)) {
        struct dio_handle fh; memset_(&fh, 0, sizeof fh); fh.handle_bytes = 64;
        i32 mid = 0;
        show("name_to_handle_at(77, \"x\")", sc5(NR_name_to_handle_at, 77, "x", &fh, &mid, 0));
    }
}

GEN(open_by_handle_at) {
    i64 mfd = sc3(NR_open_tree, AT_FDCWD, "/", 0);
    show("open_tree(/)", mfd);
    if (mfd >= 0) {
        struct dio_handle fh; memset_(&fh, 0, sizeof fh); fh.handle_bytes = 64;
        i32 mid = 0;
        i64 nr = sc5(NR_name_to_handle_at, AT_FDCWD, "/fixture", &fh, &mid, 0);
        show("name_to_handle_at(/fixture)", nr);
        if (nr == 0) {
            i64 fd = sc3(NR_open_by_handle_at, mfd, &fh, 0);
            show("open_by_handle_at(real)", fd);
            if (fd >= 0) show("close", sc1(NR_close, fd));
        }
        struct dio_handle jf; memset_(&jf, 0, sizeof jf);
        jf.handle_bytes = 16; jf.handle_type = 0; jf.f_handle[0] = 1; jf.f_handle[1] = 2;
        show("open_by_handle_at(junk)", sc3(NR_open_by_handle_at, mfd, &jf, 0));
        show("open_by_handle_at(junk, EMPTY_PATH)", sc3(NR_open_by_handle_at, mfd, &jf, AT_EMPTY_PATH));
        show("close", sc1(NR_close, mfd));
    }
    i64 fd = sc4(NR_openat, AT_FDCWD, "/fixture/a.txt", O_RDONLY, 0);
    if (fd >= 0) {
        struct dio_handle jf; memset_(&jf, 0, sizeof jf); jf.handle_bytes = 8;
        show("open_by_handle_at(file fd)", sc3(NR_open_by_handle_at, fd, &jf, 0));
        show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("open_by_handle_at(77, NULL, 0)", sc3(NR_open_by_handle_at, 77, 0, 0));
}