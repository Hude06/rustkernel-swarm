/* File metadata and directory syscalls: chmod, fchmod, chown, fchown, lchown,
 * truncate, ftruncate, fchdir, getdents, statx, statfs, fstatfs, utime,
 * utimes, futimesat.
 *
 * The fixture tree the harness puts in the initramfs:
 *   /fixture/a.txt  /fixture/b.bin  /fixture/empty  /fixture/link -> a.txt
 *   /fixture/dir/{x,y,sub/}   /scratch/ (empty, writable)   /tmp/   /dev/{console,null}
 * md_ensure() adds, once per boot and before any call a case prints:
 *   /scratch/m (regular, "0123456789")  /scratch/mdir/  /scratch/mlink -> m
 * The mutating generators (chmod, chown, truncate, utime*) mostly work on those
 * and on the fixture; every case runs in the same order on both kernels, so the
 * state one case leaves for the next is a function of the seed alone.
 *
 * Only return values, errno names, modes, owners, sizes, file bytes, link counts,
 * statx/statfs fields that do not depend on memory or time, and timestamps the
 * generator itself set explicitly are printed.  Never printed: addresses, inode
 * and device numbers, block counts, free-space counts, fsid, mount ids, and any
 * timestamp the kernel chose ("now").
 *
 * Every file-scope name is md_/MD_ prefixed: all of ref/sysfuzz/gen/ compiles into
 * one translation unit. */
#define MD_AT_FDCWD (-100)
#define MD_O_RDONLY 0
#define MD_O_WRONLY 1
#define MD_O_RDWR 2
#define MD_O_CREAT 0100
#define MD_O_APPEND 02000
#define MD_O_DIRECTORY 0200000
#define MD_O_PATH 010000000
#define MD_AT_SYMLINK_NOFOLLOW 0x100
#define MD_AT_NO_AUTOMOUNT 0x800
#define MD_AT_EMPTY_PATH 0x1000

#define MD_NR_truncate 76
#define MD_NR_ftruncate 77
#define MD_NR_getdents 78
#define MD_NR_fchdir 81
#define MD_NR_chmod 90
#define MD_NR_fchmod 91
#define MD_NR_chown 92
#define MD_NR_fchown 93
#define MD_NR_lchown 94
#define MD_NR_utime 132
#define MD_NR_statfs 137
#define MD_NR_fstatfs 138
#define MD_NR_utimes 235
#define MD_NR_futimesat 261
#define MD_NR_symlinkat 266
#define MD_NR_statx 332

static const char *const MD_PATHS[] = {
    "/scratch/m", "/scratch/mdir", "/scratch/mlink", "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty",
    "/fixture/link", "/fixture/dir", "/fixture/dir/sub", "/dev/null", "/missing", "/fixture/a.txt/x",
    "", "/scratch/nope/x", "/",
};
#define MD_NPATHS (sizeof MD_PATHS / sizeof MD_PATHS[0])
static const char *md_path(rng_t *r) { return MD_PATHS[below(r, MD_NPATHS)]; }

static void md_ensure(void) {
    static int done;
    if (done) return;
    done = 1;
    i64 fd = sc4(NR_openat, MD_AT_FDCWD, "/scratch/m", MD_O_WRONLY | MD_O_CREAT, 0644);
    if (fd >= 0) { sc3(NR_write, fd, "0123456789", 10); sc1(NR_close, fd); }
    sc3(NR_mkdirat, MD_AT_FDCWD, "/scratch/mdir", 0755);
    sc3(MD_NR_symlinkat, "m", MD_AT_FDCWD, "/scratch/mlink");
}

static void md_qpath(const char *p) {
    if (p == BADPTR) { puts_("BAD"); return; }
    if (!p) { puts_("NULL"); return; }
    putc_('"'); puts_(p); putc_('"');
}

static i64 md_open(const char *p, u64 fl) { return sc4(NR_openat, MD_AT_FDCWD, p, fl, 0); }

/* struct stat (x86-64): st_nlink @16, st_mode @24, st_uid @28, st_gid @32, st_size @48,
 * st_atime @72, st_atime_nsec @80, st_mtime @88, st_mtime_nsec @96. */
