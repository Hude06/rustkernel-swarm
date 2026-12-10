/* File-system syscalls against the fixture tree the harness puts in the initramfs:
 *   /fixture/a.txt  /fixture/b.bin  /fixture/empty  /fixture/link -> a.txt
 *   /fixture/dir/{x,y,sub/}   /scratch/ (empty, writable)
 * Inode numbers, devices, times and block counts are never printed. */
#define AT_FDCWD -100
#define O_RDONLY 0
#define O_WRONLY 1
#define O_RDWR 2
#define O_CREAT 0100
#define O_EXCL 0200
#define O_TRUNC 01000
#define O_APPEND 02000
#define O_DIRECTORY 0200000
#define O_NOFOLLOW 0400000
#define AT_SYMLINK_NOFOLLOW 0x100
#define AT_EMPTY_PATH 0x1000

static const char *const PATHS[] = {
    "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty", "/fixture/link", "/fixture/dir", "/fixture/dir/x",
    "/fixture/dir/sub", "/fixture", "/", "/missing", "/fixture/a.txt/x", "", "fixture/a.txt", "/fixture//dir/../a.txt",
    "/scratch",
};
#define NPATHS (sizeof PATHS / sizeof PATHS[0])
static const char *anypath(rng_t *r) { return PATHS[below(r, NPATHS)]; }

static unsigned scratch_seq;

GEN(openat) {
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        const char *p; char nm[32];
        if (chance(r, 25)) {
            const char *b = "/scratch/f"; size_t k = 0;
            while (b[k]) { nm[k] = b[k]; k++; }
            nm[k++] = (char)('a' + below(r, 4)); nm[k] = 0; p = nm;
        } else p = anypath(r);
        u64 fl = PICK(r, O_RDONLY, O_WRONLY, O_RDWR, O_RDONLY | O_DIRECTORY, O_WRONLY | O_CREAT, O_RDWR | O_CREAT | O_EXCL,
                      O_WRONLY | O_TRUNC, O_RDONLY | O_NOFOLLOW, O_WRONLY | O_APPEND | O_CREAT, O_RDWR | O_DIRECTORY);
        u64 mode = PICK(r, 0644, 0600, 0777, 0);
        int bad = chance(r, 8);
        puts_("openat(AT_FDCWD, "); if (bad) puts_("BAD"); else { putc_('"'); puts_(p); putc_('"'); }
        puts_(", "); putx(fl); puts_(", "); putx(mode);
        i64 fd = bad ? sc4(NR_openat, AT_FDCWD, BADPTR, fl, mode) : sc4(NR_openat, AT_FDCWD, p, fl, mode);
        show(")", fd);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("openat(77, \"x\")", sc4(NR_openat, 77, "x", 0, 0));
}

GEN(read) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = PATHS[below(r, 5)];
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY, 0);
        puts_("open "); puts_(p); show("", fd);
        if (fd < 0) continue;
        int reads = 1 + (int)below(r, 4);
        for (int k = 0; k < reads; k++) {
            u8 buf[96]; memset_(buf, 0xee, sizeof buf);
            size_t len = (size_t)PICK(r, 0, 1, 7, 16, 64, 96);
            int bad = chance(r, 10);
            if (bad && !len) len = 1;
            i64 got = bad ? sc3(NR_read, fd, BADPTR, len) : sc3(NR_read, fd, buf, len);
            puts_(bad ? "read(fd, BAD, " : "read(fd, buf, "); putu(len); puts_(") = "); putret(got);
            if (got > 0) { puts_(" "); puthex_bytes(buf, (size_t)got); }
            putc_('\n');
        }
        show("close", sc1(NR_close, fd));
    }
    show("read(77)", sc3(NR_read, 77, obuf, 1));
}

GEN(lseek) {
    i64 fd = sc4(NR_openat, AT_FDCWD, chance(r, 50) ? "/fixture/a.txt" : "/fixture/b.bin", O_RDONLY, 0);
    show("open", fd);
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 off = (i64)PICK(r, 0, 1, 5, 100, 255, 256, 4096, (u64)-1, (u64)-300, 0x7fffffffffffffffull);
        u64 wh = PICK(r, 0, 1, 2, 3, 4, 5);
        i64 f = chance(r, 10) ? 77 : fd;
        puts_("lseek("); puts_(f == fd ? "fd" : "77"); puts_(", "); putd(off); puts_(", "); putu(wh);
        show(")", sc3(NR_lseek, f, off, wh));
    }
    if (fd >= 0) show("close", sc1(NR_close, fd));
}

