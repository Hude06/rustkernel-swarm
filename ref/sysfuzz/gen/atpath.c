/* The *at() path syscalls: mknodat, fchownat, unlinkat, renameat, renameat2, linkat, symlinkat,
 * readlinkat, fchmodat, fchmodat2, faccessat, faccessat2, utimensat, openat2.
 *
 * Every case builds its own tree under /scratch/t (ap_setup), makes seeded calls, prints the
 * tree it left behind (ap_tree: sorted names, type, mode, nlink, uid, gid, file sizes, link
 * targets, device numbers) and removes it again (ap_teardown), so cases don't see each other.
 *   /scratch/t/f "data\n" 0644   g "" 0600   x "" 0000   d/ 0755   d/e "e\n" 0644   e/ 0700
 *   s -> f   dl -> d   z -> nowhere
 * Calls that change things only name paths under /scratch/t, or fixture paths that fail
 * whatever the flags (ENOENT, ENOTDIR, EISDIR, EBUSY, ...): the fixture is never changed.
 * Never printed: inode numbers, devices of files, directory sizes, times a case did not set. */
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
#ifndef O_DIRECTORY
#define O_DIRECTORY 0200000
#endif
#ifndef O_NOFOLLOW
#define O_NOFOLLOW 0400000
#endif
#ifndef O_PATH
#define O_PATH 010000000
#endif
#ifndef AT_SYMLINK_NOFOLLOW
#define AT_SYMLINK_NOFOLLOW 0x100
#endif
#ifndef AT_EMPTY_PATH
#define AT_EMPTY_PATH 0x1000
#endif
#define AP_AT_REMOVEDIR 0x200
#define AP_AT_EACCESS 0x200
#define AP_AT_SYMLINK_FOLLOW 0x400

/* x86-64 numbers (ref/syscall_64.tbl). */
#define AP_NR_mknodat 259
#define AP_NR_fchownat 260
#define AP_NR_unlinkat 263
#define AP_NR_renameat 264
#define AP_NR_linkat 265
#define AP_NR_symlinkat 266
#define AP_NR_readlinkat 267
#define AP_NR_fchmodat 268
#define AP_NR_faccessat 269
#define AP_NR_utimensat 280
#define AP_NR_renameat2 316
#define AP_NR_openat2 437
#define AP_NR_faccessat2 439
#define AP_NR_fchmodat2 452

#define AP_ROOT "/scratch/t"

static i64 ap_dfd = -1, ap_ffd = -1, ap_lfd = -1, ap_fixfd = -1;
static char ap_long[300];   /* "/scratch/t/" + a 256-byte name: ENAMETOOLONG */
static char ap_huge[4200];  /* a 4100-byte symlink target: ENAMETOOLONG */

static void ap_cat(char *o, const char *a, const char *b) {
    while (*a) *o++ = *a++;
    while (*b) *o++ = *b++;
    *o = 0;
}

static int ap_lstat(const char *p, u8 *st) {
    memset_(st, 0, 144);
    return (int)sc4(NR_newfstatat, AT_FDCWD, p, st, AT_SYMLINK_NOFOLLOW);
}
#define AP_MODE(st) (*(u32 *)((st) + 24))
#define AP_ISDIR(st) ((AP_MODE(st) & 0170000) == 0040000)