static void md_show_stat(const u8 *st, int times) {
    u32 mode = *(const u32 *)(st + 24);
    puts_("  mode="); putx(mode); puts_(" uid="); putu(*(const u32 *)(st + 28));
    puts_(" gid="); putu(*(const u32 *)(st + 32));
    if ((mode & 0170000) == 0100000 || (mode & 0170000) == 0120000) { puts_(" size="); putd(*(const i64 *)(st + 48)); }
    if (times) {
        puts_(" atime="); putd(*(const i64 *)(st + 72)); putc_('.'); putd(*(const i64 *)(st + 80));
        puts_(" mtime="); putd(*(const i64 *)(st + 88)); putc_('.'); putd(*(const i64 *)(st + 96));
    }
    putc_('\n');
}

/* Stat what a call just changed: dirfd/path as the call named it (path NULL: the fd itself). */
static void md_stat_at(i64 dfd, const char *p, u64 fl, int times) {
    u8 st[144]; memset_(st, 0, sizeof st);
    i64 ret = p ? sc4(NR_newfstatat, dfd, p, st, fl) : sc4(NR_newfstatat, dfd, "", st, MD_AT_EMPTY_PATH);
    if (ret) { puts_("  stat = "); putret(ret); putc_('\n'); return; }
    md_show_stat(st, times);
}

static void md_stat_fd(i64 fd) { md_stat_at(fd, 0, 0, 0); }

/* The first bytes of a regular file, to show what truncate kept and what it zero-filled. */
static void md_head(const char *p) {
    i64 fd = md_open(p, MD_O_RDONLY);
    if (fd < 0) return;
    u8 buf[16]; memset_(buf, 0xee, sizeof buf);
    i64 got = sc3(NR_read, fd, buf, sizeof buf);
    puts_("  head = "); putret(got);
    if (got > 0) { putc_(' '); puthex_bytes(buf, (size_t)got); }
    putc_('\n');
    sc1(NR_close, fd);
}

static u64 md_mode(rng_t *r) { return PICK(r, 0644, 0600, 0777, 0, 04755, 02755, 01777, 0170644, 0400); }
static u64 md_id(rng_t *r) { return PICK(r, 0, 1, 1000, 65534, 0xffffffffull, 0xffffffffull, 42); }
static u64 md_oflags(rng_t *r) {
    return PICK(r, MD_O_RDONLY, MD_O_RDONLY, MD_O_WRONLY, MD_O_RDWR, MD_O_PATH, MD_O_RDONLY | MD_O_DIRECTORY);
}

/* Open a random path for an f* call; prints the open.  Returns the fd or a negative errno. */
static i64 md_open_show(rng_t *r, const char **pp, u64 *flp) {
    const char *p = md_path(r);
    u64 fl = md_oflags(r);
    if (pp) *pp = p;
    if (flp) *flp = fl;
    i64 fd = md_open(p, fl);
    puts_("open("); md_qpath(p); puts_(", "); putx(fl); show(")", fd);
    return fd;
}

static void md_bad_fds(const char *call, i64 nr, i64 a1, i64 a2) {
    static const i64 fds[] = {77, -1, 500};
    for (int i = 0; i < 3; i++) {
        puts_(call); puts_("("); putd(fds[i]); show(")", sc3(nr, fds[i], a1, a2));
    }
}

/* ---------------------------------------------------------------- chmod family */

GEN(chmod) {
    md_ensure();
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 8) ? (const char *)BADPTR : md_path(r);
        u64 mode = md_mode(r);
        puts_("chmod("); md_qpath(p); puts_(", "); putx(mode);
        i64 ret = sc2(MD_NR_chmod, p, mode);
        show(")", ret);
        if (ret == 0) md_stat_at(MD_AT_FDCWD, p, 0, 0);
    }
    show("chmod(\"/scratch/m\", 0644)", sc2(MD_NR_chmod, "/scratch/m", 0644));
}

GEN(fchmod) {
    md_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        i64 fd = md_open_show(r, 0, 0);
        if (fd < 0) continue;
        u64 mode = md_mode(r);
        puts_("fchmod(fd, "); putx(mode);
        i64 ret = sc2(MD_NR_fchmod, fd, mode);
        show(")", ret);
        if (ret == 0) md_stat_fd(fd);
        show("close", sc1(NR_close, fd));
    }
    md_bad_fds("fchmod", MD_NR_fchmod, 0644, 0);
}

