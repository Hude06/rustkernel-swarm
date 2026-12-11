/* File-metadata and directory syscalls against the same fixture tree as gen/fs.c:
 *   /fixture/a.txt  /fixture/b.bin  /fixture/empty  /fixture/link -> a.txt
 *   /fixture/dir/{x,y,sub/}   /scratch/ /tmp/ (writable)   /dev/{null,console}
 * Only return values, errno names and normalized metadata are printed: never
 * addresses, inode numbers, devices, times or block counts.  Mode, uid, gid and
 * sizes are printed after the call that sets them so the effect is checked too. */
#define STATX_TYPE        0x00000001
#define STATX_MODE        0x00000002
#define STATX_NLINK       0x00000004
#define STATX_UID         0x00000008
#define STATX_GID         0x00000010
#define STATX_ATIME       0x00000020
#define STATX_MTIME       0x00000040
#define STATX_CTIME       0x00000080
#define STATX_INO         0x00000100
#define STATX_SIZE        0x00000200
#define STATX_BLOCKS      0x00000400
#define STATX_BASIC_STATS 0x000007ff

static const char *const MPATHS[] = {
    "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty", "/fixture/link", "/fixture/dir", "/fixture/dir/x",
    "/fixture/dir/y", "/fixture/dir/sub", "/fixture", "/", "/missing", "/fixture/a.txt/x", "", "fixture/a.txt",
    "/scratch", "/tmp", "/dev", "/dev/null", "/dev/console",
};
#define NMPATHS (sizeof MPATHS / sizeof MPATHS[0])
static const char *manypath(rng_t *r) { return MPATHS[below(r, NMPATHS)]; }

/* stat a path (struct stat, as in gen/fs.c) and print its normalized metadata. */
static void statmeta(const char *p, u64 fl) {
    u8 st[144]; memset_(st, 0, sizeof st);
    i64 ret = sc4(NR_newfstatat, AT_FDCWD, p, st, fl);
    puts_("  stat");
    if (fl == AT_SYMLINK_NOFOLLOW) puts_("(nofo)");
    puts_(" = "); putret(ret);
    if (ret != 0) { putc_('\n'); return; }
    u32 mode = *(u32 *)(st + 24);
    puts_("  mode="); putx(mode);
    puts_(" uid="); putu(*(u32 *)(st + 28));
    puts_(" gid="); putu(*(u32 *)(st + 32));
    if ((mode & 0170000) == 0100000 || (mode & 0170000) == 0120000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    putc_('\n');
}

/* ---- chmod / fchmod: set the mode bits ---- */
GEN(chmod) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = manypath(r);
        u64 mode = PICK(r, 0644, 0600, 0777, 0755, 0, 04000, 02755);
        int bad = chance(r, 8);
        puts_("chmod(\""); puts_(p); puts_("\", "); putx(mode);
        i64 ret = bad ? sc2(NR_chmod, BADPTR, mode) : sc2(NR_chmod, p, mode);
        show("\")", ret);
        if (ret == 0 && !bad) statmeta(p, 0);
    }
    show("chmod(\"/missing\", 0644)", sc2(NR_chmod, "/missing", 0644));
    show("chmod(\"\", 0644)", sc2(NR_chmod, "", 0644));
}

GEN(fchmod) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = manypath(r);
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY, 0);
        u64 mode = PICK(r, 0644, 0600, 0777, 0);
        puts_("fchmod(fd, "); putx(mode); puts_(")  [open "); puts_(p); show("", fd);
        i64 ret = sc2(NR_fchmod, fd, mode);
        show("fchmod", ret);
        if (ret == 0 && fd >= 0) statmeta(p, 0);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    show("fchmod(77, 0644)", sc2(NR_fchmod, 77, 0644));
    show("fchmod(BADPTR, 0644)", sc2(NR_fchmod, BADPTR, 0644));
}

/* ---- chown / fchown / lchown: set the owner ---- */
GEN(chown) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = manypath(r);
        u64 uid = PICK(r, 0, 1, 1000, 65534, (u64)-1);
        u64 gid = PICK(r, 0, 1, 1000, 65534, (u64)-1);
        int bad = chance(r, 8);
        puts_("chown(\""); puts_(p); puts_("\", "); putd((i64)uid); puts_(", "); putd((i64)gid);
        i64 ret = bad ? sc3(NR_chown, BADPTR, uid, gid) : sc3(NR_chown, p, uid, gid);
        show("\")", ret);
        if (ret == 0 && !bad) statmeta(p, 0);
    }
    show("chown(\"/missing\", 0, 0)", sc3(NR_chown, "/missing", 0, 0));
}