/* Names in directory p, without . and .., sorted. Returns how many (at most 32). */
static int ap_list(const char *p, char names[][40]) {
    int cnt = 0;
    i64 fd = sc4(NR_openat, AT_FDCWD, p, O_RDONLY | O_DIRECTORY, 0);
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

static void ap_rm(const char *p) {
    u8 st[144];
    if (ap_lstat(p, st)) return;
    if (AP_ISDIR(st)) {
        char names[32][40];
        int n = ap_list(p, names);
        for (int i = 0; i < n; i++) {
            char c[160]; char *o = c; const char *a = p;
            while (*a) *o++ = *a++;
            *o++ = '/'; ap_cat(o, names[i], "");
            ap_rm(c);
        }
        sc3(AP_NR_unlinkat, AT_FDCWD, p, AP_AT_REMOVEDIR);
    } else {
        sc3(AP_NR_unlinkat, AT_FDCWD, p, 0);
    }
}

/* One line per entry, depth first, children sorted. */
static void ap_tree_at(const char *p, const char *rel) {
    u8 st[144];
    int rc = ap_lstat(p, st);
    puts_("  "); puts_(rel);
    if (rc) { puts_(" "); putret(rc); putc_('\n'); return; }
    u32 mode = AP_MODE(st), fmt = mode & 0170000;
    puts_(fmt == 0100000 ? " file" : fmt == 0040000 ? " dir" : fmt == 0120000 ? " link" : fmt == 0010000 ? " fifo"
          : fmt == 0020000 ? " chr" : fmt == 0060000 ? " blk" : fmt == 0140000 ? " sock" : " ?");
    puts_(" mode="); putx(mode & 07777);
    puts_(" nlink="); putu(*(u64 *)(st + 16));
    puts_(" uid="); putu(*(u32 *)(st + 28)); puts_(" gid="); putu(*(u32 *)(st + 32));
    if (fmt == 0100000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    if (fmt == 0020000 || fmt == 0060000) { puts_(" rdev="); putx(*(u64 *)(st + 40)); }
    if (fmt == 0120000) {
        char t[64];
        i64 n = sc4(AP_NR_readlinkat, AT_FDCWD, p, t, sizeof t - 1);
        puts_(" -> ");
        if (n >= 0) { t[n] = 0; puts_(t); } else putret(n);
    }
    putc_('\n');
    if (fmt != 0040000) return;
    char names[32][40];
    int n = ap_list(p, names);
    for (int i = 0; i < n; i++) {
        char c[160], cr[160];
        char *o = c; const char *a = p;
        while (*a) *o++ = *a++;
        *o++ = '/'; ap_cat(o, names[i], "");
        if (rel[0] == '.' && !rel[1]) ap_cat(cr, names[i], "");
        else { o = cr; a = rel; while (*a) *o++ = *a++; *o++ = '/'; ap_cat(o, names[i], ""); }
        ap_tree_at(c, cr);
    }
}

static void ap_tree(void) {
    puts_("tree:\n");
    ap_tree_at(AP_ROOT, ".");
}

static void ap_mkfile(const char *p, u64 mode, const char *data) {
    i64 fd = sc4(NR_openat, AT_FDCWD, p, O_WRONLY | O_CREAT | O_TRUNC, 0600);
    if (fd < 0) return;
    if (*data) sc3(NR_write, fd, data, strlen_(data));
    sc1(NR_close, fd);
    sc3(AP_NR_fchmodat, AT_FDCWD, p, mode);
}

static void ap_setup(void) {
    if (!ap_long[0]) {
        ap_cat(ap_long, AP_ROOT "/", "");
        size_t k = strlen_(ap_long);
        for (int i = 0; i < 256; i++) ap_long[k++] = 'a';
        ap_long[k] = 0;
        for (int i = 0; i < 4100; i++) ap_huge[i] = (char)('a' + i % 26);
        ap_huge[4100] = 0;
    }
    sc1(NR_umask, 022);
    ap_rm(AP_ROOT);
    sc3(NR_mkdirat, AT_FDCWD, AP_ROOT, 0755);
    ap_mkfile(AP_ROOT "/f", 0644, "data\n");
    ap_mkfile(AP_ROOT "/g", 0600, "");
    ap_mkfile(AP_ROOT "/x", 0, "");
    sc3(NR_mkdirat, AT_FDCWD, AP_ROOT "/d", 0755);
    ap_mkfile(AP_ROOT "/d/e", 0644, "e\n");
    sc3(NR_mkdirat, AT_FDCWD, AP_ROOT "/e", 0700);
    sc3(AP_NR_symlinkat, "f", AT_FDCWD, AP_ROOT "/s");
    sc3(AP_NR_symlinkat, "d", AT_FDCWD, AP_ROOT "/dl");
    sc3(AP_NR_symlinkat, "nowhere", AT_FDCWD, AP_ROOT "/z");
    ap_dfd = sc4(NR_openat, AT_FDCWD, AP_ROOT, O_RDONLY | O_DIRECTORY, 0);
    ap_ffd = sc4(NR_openat, AT_FDCWD, AP_ROOT "/f", O_RDONLY, 0);
    ap_lfd = sc4(NR_openat, AT_FDCWD, AP_ROOT "/s", O_PATH | O_NOFOLLOW, 0);
    ap_fixfd = sc4(NR_openat, AT_FDCWD, "/fixture", O_RDONLY | O_DIRECTORY, 0);
}

static void ap_teardown(void) {
    sc1(NR_close, ap_dfd); sc1(NR_close, ap_ffd); sc1(NR_close, ap_lfd); sc1(NR_close, ap_fixfd);
    ap_rm(AP_ROOT);
    sc1(NR_umask, 022);
}

/* ---- picking a (dirfd, path) pair ---- */

/* Which kinds of path an operation may be given besides names under /scratch/t. */
enum {
    AP_RO = 1,       /* fixture paths that exist: only for calls that change nothing */
    AP_GONE = 2,     /* "/missing": for calls that create nothing */
    AP_DOTDOT = 4,   /* ".." from /scratch/t: for calls that fail on it or change nothing */
    AP_ROOTDIR = 8,  /* "/" and "" from the cwd: same */
    AP_EMPTY = 16,   /* "" with an fd (for AT_EMPTY_PATH) */
};

static const char *const AP_NAMES[] = {
    "f", "g", "x", "d", "d/e", "e", "s", "dl", "z", "n", "m", "d/n", "dl/e", "f/x", "n/x", "d/", "f/", ".", "e/.",
};
#define AP_NNAMES (sizeof AP_NAMES / sizeof AP_NAMES[0])
static const char *const AP_FIXRO[] = {
    "/fixture/a.txt", "/fixture/link", "/fixture/dir", "/fixture/empty", "/fixture//dir/../a.txt", "/fixture/dir/sub",
};
/* Fail for every call made here: nothing in the fixture changes. */
static const char *const AP_FAIL[] = { "/missing/x", "/fixture/a.txt/x", "/fixture/dir/x/" };

typedef struct { i64 fd; const char *fdname; const char *path; char buf[200]; } ap_tgt;

static void ap_fdpick(rng_t *r, ap_tgt *t) {
    switch (below(r, 5)) {
    case 0: t->fd = AT_FDCWD; t->fdname = "AT_FDCWD"; break;
    case 1: t->fd = ap_dfd; t->fdname = "dfd"; break;
    case 2: t->fd = ap_ffd; t->fdname = "ffd"; break;
    case 3: t->fd = ap_lfd; t->fdname = "lfd"; break;
    default: t->fd = 77; t->fdname = "77"; break;
    }
}

static void ap_pick(rng_t *r, ap_tgt *t, int allow) {
    u64 roll = below(r, 100);
    t->path = t->buf;
    if (roll < 5) { ap_fdpick(r, t); t->path = BADPTR; return; }
    if (roll < 9) { ap_fdpick(r, t); t->path = ap_long; return; }
    if (roll < 17 && (allow & AP_EMPTY)) {
        ap_fdpick(r, t);
        if (t->fd == AT_FDCWD && !(allow & AP_ROOTDIR)) { t->fd = ap_ffd; t->fdname = "ffd"; }
        t->path = "";
        return;
    }
    if (roll < 21 && (allow & AP_DOTDOT)) { t->fd = ap_dfd; t->fdname = "dfd"; t->path = ".."; return; }
    if (roll < 24 && (allow & AP_ROOTDIR)) { ap_fdpick(r, t); t->path = chance(r, 50) ? "/" : ""; return; }
    if (roll < 28 && (allow & AP_GONE)) { ap_fdpick(r, t); t->path = "/missing"; return; }
    if (roll < 36 && (allow & AP_RO)) { ap_fdpick(r, t); t->path = AP_FIXRO[below(r, sizeof AP_FIXRO / sizeof AP_FIXRO[0])]; return; }
    if (roll < 40) { ap_fdpick(r, t); t->path = AP_FAIL[below(r, 3)]; return; }
    const char *nm = AP_NAMES[below(r, AP_NNAMES)];
    u64 how = below(r, 100);
    if (how < 40) { ap_fdpick(r, t); ap_cat(t->buf, AP_ROOT "/", nm); }       /* absolute: dirfd ignored */
    else if (how < 82) { t->fd = ap_dfd; t->fdname = "dfd"; ap_cat(t->buf, nm, ""); }
    else if (how < 88) { t->fd = AT_FDCWD; t->fdname = "AT_FDCWD"; ap_cat(t->buf, "scratch/t/", nm); }
    else if (how < 94) { t->fd = ap_ffd; t->fdname = "ffd"; ap_cat(t->buf, nm, ""); }     /* ENOTDIR */
    else { t->fd = 77; t->fdname = "77"; ap_cat(t->buf, nm, ""); }                        /* EBADF */
}

static void ap_put(const ap_tgt *t) {
    puts_(t->fdname); puts_(", ");
    if (t->path == BADPTR) puts_("BAD");
    else if (t->path == ap_long) puts_("\"/scratch/t/a*256\"");
    else { putc_('"'); puts_(t->path); putc_('"'); }
}

/* ---- generators ---- */

GEN(mknodat) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_DOTDOT);
        u64 mode = PICK(r, 0100644, 0010600, 0020666, 0060640, 0140755, 0040755, 0, 0170644, 0107777, 0011777, 0644,
                        0100000);
        u64 dev = PICK(r, 0, 0x103, 0x700, 0xfffff, 0x80000103, 0x105);
        puts_("mknodat("); ap_put(&t); puts_(", "); putx(mode); puts_(", "); putx(dev);
        show(")", sc4(AP_NR_mknodat, t.fd, t.path, mode, dev));
    }
    ap_tree();
    ap_teardown();
}

