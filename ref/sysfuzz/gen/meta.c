/* File metadata and directories: chmod, fchmod, chown, fchown, lchown, truncate,
 * ftruncate, fchdir, getdents, statx, statfs, fstatfs, utime, utimes, futimesat
 * (90-94, 76-78, 81, 132, 137, 138, 235, 261, 332).
 *
 * Every generator rebuilds a fixed tree under /scratch/m (mt_setup), makes seeded and
 * directed calls and prints the tree it left behind (mt_tree: sorted names, type, mode,
 * nlink, uid, gid, sizes, symlink targets, device numbers).  utime/utimes/futimesat set
 * fixed times and read them back through newfstatat (atim @72, mtim @88).  statx prints
 * mask, nlink, uid, gid, mode, size and rdev.  statfs/fstatfs print f_type, f_bsize,
 * f_namelen and f_flags only: never block counts (they change), addresses, inode numbers
 * or times a case did not set.
 *   /scratch/m/f "data\n" 0644   g "" 0600   x "" 0000   d/ 0755   d/e "e\n" 0644
 *   e/ 0700   s -> f   dl -> d   z -> nowhere   loop -> loop
 * The fixture tree elsewhere (/fixture, /scratch, /tmp) is never modified. */
#define MT_AT_FDCWD -100
#define MT_O_RDONLY 0
#define MT_O_WRONLY 1
#define MT_O_RDWR 2
#define MT_O_DIRECTORY 0200000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MT_NR_truncate 76
#define MT_NR_ftruncate 77
#define MT_NR_getdents 78
#define MT_NR_fchdir 81
#define MT_NR_chmod 90
#define MT_NR_fchmod 91
#define MT_NR_chown 92
#define MT_NR_fchown 93
#define MT_NR_lchown 94
#define MT_NR_utime 132
#define MT_NR_statfs 137
#define MT_NR_fstatfs 138
#define MT_NR_utimes 235
#define MT_NR_futimesat 261
#define MT_NR_statx 332

#define MT_ROOT "/scratch/m"

/* struct stat (x86-64): nlink @16, mode @24, uid @28, gid @32, rdev @40, size @48,
 * atim @72, mtim @88. */
#define MT_MODE(st) (*(u32 *)((st) + 24))
#define MT_FMT(st) (MT_MODE(st) & 0170000)

static void mt_lstat(const char *p, u8 *st) {
    memset_(st, 0, 144);
    sc4(NR_newfstatat, MT_AT_FDCWD, p, st, 0x100);
}

static int mt_list(const char *p, char names[][40]) {
    int cnt = 0;
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, p, MT_O_RDONLY | MT_O_DIRECTORY, 0);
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

static void mt_rmrf(const char *p) {
    u8 st[144];
    mt_lstat(p, st);
    if (MT_FMT(st) == 0040000) {
        static char names[32][40];
        int n = mt_list(p, names);
        for (int i = 0; i < n; i++) {
            char c[160]; char *o = c;
            const char *a = p;
            while (*a) *o++ = *a++;
            *o++ = '/';
            const char *b = names[i];
            while (*b) *o++ = *b++;
            *o = 0;
            mt_rmrf(c);
        }
        sc1(84, p); /* rmdir */
    } else {
        sc1(87, p); /* unlink = 87 */
    }
}

static void mt_mkdir(const char *p, u64 mode) { sc3(NR_mkdirat, MT_AT_FDCWD, p, mode); }

static void mt_file(const char *p, const char *data, u64 mode) {
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, p, MT_O_RDWR | 0100 | 01000, mode);
    if (fd >= 0) {
        if (*data) sc3(NR_write, fd, data, strlen_(data));
        sc1(NR_close, fd);
    }
    sc2(MT_NR_chmod, p, mode);
}

static void mt_setup(void) {
    mt_rmrf(MT_ROOT);
    mt_mkdir(MT_ROOT, 0755);
    mt_file(MT_ROOT "/f", "data\n", 0644);
    mt_file(MT_ROOT "/g", "", 0600);
    mt_file(MT_ROOT "/x", "", 0000);
    mt_mkdir(MT_ROOT "/d", 0755);
    mt_file(MT_ROOT "/d/e", "e\n", 0644);
    mt_mkdir(MT_ROOT "/e", 0700);
    sc2(88, "f", MT_ROOT "/s");      /* symlink */
    sc2(88, "d", MT_ROOT "/dl");
    sc2(88, "nowhere", MT_ROOT "/z");
    sc2(88, "loop", MT_ROOT "/loop");
}