GEN(fchown) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = manypath(r);
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY, 0);
        u64 uid = PICK(r, 0, 1000, 65534);
        u64 gid = PICK(r, 0, 1000, 65534);
        puts_("fchown(fd, "); putd((i64)uid); puts_(", "); putd((i64)gid); puts_(")  [open "); puts_(p); show("", fd);
        i64 ret = sc3(NR_fchown, fd, uid, gid);
        show("fchown", ret);
        if (ret == 0 && fd >= 0) statmeta(p, 0);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    show("fchown(77, 0, 0)", sc3(NR_fchown, 77, 0, 0));
}

GEN(lchown) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = manypath(r);
        u64 uid = PICK(r, 0, 1, 1000, 65534);
        u64 gid = PICK(r, 0, 1, 1000, 65534);
        puts_("lchown(\""); puts_(p); puts_("\", "); putd((i64)uid); puts_(", "); putd((i64)gid);
        i64 ret = sc3(NR_lchown, p, uid, gid);
        show("\")", ret);
        if (ret == 0) statmeta(p, AT_SYMLINK_NOFOLLOW);
    }
    show("lchown(\"/fixture/link\", 1000, 1000)", sc3(NR_lchown, "/fixture/link", 1000, 1000));
    statmeta("/fixture/link", AT_SYMLINK_NOFOLLOW);
    show("lchown(\"/missing\", 0, 0)", sc3(NR_lchown, "/missing", 0, 0));
}

/* ---- truncate / ftruncate: set the file size ---- */
GEN(truncate) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = manypath(r);
        i64 len = (i64)PICK(r, 0, 1, 5, 16, 70, 256, 4096, (u64)-1);
        int bad = chance(r, 8);
        puts_("truncate(\""); puts_(p); puts_("\", "); putd(len);
        i64 ret = bad ? sc2(NR_truncate, BADPTR, len) : sc2(NR_truncate, p, len);
        show("\")", ret);
        if (ret == 0 && !bad) statmeta(p, 0);
    }
    show("truncate(\"/missing\", 0)", sc2(NR_truncate, "/missing", 0));
}

GEN(ftruncate) {
    static const char *const WRITABLE[] = {
        "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty",
    };
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = WRITABLE[below(r, 3)];
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDWR, 0);
        i64 len = (i64)PICK(r, 0, 1, 16, 70, 256, 4096);
        puts_("ftruncate(fd, "); putd(len); puts_(")  [open "); puts_(p); show("", fd);
        i64 ret = sc2(NR_ftruncate, fd, len);
        show("ftruncate", ret);
        if (ret == 0 && fd >= 0) statmeta(p, 0);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    i64 dirfd = sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY, 0);
    if (dirfd >= 0) {
        show("ftruncate(dir, 0)", sc2(NR_ftruncate, dirfd, 0));
        show("close", sc1(NR_close, dirfd));
    }
    show("ftruncate(77, 0)", sc2(NR_ftruncate, 77, 0));
}

/* ---- fchdir: change the working directory by descriptor ---- */
GEN(fchdir) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = PICK(r, 0, 1, 2, 3) ? "/fixture/dir" : PICK(r, 0, 1) ? "/scratch" : "/fixture/dir/sub";
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY | O_DIRECTORY, 0);
        puts_("fchdir(fd)  [open "); puts_(p); show("", fd);
        i64 ret = sc1(NR_fchdir, fd);
        show("fchdir", ret);
        if (ret == 0) {
            char buf[64]; memset_(buf, 0, sizeof buf);
            i64 g = sc2(NR_getcwd, buf, sizeof buf);
            puts_("  cwd="); if (g > 0) puts_(buf); else putret(g); putc_('\n');
        }
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    show("fchdir(77)", sc1(NR_fchdir, 77));
    i64 dfd = sc4(NR_openat, AT_FDCWD, "/fixture", O_RDONLY | O_DIRECTORY, 0);
    show("fchdir(fixture fd)", sc1(NR_fchdir, dfd));
    if (dfd >= 0) { show("close", sc1(NR_close, dfd)); }
    show("chdir(\"/\")", sc1(NR_chdir, "/"));
}