GEN(fchownat) {
    ap_setup();
    if (chance(r, 50)) show("fchmodat(f, 06755)", sc3(AP_NR_fchmodat, AT_FDCWD, AP_ROOT "/f", 06755));
    if (chance(r, 30)) show("fchmodat(d, 02775)", sc3(AP_NR_fchmodat, AT_FDCWD, AP_ROOT "/d", 02775));
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_GONE | AP_EMPTY);
        u64 uid = PICK(r, 0, 1000, 65534, 0xffffffff, 0x7fffffff, 0xfffffffe);
        u64 gid = PICK(r, 0, 100, 65534, 0xffffffff, 0x7fffffff);
        u64 fl = PICK(r, 0, 0, 0, AT_SYMLINK_NOFOLLOW, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, AT_EMPTY_PATH | AT_SYMLINK_NOFOLLOW, 0x200, 0x4000000);
        puts_("fchownat("); ap_put(&t); puts_(", "); putx(uid); puts_(", "); putx(gid); puts_(", "); putx(fl);
        show(")", sc5(AP_NR_fchownat, t.fd, t.path, uid, gid, fl));
    }
    ap_tree();
    ap_teardown();
}

GEN(unlinkat) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_GONE | AP_DOTDOT | AP_ROOTDIR);
        if (chance(r, 6)) { t.fd = AT_FDCWD; t.fdname = "AT_FDCWD"; t.path = "/fixture/dir"; }
        u64 fl = PICK(r, 0, 0, AP_AT_REMOVEDIR, AP_AT_REMOVEDIR, AT_SYMLINK_NOFOLLOW, AP_AT_REMOVEDIR | 1, AT_EMPTY_PATH);
        puts_("unlinkat("); ap_put(&t); puts_(", "); putx(fl);
        show(")", sc3(AP_NR_unlinkat, t.fd, t.path, fl));
    }
    ap_tree();
    ap_teardown();
}