/* ---------------------------------------------------------------- chown family */

static void md_chown_path(rng_t *r, const char *call, i64 nr, u64 statfl) {
    md_ensure();
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 8) ? (const char *)BADPTR : md_path(r);
        u64 uid = md_id(r), gid = md_id(r);
        if (chance(r, 20)) {  /* set the setuid/setgid bits first: chown clears them on regular files */
            puts_("chmod("); md_qpath(p); show(", 06755)", sc2(MD_NR_chmod, p, 06755));
        }
        puts_(call); puts_("("); md_qpath(p); puts_(", "); putd((i32)uid); puts_(", "); putd((i32)gid);
        i64 ret = sc3(nr, p, uid, gid);
        show(")", ret);
        if (ret == 0) md_stat_at(MD_AT_FDCWD, p, statfl, 0);
    }
}

GEN(chown) { md_chown_path(r, "chown", MD_NR_chown, 0); }
GEN(lchown) { md_chown_path(r, "lchown", MD_NR_lchown, MD_AT_SYMLINK_NOFOLLOW); }

GEN(fchown) {
    md_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        i64 fd = md_open_show(r, 0, 0);
        if (fd < 0) continue;
        u64 uid = md_id(r), gid = md_id(r);
        puts_("fchown(fd, "); putd((i32)uid); puts_(", "); putd((i32)gid);
        i64 ret = sc3(MD_NR_fchown, fd, uid, gid);
        show(")", ret);
        if (ret == 0) md_stat_fd(fd);
        show("close", sc1(NR_close, fd));
    }
    md_bad_fds("fchown", MD_NR_fchown, 0, 0);
}

/* ---------------------------------------------------------------- truncate */

static i64 md_len(rng_t *r) { return (i64)PICK(r, 0, 1, 5, 10, 12, 100, 4096, 65537, (u64)-1, (u64)-4096); }

GEN(truncate) {
    md_ensure();
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 8) ? (const char *)BADPTR : chance(r, 40) ? "/scratch/m" : md_path(r);
        i64 len = md_len(r);
        puts_("truncate("); md_qpath(p); puts_(", "); putd(len);
        i64 ret = sc2(MD_NR_truncate, p, len);
        show(")", ret);
        if (ret == 0) { md_stat_at(MD_AT_FDCWD, p, 0, 0); md_head(p); }
    }
}

GEN(ftruncate) {
    md_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 50) ? "/scratch/m" : md_path(r);
        u64 fl = PICK(r, MD_O_RDWR, MD_O_WRONLY, MD_O_RDONLY, MD_O_PATH, MD_O_RDWR | MD_O_APPEND, MD_O_WRONLY);
        i64 fd = md_open(p, fl);
        puts_("open("); md_qpath(p); puts_(", "); putx(fl); show(")", fd);
        if (fd < 0) continue;
        i64 len = md_len(r);
        puts_("ftruncate(fd, "); putd(len);
        i64 ret = sc2(MD_NR_ftruncate, fd, len);
        show(")", ret);
        if (ret == 0) { md_stat_fd(fd); md_head(p); }
        show("close", sc1(NR_close, fd));
    }
    md_bad_fds("ftruncate", MD_NR_ftruncate, 0, 0);
    show("ftruncate(77, -1)", sc2(MD_NR_ftruncate, 77, -1));
}

/* ---------------------------------------------------------------- fchdir */

static void md_cwd(void) {
    char buf[64]; memset_(buf, 0, sizeof buf);
    i64 ret = sc2(NR_getcwd, buf, sizeof buf);
    puts_("  cwd="); if (ret > 0) puts_(buf); else putret(ret); putc_('\n');
}

GEN(fchdir) {
    md_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 20) ? PICK(r, 0, 1) ? "fixture/dir" : "sub" : md_path(r);
        u64 fl = md_oflags(r);
        i64 fd = md_open(p, fl);
        puts_("open("); md_qpath(p); puts_(", "); putx(fl); show(")", fd);
        if (fd < 0) continue;
        show("fchdir(fd)", sc1(MD_NR_fchdir, fd));
        md_cwd();
        show("close", sc1(NR_close, fd));
    }
    md_bad_fds("fchdir", MD_NR_fchdir, 0, 0);
    md_cwd();
    show("chdir(\"/\")", sc1(NR_chdir, "/"));
}