/* One line per entry, depth first, children sorted. */
static void mt_tree(const char *p, const char *rel) {
    u8 st[144];
    mt_lstat(p, st);
    puts_("  "); puts_(rel);
    u32 fmt = MT_FMT(st);
    puts_(fmt == 0100000 ? " file" : fmt == 0040000 ? " dir" : fmt == 0120000 ? " link"
         : fmt == 0010000 ? " fifo" : fmt == 0020000 ? " chr" : fmt == 0060000 ? " blk"
         : fmt == 0140000 ? " sock" : " ?");
    puts_(" mode="); putx(MT_MODE(st) & 07777);
    puts_(" nlink="); putu(*(u64 *)(st + 16));
    puts_(" uid="); putu(*(u32 *)(st + 28));
    puts_(" gid="); putu(*(u32 *)(st + 32));
    if (fmt == 0100000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    if (fmt == 0020000 || fmt == 0060000) {
        u64 r = *(u64 *)(st + 40);
        puts_(" dev="); putu((r >> 8) & 0xfff); puts_(":"); putu((r & 0xff) | ((r >> 12) & ~0xffu));
    }
    if (fmt == 0120000) {
        char tg[64];
        i64 n = sc3(89, p, tg, sizeof tg); /* readlink */
        puts_(" -> \"");
        if (n > 0) { size_t L = (size_t)n; if (L > 40) L = 40; for (i64 i = 0; i < (i64)L; i++) putc_(tg[i]); }
        putc_('"');
    }
    putc_('\n');
    if (fmt == 0040000) {
        static char names[32][40];
        int cnt = mt_list(p, names);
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
            mt_tree(c, r);
        }
    }
}

static void mt_done(void) {
    puts_("tree:\n");
    mt_tree(MT_ROOT, "m");
}

static void mt_showtime(const char *lab, const u8 *st, int off) {
    puts_(lab); putd(*(i64 *)(st + off)); puts_("."); putu(*(u64 *)(st + off + 8));
}

/* struct timeval {sec, usec}; utime/utimes/futimesat take an array of two. */
static void mt_showtv(const char *lab, const u8 *st, int off) {
    puts_(lab); putd(*(i64 *)(st + off)); puts_("."); putu(*(u64 *)(st + off + 8));
}

GEN(chmod) {
    mt_setup();
    show("chmod f 0600", sc2(MT_NR_chmod, MT_ROOT "/f", 0600));
    show("chmod s 0777 (follows)", sc2(MT_NR_chmod, MT_ROOT "/s", 0777));
    show("chmod d 0700", sc2(MT_NR_chmod, MT_ROOT "/d", 0700));
    show("chmod x 0644", sc2(MT_NR_chmod, MT_ROOT "/x", 0644));
    show("chmod missing", sc2(MT_NR_chmod, MT_ROOT "/nope", 0644));
    show("chmod BAD", sc2(MT_NR_chmod, BADPTR, 0644));
    show("chmod flag-like mode 017777", sc2(MT_NR_chmod, MT_ROOT "/f", 017777));
    mt_done();
}

GEN(fchmod) {
    mt_setup();
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/f", MT_O_RDONLY, 0);
    puts_("fchmod(fd, 0600) = ");
    putret(fd >= 0 ? sc2(MT_NR_fchmod, fd, 0600) : fd);
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/d", MT_O_RDONLY | MT_O_DIRECTORY, 0);
    puts_("fchmod(dirfd, 0700) = ");
    putret(fd >= 0 ? sc2(MT_NR_fchmod, fd, 0700) : fd);
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("fchmod(77)", sc2(MT_NR_fchmod, 77, 0644));
    show("fchmod(-1)", sc2(MT_NR_fchmod, -1, 0644));
    mt_done();
}

GEN(chown) {
    mt_setup();
    show("chown f 1000:1000", sc3(MT_NR_chown, MT_ROOT "/f", 1000, 1000));
    show("chown x 0:0", sc3(MT_NR_chown, MT_ROOT "/x", 0, 0));
    show("chown d 9:9", sc3(MT_NR_chown, MT_ROOT "/d", 9, 9));
    show("chown s 7:7 (follows)", sc3(MT_NR_chown, MT_ROOT "/s", 7, 7));
    show("chown missing", sc3(MT_NR_chown, MT_ROOT "/nope", 0, 0));
    show("chown BAD", sc3(MT_NR_chown, BADPTR, 0, 0));
    show("chown -1:-1", sc3(MT_NR_chown, MT_ROOT "/g", -1, -1));
    mt_done();
}