static void ap_rename(rng_t *r, int two) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt a, b;
        ap_pick(r, &a, AP_GONE | AP_DOTDOT | AP_ROOTDIR);
        ap_pick(r, &b, AP_DOTDOT);
        u64 fl = two ? PICK(r, 0, 0, 1, 1, 2, 2, 4, 3, 6, 5, 8) : 0;
        puts_(two ? "renameat2(" : "renameat("); ap_put(&a); puts_(", "); ap_put(&b);
        if (two) { puts_(", "); putx(fl); }
        show(")", two ? sc5(AP_NR_renameat2, a.fd, a.path, b.fd, b.path, fl) : sc4(AP_NR_renameat, a.fd, a.path, b.fd, b.path));
    }
    ap_tree();
    ap_teardown();
}
GEN(renameat) { ap_rename(r, 0); }
GEN(renameat2) { ap_rename(r, 1); }

GEN(linkat) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt a, b;
        ap_pick(r, &a, AP_RO | AP_GONE | AP_DOTDOT | AP_ROOTDIR | AP_EMPTY);
        ap_pick(r, &b, AP_DOTDOT);
        u64 fl = PICK(r, 0, 0, AP_AT_SYMLINK_FOLLOW, AT_EMPTY_PATH, AT_EMPTY_PATH | AP_AT_SYMLINK_FOLLOW, AT_SYMLINK_NOFOLLOW);
        puts_("linkat("); ap_put(&a); puts_(", "); ap_put(&b); puts_(", "); putx(fl);
        show(")", sc5(AP_NR_linkat, a.fd, a.path, b.fd, b.path, fl));
    }
    ap_tree();
    ap_teardown();
}