/* ---------------------------------------------------------------- getdents (the old struct linux_dirent) */

/* struct linux_dirent: d_ino @0, d_off @8, d_reclen @16 (u16), d_name @18, d_type in the record's last byte.
 * Entries are printed sorted: the order a directory lists in is not part of the contract. */
GEN(getdents) {
    md_ensure();
    const char *p = PICK(r, 0, 1, 2, 3, 4) == 0 ? "/fixture" : PICK(r, 0, 1, 2) == 0 ? "/fixture/dir"
                    : PICK(r, 0, 1) ? "/scratch" : chance(r, 50) ? "/" : "/fixture/a.txt";
    u64 fl = chance(r, 15) ? MD_O_PATH : chance(r, 50) ? MD_O_RDONLY | MD_O_DIRECTORY : MD_O_RDONLY;
    i64 fd = md_open(p, fl);
    puts_("open("); md_qpath(p); puts_(", "); putx(fl); show(")", fd);
    if (fd >= 0) {
        static char names[64][40]; static u8 types[64]; int cnt = 0;
        for (int guard = 0; guard < 32; guard++) {
            static u8 buf[2048];
            size_t sz = (size_t)PICK(r, 280, 512, 2048, 2048, 8, 24, 0);
            int bad = chance(r, 8);
            i64 got = bad ? sc3(MD_NR_getdents, fd, BADPTR, sz) : sc3(MD_NR_getdents, fd, buf, sz);
            if (got <= 0 || bad) {
                puts_(bad ? "getdents(fd, BAD, " : "getdents(fd, buf, "); putu(sz); show(")", got);
                if (got == 0 || (got < 0 && !chance(r, 60))) break;
                continue;
            }
            for (i64 off = 0; off < got;) {
                u8 *e = buf + off;
                unsigned short reclen = *(unsigned short *)(e + 16);
                if (reclen < 20) break;
                const char *nm = (const char *)(e + 18);
                if (cnt < 64) {
                    size_t L = strlen_(nm); if (L > 39) L = 39;
                    for (size_t k = 0; k < L; k++) names[cnt][k] = nm[k];
                    names[cnt][L] = 0; types[cnt] = e[reclen - 1]; cnt++;
                }
                off += reclen;
            }
        }
        for (int a = 0; a < cnt; a++)
            for (int b = a + 1; b < cnt; b++) {
                const char *x = names[a], *y = names[b];
                while (*x && *x == *y) { x++; y++; }
                if ((u8)*x > (u8)*y) {
                    char t[40]; for (int k = 0; k < 40; k++) { t[k] = names[a][k]; names[a][k] = names[b][k]; names[b][k] = t[k]; }
                    u8 tt = types[a]; types[a] = types[b]; types[b] = tt;
                }
            }
        for (int a = 0; a < cnt; a++) { puts_("  "); puts_(names[a]); puts_(" type="); putu(types[a]); putc_('\n'); }
        show("close", sc1(NR_close, fd));
    }
    static u8 b2[512];
    show("getdents(77)", sc3(MD_NR_getdents, 77, b2, sizeof b2));
}

/* ---------------------------------------------------------------- statx */

/* struct statx: stx_mask @0 (u32), stx_blksize @4, stx_attributes @8 (u64), stx_nlink @16, stx_uid @20,
 * stx_gid @24, stx_mode @28 (u16), stx_size @40, stx_attributes_mask @56. */