GEN(fchown) {
    mt_setup();
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/f", MT_O_RDONLY, 0);
    puts_("fchown(fd, 11:11) = ");
    putret(fd >= 0 ? sc3(MT_NR_fchown, fd, 11, 11) : fd);
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("fchown(77)", sc3(MT_NR_fchown, 77, 0, 0));
    mt_done();
}

GEN(lchown) {
    mt_setup();
    show("lchown s 7:7", sc3(MT_NR_lchown, MT_ROOT "/s", 7, 7));
    show("lchown dl 3:4", sc3(MT_NR_lchown, MT_ROOT "/dl", 3, 4));
    show("lchown z 5:5", sc3(MT_NR_lchown, MT_ROOT "/z", 5, 5));
    show("lchown f 12:12", sc3(MT_NR_lchown, MT_ROOT "/f", 12, 12));
    show("lchown missing", sc3(MT_NR_lchown, MT_ROOT "/nope", 0, 0));
    show("lchown BAD", sc3(MT_NR_lchown, BADPTR, 0, 0));
    mt_done();
}

GEN(truncate) {
    mt_setup();
    show("truncate f 3", sc2(MT_NR_truncate, MT_ROOT "/f", 3));
    u8 st[144];
    mt_lstat(MT_ROOT "/f", st);
    puts_("  f size="); putd(*(i64 *)(st + 48)); putc_('\n');
    show("truncate f 100", sc2(MT_NR_truncate, MT_ROOT "/f", 100));
    mt_lstat(MT_ROOT "/f", st);
    puts_("  f size="); putd(*(i64 *)(st + 48)); putc_('\n');
    show("truncate f 0", sc2(MT_NR_truncate, MT_ROOT "/f", 0));
    show("truncate d (EISDIR)", sc2(MT_NR_truncate, MT_ROOT "/d", 0));
    show("truncate missing", sc2(MT_NR_truncate, MT_ROOT "/nope", 0));
    show("truncate BAD", sc2(MT_NR_truncate, BADPTR, 0));
    show("truncate f huge", sc2(MT_NR_truncate, MT_ROOT "/f", (u64)0x7fffffffffff));
    mt_lstat(MT_ROOT "/f", st);
    puts_("  f size="); putd(*(i64 *)(st + 48)); putc_('\n');
    mt_done();
}

GEN(ftruncate) {
    mt_setup();
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/f", MT_O_RDWR, 0);
    puts_("ftruncate(fd, 4) = ");
    putret(fd >= 0 ? sc2(MT_NR_ftruncate, fd, 4) : fd);
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/d", MT_O_RDONLY | MT_O_DIRECTORY, 0);
    puts_("ftruncate(dirfd, 0) = ");
    putret(fd >= 0 ? sc2(MT_NR_ftruncate, fd, 0) : fd);
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("ftruncate(77)", sc2(MT_NR_ftruncate, 77, 0));
    mt_done();
}