GEN(symlinkat) {
    ap_setup();
    static const char *const TARGETS[] = { "f", "/fixture/a.txt", "", "nowhere", "../t/d", "a/b/c", "d/", "." };
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt b; ap_pick(r, &b, AP_DOTDOT);
        u64 k = below(r, 12);
        const char *tg = k < 8 ? TARGETS[k] : k < 9 ? ap_long : k < 10 ? ap_huge : k < 11 ? (const char *)BADPTR : "s";
        puts_("symlinkat(");
        if (tg == ap_long) puts_("\"/scratch/t/a*256\"");
        else if (tg == ap_huge) puts_("\"abc..*4100\"");
        else if (tg == (const char *)BADPTR) puts_("BAD");
        else { putc_('"'); puts_(tg); putc_('"'); }
        puts_(", "); ap_put(&b);
        show(")", sc3(AP_NR_symlinkat, tg, b.fd, b.path));
    }
    ap_tree();
    ap_teardown();
}

GEN(readlinkat) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_RO | AP_GONE | AP_DOTDOT | AP_ROOTDIR | AP_EMPTY);
        if (chance(r, 10)) { t.fd = AT_FDCWD; t.fdname = "AT_FDCWD"; t.path = "/fixture/link"; }
        else if (chance(r, 25)) { t.fd = ap_dfd; t.fdname = "dfd"; t.path = PICK(r, 0, 1, 2) == 0 ? "s" : chance(r, 50) ? "z" : "dl"; }
        char buf[96]; memset_(buf, 0, sizeof buf);
        u64 sz = PICK(r, 64, 64, 96, 96, 1, 3, 5, 0, (u64)-1, 0x80000000);
        int bad = chance(r, 6);
        puts_("readlinkat("); ap_put(&t); puts_(bad ? ", BAD, " : ", buf, "); putd((i32)sz);
        i64 got = sc4(AP_NR_readlinkat, t.fd, t.path, bad ? BADPTR : (void *)buf, sz);  /* every size fits buf or is negative */
        puts_(") = "); putret(got);
        if (got > 0) { puts_(" \""); for (i64 k = 0; k < got && k < 96; k++) putc_(buf[k]); putc_('"'); }
        putc_('\n');
    }
    ap_teardown();
}

static void ap_chmod(rng_t *r, int two) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_GONE | (two ? AP_EMPTY : 0));
        u64 mode = PICK(r, 0644, 0, 07777, 04755, 0600, 0110644, 01777, 0222);
        u64 fl = two ? PICK(r, 0, 0, AT_SYMLINK_NOFOLLOW, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, AT_EMPTY_PATH | AT_SYMLINK_NOFOLLOW,
                            0x200, 0x4000000) : 0;
        puts_(two ? "fchmodat2(" : "fchmodat("); ap_put(&t); puts_(", "); putx(mode);
        if (two) { puts_(", "); putx(fl); }
        show(")", two ? sc4(AP_NR_fchmodat2, t.fd, t.path, mode, fl) : sc3(AP_NR_fchmodat, t.fd, t.path, mode));
    }
    ap_tree();
    ap_teardown();
}
GEN(fchmodat) { ap_chmod(r, 0); }
GEN(fchmodat2) { ap_chmod(r, 1); }