GEN(statx) {
    md_ensure();
    i64 dfd = sc4(NR_openat, MD_AT_FDCWD, PICK(r, 0, 1) ? "/fixture" : "/scratch", MD_O_RDONLY | MD_O_DIRECTORY, 0);
    i64 ffd = md_open("/fixture/a.txt", MD_O_RDONLY);
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u64 dsel = PICK(r, 0, 0, 0, 1, 2, 3);
        i64 d = dsel == 0 ? MD_AT_FDCWD : dsel == 1 ? dfd : dsel == 2 ? ffd : 77;
        const char *p = chance(r, 6) ? (const char *)BADPTR : chance(r, 6) ? (const char *)0
                        : chance(r, 20) ? (PICK(r, 0, 1, 2) == 0 ? "a.txt" : PICK(r, 0, 1) ? "m" : "dir") : md_path(r);
        u64 fl = PICK(r, 0, 0, MD_AT_SYMLINK_NOFOLLOW, MD_AT_EMPTY_PATH, MD_AT_NO_AUTOMOUNT, 0x2000, 0x4000, 0x6000,
                      0x1, MD_AT_EMPTY_PATH | MD_AT_SYMLINK_NOFOLLOW);
        u64 mask = PICK(r, 0x7ff, 0x7ff, 0xfff, 0, 0x1, 0x200, 0x80000000ull, 0xffffffffull);
        u8 sx[256]; memset_(sx, 0, sizeof sx);
        int badbuf = chance(r, 6);
        puts_("statx("); if (d == MD_AT_FDCWD) puts_("AT_FDCWD"); else if (d == 77) puts_("77");
        else puts_(d == dfd ? "dirfd" : "filefd");
        puts_(", "); md_qpath(p); puts_(", "); putx(fl); puts_(", "); putx(mask); puts_(badbuf ? ", BAD" : ", buf");
        i64 ret = sc5(MD_NR_statx, d, p, fl, mask, badbuf ? BADPTR : (void *)sx);
        show(")", ret);
        if (ret != 0) continue;
        u32 mode = *(unsigned short *)(sx + 28);
        puts_("  mask="); putx(*(u32 *)sx); puts_(" blksize="); putu(*(u32 *)(sx + 4));
        puts_(" attr="); putx(*(u64 *)(sx + 8)); puts_(" attr_mask="); putx(*(u64 *)(sx + 56));
        puts_(" nlink="); putu(*(u32 *)(sx + 16)); puts_(" uid="); putu(*(u32 *)(sx + 20));
        puts_(" gid="); putu(*(u32 *)(sx + 24)); puts_(" mode="); putx(mode);
        if ((mode & 0170000) == 0100000 || (mode & 0170000) == 0120000) { puts_(" size="); putd(*(i64 *)(sx + 40)); }
        putc_('\n');
    }
    if (dfd >= 0) sc1(NR_close, dfd);
    if (ffd >= 0) sc1(NR_close, ffd);
}

/* ---------------------------------------------------------------- statfs */

/* struct statfs (x86-64): f_type @0, f_bsize @8, f_namelen @64, f_frsize @72, f_flags @80.
 * Block and inode counts and f_fsid are never printed. */
static void md_show_statfs(const u8 *s) {
    puts_("  type="); putx(*(const u64 *)s); puts_(" bsize="); putd(*(const i64 *)(s + 8));
    puts_(" namelen="); putd(*(const i64 *)(s + 64)); puts_(" frsize="); putd(*(const i64 *)(s + 72));
    puts_(" flags="); putx(*(const u64 *)(s + 80)); putc_('\n');
}

GEN(statfs) {
    md_ensure();
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 8) ? (const char *)BADPTR : md_path(r);
        int badbuf = chance(r, 8);
        u8 s[120]; memset_(s, 0, sizeof s);
        puts_("statfs("); md_qpath(p); puts_(badbuf ? ", BAD" : ", buf");
        i64 ret = sc2(MD_NR_statfs, p, badbuf ? BADPTR : (void *)s);
        show(")", ret);
        if (ret == 0) md_show_statfs(s);
    }
}

GEN(fstatfs) {
    md_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        i64 fd = md_open_show(r, 0, 0);
        if (fd < 0) continue;
        int badbuf = chance(r, 10);
        u8 s[120]; memset_(s, 0, sizeof s);
        i64 ret = sc2(MD_NR_fstatfs, fd, badbuf ? BADPTR : (void *)s);
        show(badbuf ? "fstatfs(fd, BAD)" : "fstatfs(fd, buf)", ret);
        if (ret == 0) md_show_statfs(s);
        show("close", sc1(NR_close, fd));
    }
    static u8 s2[120];
    md_bad_fds("fstatfs", MD_NR_fstatfs, (i64)s2, 0);
}

/* ---------------------------------------------------------------- utime family */

/* Explicit times only; a NULL times argument means "now", which is never printed. */
static i64 md_sec(rng_t *r) { return (i64)PICK(r, 0, 1, 1000000000, 1234567890, 0x7fffffff, (u64)-1, 4102444800ull); }