/* ---- getdents: the legacy 16-byte-header directory reads ----
 * struct linux_dirent: d_ino @0, d_off @8, d_reclen @16, d_name @18, d_type @reclen-1.
 * Entries are printed sorted by name: directory order is not part of the contract. */
GEN(getdents) {
    const char *p = PICK(r, 0, 1, 2) == 0 ? "/fixture" : PICK(r, 0, 1) ? "/fixture/dir" : "/scratch";
    i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY | O_DIRECTORY, 0);
    puts_("open "); puts_(p); show("", fd);
    if (fd < 0) return;
    static char names[64][40]; static u8 types[64]; int cnt = 0;
    for (int guard = 0; guard < 64; guard++) {
        static u8 buf[2048];
        size_t sz = (size_t)PICK(r, 280, 512, 2048, 8);
        i64 got = chance(r, 8) ? sc3(NR_getdents, fd, BADPTR, sz) : sc3(NR_getdents, fd, buf, sz);
        if (got <= 0 || sz < 20) { puts_("getdents(fd, "); putu(sz); show(")", got); if (sz < 20 || got < 0) continue; break; }
        for (i64 off = 0; off < got;) {
            u8 *e = buf + off;
            unsigned short reclen = *(unsigned short *)(e + 16);
            const char *nm = (const char *)(e + 18);
            if (cnt < 64 && reclen > 19) {
                size_t L = strlen_(nm); if (L > 39) L = 39;
                for (size_t k = 0; k < L; k++) names[cnt][k] = nm[k];
                names[cnt][L] = 0; types[cnt] = e[reclen - 1]; cnt++;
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
    show("getdents(77, buf, 512)", sc3(NR_getdents, 77, obuf, 512));
}

/* ---- statx: the extended stat ----
 * struct statx: stx_nlink @16, stx_uid @20, stx_gid @24, stx_mode @28 (u16), stx_size @40.
 * Times, inode numbers and block counts are not printed. */
GEN(statx) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u8 sx[256]; memset_(sx, 0, sizeof sx);
        const char *p = manypath(r);
        u64 fl = PICK(r, 0, AT_SYMLINK_NOFOLLOW);
        u64 mask = PICK(r, STATX_BASIC_STATS | STATX_SIZE, STATX_MODE | STATX_NLINK | STATX_UID | STATX_GID | STATX_SIZE,
                        STATX_BASIC_STATS | STATX_SIZE, STATX_MODE);
        int bad = chance(r, 8);
        puts_("statx(AT_FDCWD, \""); puts_(p); puts_(bad ? "\", BAD, " : "\", sx, "); putx(fl); puts_(", "); putx(mask);
        i64 ret = bad ? sc5(NR_statx, AT_FDCWD, p, BADPTR, (i64)mask, sx)
                      : sc5(NR_statx, AT_FDCWD, p, fl, (i64)mask, sx);
        show(")", ret);
        if (ret != 0) continue;
        u32 mode = *(u32 *)(sx + 28) & 0170000;
        u32 perm = *(u32 *)(sx + 28) & 07777;
        puts_("  type="); putx(mode);
        puts_(" mode="); putx(perm);
        puts_(" nlink="); putu(*(u32 *)(sx + 16));
        puts_(" uid="); putu(*(u32 *)(sx + 20));
        puts_(" gid="); putu(*(u32 *)(sx + 24));
        if (mode == 0100000 || mode == 0120000) { puts_(" size="); putd(*(i64 *)(sx + 40)); }
        putc_('\n');
    }
    show("statx(AT_FDCWD, \"/missing\", 0, mask, sx)", sc5(NR_statx, AT_FDCWD, "/missing", 0, (i64)(STATX_BASIC_STATS | STATX_SIZE), obuf));
}

/* ---- statfs / fstatfs: filesystem statistics ----
 * struct statfs: f_type @0, f_bsize @8, f_frsize @72, f_namelen @64, f_flags @80.
 * Block and file counts are memory- or mount-dependent, so they are not printed. */
static void statfs_fields(i64 ret, const u8 *b) {
    if (ret != 0) { putc_('\n'); return; }
    puts_("  f_type="); putx(*(u64 *)(b + 0));
    puts_(" f_bsize="); putu(*(u64 *)(b + 8));
    puts_(" f_frsize="); putu(*(u64 *)(b + 72));
    puts_(" f_namelen="); putu(*(u64 *)(b + 64));
    puts_(" f_flags="); putx(*(u64 *)(b + 80));
    putc_('\n');
}