static void ap_access(rng_t *r, int two) {
    ap_setup();
    if (chance(r, 50)) show("fchmodat(g, 0100)", sc3(AP_NR_fchmodat, AT_FDCWD, AP_ROOT "/g", 0100));
    if (chance(r, 30)) show("fchmodat(d, 0)", sc3(AP_NR_fchmodat, AT_FDCWD, AP_ROOT "/d", 0));
    int n = 4 + (int)below(r, 9);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_RO | AP_GONE | AP_DOTDOT | AP_ROOTDIR | (two ? AP_EMPTY : 0));
        u64 mode = PICK(r, 0, 0, 1, 1, 2, 4, 4, 7, 5, 6, 8);
        u64 fl = two ? PICK(r, 0, 0, AP_AT_EACCESS, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, AP_AT_EACCESS | AT_SYMLINK_NOFOLLOW,
                            0x2, 0x400) : 0;
        puts_(two ? "faccessat2(" : "faccessat("); ap_put(&t); puts_(", "); putu(mode);
        if (two) { puts_(", "); putx(fl); }
        show(")", two ? sc4(AP_NR_faccessat2, t.fd, t.path, mode, fl) : sc3(AP_NR_faccessat, t.fd, t.path, mode));
    }
    ap_teardown();
}
GEN(faccessat) { ap_access(r, 0); }
GEN(faccessat2) { ap_access(r, 1); }

#define AP_UTIME_NOW ((1l << 30) - 1)
#define AP_UTIME_OMIT ((1l << 30) - 2)
GEN(utimensat) {
    ap_setup();
    int n = 3 + (int)below(r, 7);
    for (int i = 0; i < n; i++) {
        ap_tgt t; ap_pick(r, &t, AP_GONE | AP_EMPTY);
        if (chance(r, 12)) { ap_fdpick(r, &t); t.path = NULL; }
        i64 ts[4];
        for (int k = 0; k < 2; k++) {
            ts[2 * k] = (i64)PICK(r, 0, 1, 1700000000, 1700000000, (u64)-1, 0x7fffffff, 1ull << 40, 0x7fffffffffffffffull);
            ts[2 * k + 1] = (i64)PICK(r, 0, 0, 0, 999999999, 123456789, 500, AP_UTIME_NOW, AP_UTIME_OMIT, 1000000000, (u64)-1);
        }
        u64 tk = below(r, 100);  /* <12: NULL times, <18: BAD, else ts */
        u64 fl = PICK(r, 0, 0, 0, 0, AT_SYMLINK_NOFOLLOW, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, 0x2, 0x200);
        puts_("utimensat(");
        if (t.path == NULL) { puts_(t.fdname); puts_(", NULL"); } else ap_put(&t);
        if (tk < 12) puts_(", NULL");
        else if (tk < 18) puts_(", BAD");
        else for (int k = 0; k < 2; k++) {
            puts_(k ? " " : ", {"); putd(ts[2 * k]); putc_('.');
            if (ts[2 * k + 1] == AP_UTIME_NOW) puts_("NOW"); else if (ts[2 * k + 1] == AP_UTIME_OMIT) puts_("OMIT");
            else putd(ts[2 * k + 1]);
            if (k) putc_('}');
        }
        puts_(", "); putx(fl);
        i64 ret = sc4(AP_NR_utimensat, t.fd, t.path, tk < 12 ? NULL : tk < 18 ? BADPTR : (void *)ts, fl);
        show(")", ret);
        if (ret != 0 || tk < 18) continue;
        /* Print back only the times this call set explicitly. */
        u8 st[144]; memset_(st, 0, sizeof st);
        i64 sr = t.path == NULL ? sc4(NR_newfstatat, t.fd, "", st, AT_EMPTY_PATH)
                                : sc4(NR_newfstatat, t.fd, t.path, st, fl & (AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH));
        if (sr) { show("  stat", sr); continue; }
        for (int k = 0; k < 2; k++) {
            if (ts[2 * k + 1] == AP_UTIME_NOW || ts[2 * k + 1] == AP_UTIME_OMIT) continue;
            puts_(k ? "  mtime=" : "  atime="); putd(*(i64 *)(st + 72 + 16 * k)); putc_('.'); putd(*(i64 *)(st + 80 + 16 * k));
            putc_('\n');
        }
    }
    ap_tree();
    ap_teardown();
}