GEN(utime) {
    md_ensure();
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 8) ? (const char *)BADPTR : md_path(r);
        i64 tb[2] = {md_sec(r), md_sec(r)};
        u64 tsel = PICK(r, 0, 0, 0, 1, 2);  /* 0 explicit, 1 NULL, 2 BAD */
        puts_("utime("); md_qpath(p);
        if (tsel == 0) { puts_(", {"); putd(tb[0]); puts_(", "); putd(tb[1]); puts_("}"); }
        else puts_(tsel == 1 ? ", NULL" : ", BAD");
        i64 ret = sc2(MD_NR_utime, p, tsel == 0 ? (void *)tb : tsel == 1 ? (void *)0 : BADPTR);
        show(")", ret);
        if (ret == 0) md_stat_at(MD_AT_FDCWD, p, 0, tsel == 0);
    }
}

static void md_timevals(rng_t *r, i64 tv[4]) {
    for (int k = 0; k < 2; k++) {
        tv[2 * k] = md_sec(r);
        tv[2 * k + 1] = (i64)PICK(r, 0, 0, 0, 1, 500000, 999999, 999999, 1000000, (u64)-1);
    }
}

static void md_put_timevals(const i64 tv[4]) {
    puts_("{{"); putd(tv[0]); puts_(", "); putd(tv[1]); puts_("}, {"); putd(tv[2]); puts_(", "); putd(tv[3]); puts_("}}");
}

GEN(utimes) {
    md_ensure();
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p = chance(r, 8) ? (const char *)BADPTR : md_path(r);
        i64 tv[4]; md_timevals(r, tv);
        u64 tsel = PICK(r, 0, 0, 0, 1, 2);
        puts_("utimes("); md_qpath(p); puts_(", ");
        if (tsel == 0) md_put_timevals(tv); else puts_(tsel == 1 ? "NULL" : "BAD");
        i64 ret = sc2(MD_NR_utimes, p, tsel == 0 ? (void *)tv : tsel == 1 ? (void *)0 : BADPTR);
        show(")", ret);
        if (ret == 0) md_stat_at(MD_AT_FDCWD, p, 0, tsel == 0);
    }
}

GEN(futimesat) {
    md_ensure();
    i64 fx = sc4(NR_openat, MD_AT_FDCWD, "/fixture", MD_O_RDONLY | MD_O_DIRECTORY, 0);
    i64 sx = sc4(NR_openat, MD_AT_FDCWD, "/scratch", MD_O_RDONLY | MD_O_DIRECTORY, 0);
    i64 ff = md_open("/scratch/m", MD_O_RDONLY);
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u64 dsel = PICK(r, 0, 0, 1, 2, 3, 4);
        i64 d = dsel == 0 ? MD_AT_FDCWD : dsel == 1 ? fx : dsel == 2 ? sx : dsel == 3 ? ff : 77;
        const char *dn = dsel == 0 ? "AT_FDCWD" : dsel == 1 ? "/fixture" : dsel == 2 ? "/scratch" : dsel == 3 ? "filefd" : "77";
        u64 psel = PICK(r, 0, 0, 1, 2, 3, 4, 5);
        const char *p = psel == 0 ? md_path(r) : psel == 1 ? "a.txt" : psel == 2 ? "m" : psel == 3 ? (const char *)0
                        : psel == 4 ? "mlink" : (const char *)BADPTR;
        i64 tv[4]; md_timevals(r, tv);
        u64 tsel = PICK(r, 0, 0, 0, 1, 2);
        puts_("futimesat("); puts_(dn); puts_(", "); md_qpath(p); puts_(", ");
        if (tsel == 0) md_put_timevals(tv); else puts_(tsel == 1 ? "NULL" : "BAD");
        i64 ret = sc3(MD_NR_futimesat, d, p, tsel == 0 ? (void *)tv : tsel == 1 ? (void *)0 : BADPTR);
        show(")", ret);
        if (ret == 0) md_stat_at(d, p, 0, tsel == 0);
    }
    if (fx >= 0) sc1(NR_close, fx);
    if (sx >= 0) sc1(NR_close, sx);
    if (ff >= 0) sc1(NR_close, ff);
}