GEN(statfs) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u8 b[128]; memset_(b, 0, sizeof b);
        const char *p = PICK(r, 0, 1, 2) == 0 ? "/" : PICK(r, 0, 1) ? "/fixture" : "/scratch";
        int bad = chance(r, 8);
        puts_("statfs(\""); puts_(p); puts_(bad ? "\", BAD) = " : "\", buf) = ");
        i64 ret = bad ? sc2(NR_statfs, BADPTR, b) : sc2(NR_statfs, p, b);
        putret(ret); statfs_fields(ret, b);
    }
    i64 rr = sc2(NR_statfs, "/missing", obuf);
    puts_("statfs(\"/missing\") = "); putret(rr); statfs_fields(rr, obuf);
}

GEN(fstatfs) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u8 b[128]; memset_(b, 0, sizeof b);
        const char *p = PICK(r, 0, 1, 2) == 0 ? "/" : PICK(r, 0, 1) ? "/fixture" : "/scratch";
        i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY | O_DIRECTORY, 0);
        puts_("fstatfs(fd)  [open "); puts_(p); show("", fd);
        i64 ret = sc2(NR_fstatfs, fd, b);
        puts_("fstatfs = "); putret(ret); statfs_fields(ret, b);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    i64 rr = sc2(NR_fstatfs, 77, obuf);
    puts_("fstatfs(77) = "); putret(rr); statfs_fields(rr, obuf);
}

/* ---- utime / utimes / futimesat: set access and modification times ----
 * struct timeval { long tv_sec; long tv_usec; } (16 bytes each).  The times that
 * result are not printed; only the return value, so nothing run-varying leaks. */
static void set_times(rng_t *r, i64 tv[4]) {
    tv[0] = (i64)PICK(r, 1000000000, 1500000000, 0, 1, 2147483647);
    tv[1] = (i64)PICK(r, 0, 1, 123456, 999999);
    tv[2] = (i64)PICK(r, 1000000000, 1500000000, 0, 4294967295);
    tv[3] = (i64)PICK(r, 0, 500000, 999999);
}

GEN(utime) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        i64 tv[4]; set_times(r, tv);
        const char *p = manypath(r);
        int nullt = chance(r, 20);
        puts_("utime(\""); puts_(p); puts_(nullt ? "\", NULL" : "\", times");
        i64 ret = nullt ? sc2(NR_utime, p, NULL) : sc2(NR_utime, p, tv);
        show(")", ret);
    }
    show("utime(\"/missing\", NULL)", sc2(NR_utime, "/missing", NULL));
    show("utime(BADPTR, NULL)", sc2(NR_utime, BADPTR, NULL));
}

GEN(utimes) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        i64 tv[4]; set_times(r, tv);
        const char *p = manypath(r);
        int nullt = chance(r, 20);
        puts_("utimes(\""); puts_(p); puts_(nullt ? "\", NULL" : "\", times");
        i64 ret = nullt ? sc2(NR_utimes, p, NULL) : sc2(NR_utimes, p, tv);
        show(")", ret);
    }
    show("utimes(\"/missing\", NULL)", sc2(NR_utimes, "/missing", NULL));
}

GEN(futimesat) {
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        i64 tv[4]; set_times(r, tv);
        const char *p = manypath(r);
        int nullt = chance(r, 20);
        puts_("futimesat(AT_FDCWD, \""); puts_(p); puts_(nullt ? "\", NULL" : "\", times");
        i64 ret = nullt ? sc3(NR_futimesat, AT_FDCWD, p, NULL) : sc3(NR_futimesat, AT_FDCWD, p, tv);
        show(")", ret);
    }
    i64 dfd = sc4(NR_openat, AT_FDCWD, "/fixture/dir", O_RDONLY | O_DIRECTORY, 0);
    i64 tv[4]; set_times(r, tv);
    show("futimesat(dirfd, \"y\", times)", sc3(NR_futimesat, dfd, "y", tv));
    if (dfd >= 0) show("close", sc1(NR_close, dfd));
    show("futimesat(77, \"y\", NULL)", sc3(NR_futimesat, 77, "y", NULL));
}