GEN(fchdir) {
    mt_setup();
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/d", MT_O_RDONLY | MT_O_DIRECTORY, 0);
    puts_("fchdir(fd) = ");
    putret(fd >= 0 ? sc1(MT_NR_fchdir, fd) : fd);
    putc_('\n');
    if (fd >= 0) {
        char buf[64];
        i64 ret = sc2(NR_getcwd, buf, sizeof buf);
        puts_("  cwd="); if (ret > 0) puts_(buf); else putret(ret); putc_('\n');
        sc1(NR_chdir, "/");
        sc1(NR_close, fd);
    }
    show("fchdir(77)", sc1(MT_NR_fchdir, 77));
    show("fchdir(file fd)", sc1(MT_NR_fchdir, sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/f", MT_O_RDONLY, 0)));
    mt_done();
}

/* struct linux_dirent (getdents, 78): d_ino u64 @0, d_off i64 @8, d_reclen u16 @16,
 * d_type u8 @18, d_name @19. */
GEN(getdents) {
    mt_setup();
    static const char *const ds[] = {MT_ROOT, MT_ROOT "/d", "/"};
    for (int k = 0; k < 3; k++) {
        const char *p = ds[k];
        i64 fd = sc4(NR_openat, MT_AT_FDCWD, p, MT_O_RDONLY | MT_O_DIRECTORY, 0);
        puts_("getdents "); puts_(p); puts_(" = ");
        if (fd < 0) { putret(fd); putc_('\n'); continue; }
        static u8 buf[2048];
        static char names[64][40]; static u8 types[64]; int cnt = 0;
        i64 got = sc3(MT_NR_getdents, fd, buf, sizeof buf);
        puts_("ret="); putd(got); putc_('\n');
        for (i64 off = 0; got > 0 && off < got;) {
            u8 *e = buf + off;
            unsigned short reclen = *(unsigned short *)(e + 16);
            /* legacy linux_dirent has no d_type: d_name starts at 18. */
            const char *nm = (const char *)(e + 18);
            int dot = nm[0] == '.' && (!nm[1] || (nm[1] == '.' && !nm[2]));
            if (!dot && cnt < 64) {
                size_t L = strlen_(nm); if (L > 39) L = 39;
                for (size_t j = 0; j < L; j++) names[cnt][j] = nm[j];
                names[cnt][L] = 0; types[cnt] = e[reclen - 1]; cnt++;
            }
            if (!reclen) break;
            off += reclen;
        }
        for (int a = 0; a < cnt; a++)
            for (int b = a + 1; b < cnt; b++) {
                const char *x = names[a], *y = names[b];
                while (*x && *x == *y) { x++; y++; }
                if ((u8)*x > (u8)*y) {
                    char t[40];
                    for (int j = 0; j < 40; j++) { t[j] = names[a][j]; names[a][j] = names[b][j]; names[b][j] = t[j]; }
                    u8 tt = types[a]; types[a] = types[b]; types[b] = tt;
                }
            }
        for (int a = 0; a < cnt; a++) { puts_("  "); puts_(names[a]); puts_(" type="); putu(types[a]); putc_('\n'); }
        sc1(NR_close, fd);
    }
    show("getdents(77)", sc3(MT_NR_getdents, 77, (u8[144]){0}, 100));
    mt_done();
}

/* struct statx: mask @0, nlink @16, uid @20, gid @24, mode @28, size @40,
 * rdev major @128, minor @132. */
#define MT_STATX_MASK 0x1ff /* type|mode|nlink|uid|gid|atime|mtime|ctime|ino|size */
GEN(statx) {
    mt_setup();
    static const char *const xs[] = {MT_ROOT "/f", MT_ROOT "/d", MT_ROOT "/s", MT_ROOT "/z",
                                     MT_ROOT "/nope", "/dev/null", "/"};
    for (int k = 0; k < 7; k++) {
        u8 sx[256]; memset_(sx, 0, sizeof sx);
        i64 ret = sc5(MT_NR_statx, MT_AT_FDCWD, xs[k], 0, MT_STATX_MASK, sx);
        puts_("statx "); puts_(xs[k]); puts_(" = "); putret(ret);
        if (ret == 0) {
            puts_(" mask="); putx(*(u32 *)(sx + 0));
            puts_(" nlink="); putu(*(u32 *)(sx + 16));
            puts_(" uid="); putu(*(u32 *)(sx + 20));
            puts_(" gid="); putu(*(u32 *)(sx + 24));
            puts_(" mode="); putx(*(u32 *)(sx + 28) & 07777);
            puts_(" size="); putd(*(i64 *)(sx + 40));
            puts_(" rdev="); putu(*(u32 *)(sx + 128)); puts_(":"); putu(*(u32 *)(sx + 132));
        }
        putc_('\n');
    }
    u8 sx[256];
    show("statx BAD", sc5(MT_NR_statx, MT_AT_FDCWD, BADPTR, 0, MT_STATX_MASK, sx));
    show("statx(77)", sc5(MT_NR_statx, 77, "f", 0, MT_STATX_MASK, sx));
    mt_done();
}

/* struct statfs (x86-64): f_type @0, f_bsize @8, f_namelen @64, f_flags @72. */
static void mt_showfs(const char *lab, const u8 *sb) {
    puts_(lab);
    puts_(" type="); putx(*(u64 *)(sb + 0));
    puts_(" bsize="); putu(*(u64 *)(sb + 8));
    puts_(" namelen="); putu(*(u32 *)(sb + 64));
    puts_(" flags="); putx(*(u64 *)(sb + 72));
    putc_('\n');
}

GEN(statfs) {
    mt_setup();
    static u8 sb[128];
    static const char *const fs[] = {"/", "/tmp", "/scratch", "/dev", "/fixture", "/nope"};
    for (int k = 0; k < 6; k++) {
        memset_(sb, 0, sizeof sb);
        puts_("statfs "); puts_(fs[k]); puts_(" = ");
        putret(sc2(MT_NR_statfs, fs[k], sb));
        if (k < 5) mt_showfs("", sb);
        putc_('\n');
    }
    show("statfs BAD", sc2(MT_NR_statfs, BADPTR, sb));
    mt_done();
}

GEN(fstatfs) {
    mt_setup();
    static u8 sb[128];
    static const char *const fds[] = {"/", "/tmp", "/scratch", "/dev/null", "/fixture/a.txt"};
    for (int k = 0; k < 5; k++) {
        i64 fd = sc4(NR_openat, MT_AT_FDCWD, fds[k], MT_O_RDONLY, 0);
        puts_("fstatfs "); puts_(fds[k]); puts_(" = ");
        if (fd < 0) { putret(fd); putc_('\n'); continue; }
        memset_(sb, 0, sizeof sb);
        putret(sc2(MT_NR_fstatfs, fd, sb));
        mt_showfs("", sb);
        sc1(NR_close, fd);
    }
    show("fstatfs(77)", sc2(MT_NR_fstatfs, 77, sb));
    mt_done();
}

GEN(utime) {
    mt_setup();
    static i64 tv[4] = {1000000, 500000, 2000000, 0}; /* atime, mtime as timeval */
    show("utime f", sc2(MT_NR_utime, MT_ROOT "/f", tv));
    u8 st[144];
    mt_lstat(MT_ROOT "/f", st);
    puts_("  f:"); mt_showtv(" atime=", st, 72); puts_(" "); mt_showtv("mtime=", st, 88); putc_('\n');
    show("utime d", sc2(MT_NR_utime, MT_ROOT "/d", tv));
    show("utime missing", sc2(MT_NR_utime, MT_ROOT "/nope", tv));
    show("utime BAD", sc2(MT_NR_utime, BADPTR, tv));
    show("utime NULL times", sc2(MT_NR_utime, MT_ROOT "/f", (u8[144]){0}));
    mt_done();
}

GEN(utimes) {
    mt_setup();
    static i64 tv[4] = {1000000, 500000, 2000000, 0};
    show("utimes f", sc2(MT_NR_utimes, MT_ROOT "/f", tv));
    u8 st[144];
    mt_lstat(MT_ROOT "/f", st);
    puts_("  f:"); mt_showtv(" atime=", st, 72); puts_(" "); mt_showtv("mtime=", st, 88); putc_('\n');
    show("utimes s (follows)", sc2(MT_NR_utimes, MT_ROOT "/s", tv));
    show("utimes missing", sc2(MT_NR_utimes, MT_ROOT "/nope", tv));
    show("utimes BAD", sc2(MT_NR_utimes, BADPTR, tv));
    mt_done();
}

GEN(futimesat) {
    mt_setup();
    static i64 tv[4] = {1000000, 500000, 2000000, 0};
    show("futimesat f", sc3(MT_NR_futimesat, MT_AT_FDCWD, MT_ROOT "/f", tv));
    u8 st[144];
    mt_lstat(MT_ROOT "/f", st);
    puts_("  f:"); mt_showtv(" atime=", st, 72); puts_(" "); mt_showtv("mtime=", st, 88); putc_('\n');
    i64 fd = sc4(NR_openat, MT_AT_FDCWD, MT_ROOT "/d", MT_O_RDONLY | MT_O_DIRECTORY, 0);
    puts_("futimesat(dfd, \"e\") = ");
    putret(fd >= 0 ? sc3(MT_NR_futimesat, fd, "e", tv) : fd);
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("futimesat missing", sc3(MT_NR_futimesat, MT_AT_FDCWD, MT_ROOT "/nope", tv));
    show("futimesat BAD", sc3(MT_NR_futimesat, MT_AT_FDCWD, BADPTR, tv));
    show("futimesat(77)", sc3(MT_NR_futimesat, 77, "f", tv));
    mt_done();
}