/* Entries are printed sorted: the order a directory lists in is not part of the contract. */
GEN(getdents64) {
    const char *p = PICK(r, 0, 1, 2, 3) == 0 ? "/fixture" : PICK(r, 0, 1) ? "/fixture/dir" : "/";
    i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY | O_DIRECTORY, 0);
    puts_("open "); puts_(p); show("", fd);
    if (fd < 0) return;
    static char names[64][40]; static u8 types[64]; int cnt = 0;
    for (int guard = 0; guard < 64; guard++) {
        static u8 buf[2048];
        size_t sz = (size_t)PICK(r, 280, 512, 2048, 8);
        i64 got = chance(r, 8) ? sc3(NR_getdents64, fd, BADPTR, sz) : sc3(NR_getdents64, fd, buf, sz);
        if (got <= 0 || sz < 24) { puts_("getdents64(fd, "); putu(sz); show(")", got); if (sz < 24 || got < 0) continue; break; }
        for (i64 off = 0; off < got;) {
            u8 *e = buf + off;
            unsigned short reclen = *(unsigned short *)(e + 16);
            const char *nm = (const char *)(e + 19);
            if (cnt < 64) {
                size_t L = strlen_(nm); if (L > 39) L = 39;
                for (size_t k = 0; k < L; k++) names[cnt][k] = nm[k];
                names[cnt][L] = 0; types[cnt] = e[18]; cnt++;
            }
            if (!reclen) break;
            off += reclen;
        }
    }
    for (int a = 0; a < cnt; a++)
        for (int b = a + 1; b < cnt; b++) {
            int c = 0; const char *x = names[a], *y = names[b];
            while (*x && *x == *y) { x++; y++; }
            c = (u8)*x - (u8)*y;
            if (c > 0) {
                char t[40]; for (int k = 0; k < 40; k++) { t[k] = names[a][k]; names[a][k] = names[b][k]; names[b][k] = t[k]; }
                u8 tt = types[a]; types[a] = types[b]; types[b] = tt;
            }
        }
    for (int a = 0; a < cnt; a++) { puts_("  "); puts_(names[a]); puts_(" type="); putu(types[a]); putc_('\n'); }
    show("close", sc1(NR_close, fd));
}

/* struct stat (x86-64): st_nlink @16, st_mode @24, st_uid @28, st_gid @32, st_size @48. */
GEN(newfstatat) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u8 st[144]; memset_(st, 0, sizeof st);
        const char *p = anypath(r);
        u64 fl = PICK(r, 0, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, 0x4000000);
        int bad = chance(r, 8);
        puts_("newfstatat(AT_FDCWD, \""); puts_(p); puts_(bad ? "\", BAD, " : "\", st, "); putx(fl);
        i64 ret = bad ? sc4(NR_newfstatat, AT_FDCWD, p, BADPTR, fl) : sc4(NR_newfstatat, AT_FDCWD, p, st, fl);
        show(")", ret);
        if (ret != 0) continue;
        u32 mode = *(u32 *)(st + 24);
        puts_("  mode="); putx(mode); puts_(" nlink="); putu(*(u64 *)(st + 16));
        puts_(" uid="); putu(*(u32 *)(st + 28)); puts_(" gid="); putu(*(u32 *)(st + 32));
        if ((mode & 0170000) == 0100000 || (mode & 0170000) == 0120000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
        putc_('\n');
    }
}

GEN(mkdirat) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        char p[40]; const char *b = "/scratch/d"; size_t k = 0;
        while (b[k]) { p[k] = b[k]; k++; }
        p[k++] = (char)('a' + below(r, 3)); p[k] = 0;
        const char *path = chance(r, 25) ? anypath(r) : p;
        u64 mode = PICK(r, 0755, 0700, 0777, 01777);
        puts_("mkdirat(AT_FDCWD, \""); puts_(path); puts_("\", "); putx(mode);
        show(")", sc3(NR_mkdirat, AT_FDCWD, path, mode));
    }
    show("mkdirat(\"/missing/x\")", sc3(NR_mkdirat, AT_FDCWD, "/missing/x", 0755));
}

static void show_cwd(rng_t *r) {
    char buf[64]; memset_(buf, 0, sizeof buf);
    size_t sz = (size_t)PICK(r, 64, 64, 64, 2, 1, 0);
    i64 ret = sc2(NR_getcwd, buf, sz);
    puts_("getcwd(buf, "); putu(sz); puts_(") = "); putret(ret);
    if (ret > 0) { puts_(" \""); puts_(buf); puts_("\""); }
    putc_('\n');
}

GEN(getcwd) {
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) show_cwd(r);
    show("getcwd(BAD, 64)", sc2(NR_getcwd, BADPTR, 64));
}

GEN(chdir) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = anypath(r);
        puts_("chdir(\""); puts_(p); show("\")", sc1(NR_chdir, p));
        char buf[64]; memset_(buf, 0, sizeof buf);
        i64 ret = sc2(NR_getcwd, buf, sizeof buf);
        puts_("  cwd="); if (ret > 0) puts_(buf); else putret(ret); putc_('\n');
    }
    show("chdir(BAD)", sc1(NR_chdir, BADPTR));
    show("chdir(\"/\")", sc1(NR_chdir, "/"));
}