/* struct open_how { u64 flags, mode, resolve; } — 24 bytes; larger sizes need zeros past it. */
GEN(openat2) {
    ap_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        ap_tgt t; t.path = t.buf;
        int rw = 0;
        u64 w = below(r, 100);
        if (w < 35) {
            t.fd = ap_dfd; t.fdname = "dfd";
            static const char *const SN[] = { "f", "g", "x", "d", "d/e", "e", "s", "dl", "z", "n", "d/n", "f/x", "dl/e", "f/" };
            ap_cat(t.buf, SN[below(r, sizeof SN / sizeof SN[0])], ""); rw = 1;
        } else if (w < 45) {
            ap_fdpick(r, &t);
            static const char *const SN[] = { "f", "s", "n", "d", "z" };
            ap_cat(t.buf, AP_ROOT "/", SN[below(r, 5)]); rw = 1;
        } else if (w < 75) {
            static const char *const FN[] = { "a.txt", "a.txt", "link", "dir", "dir/../a.txt", "..", "../fixture/a.txt",
                "missing", "/fixture/a.txt", ".", "dir/sub", "../scratch/t/f", "../dev/null" };
            t.fd = ap_fixfd; t.fdname = "fixfd";
            t.path = FN[below(r, sizeof FN / sizeof FN[0])];
        } else if (w < 85) {
            ap_fdpick(r, &t);
            t.path = AP_FIXRO[below(r, sizeof AP_FIXRO / sizeof AP_FIXRO[0])];
        } else if (w < 92) {
            ap_fdpick(r, &t); t.path = chance(r, 50) ? "f" : "";
        } else if (w < 96) {
            ap_fdpick(r, &t); t.path = BADPTR;
        } else {
            ap_fdpick(r, &t); t.path = ap_long;
        }
        u64 how[8]; memset_(how, 0, sizeof how);
        how[0] = rw ? PICK(r, O_RDONLY, O_WRONLY | O_CREAT, O_RDWR | O_CREAT | O_EXCL, O_WRONLY | O_TRUNC, O_RDWR | O_APPEND,
                           O_RDONLY | O_DIRECTORY, O_DIRECTORY | O_CREAT, O_CREAT | O_PATH, O_RDONLY | O_NOFOLLOW, 1ull << 40)
                    : PICK(r, O_RDONLY, O_RDONLY, O_RDONLY | O_DIRECTORY, O_RDONLY | O_NOFOLLOW, O_PATH, O_PATH | O_NOFOLLOW,
                           O_PATH | O_RDWR, 1ull << 40, 0x40000000);
        how[1] = (how[0] & O_CREAT) ? PICK(r, 0644, 0644, 0600, 0, 07777, 0110644) : PICK(r, 0, 0, 0, 0, 0, 0, 0, 0644);
        how[2] = PICK(r, 0, 0, 0, 0, 0, 0, 1, 2, 4, 8, 0x10, 0x18, 0x40, 0x20);
        if (how[2] == 0x20 && !(how[0] & (O_CREAT | O_TRUNC))) how[2] = 0;  /* a cached lookup's answer depends on the dcache */
        u64 sz = PICK(r, 24, 24, 24, 24, 24, 24, 24, 16, 32, 64, 4097, 0);
        if ((sz == 32 || sz == 64) && chance(r, 50)) how[3] = 1;
        int bad = chance(r, 4);
        puts_("openat2("); ap_put(&t); puts_(", {");
        if (bad) puts_("BAD"); else { putx(how[0]); puts_(", "); putx(how[1]); puts_(", "); putx(how[2]); if (how[3]) puts_(", tail=1"); }
        puts_("}, "); putu(sz);
        i64 fd = sc4(AP_NR_openat2, t.fd, t.path, bad ? BADPTR : (void *)how, sz);
        show(")", fd);
        if (fd < 0) continue;
        u8 st[144]; memset_(st, 0, sizeof st);
        i64 sr = sc4(NR_newfstatat, fd, "", st, AT_EMPTY_PATH);
        if (sr) show("  fstat", sr);
        else {
            u32 mode = AP_MODE(st);
            puts_("  mode="); putx(mode);
            if ((mode & 0170000) == 0100000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
            putc_('\n');
        }
        show("  close", sc1(NR_close, fd));
    }
    ap_tree();
    ap_teardown();
}
