/* The legacy path syscalls: open, creat, stat, lstat, fstat, access, mkdir, rmdir, link, unlink,
 * symlink, readlink, rename, mknod.
 *
 * Every case builds its own tree under /scratch/t (lp_setup), makes seeded calls, prints the tree
 * it left behind (lp_tree: sorted names, type, mode, nlink, uid, gid, file sizes, link targets,
 * device numbers) and removes it again (lp_teardown), so cases don't see each other.
 *   /scratch/t/f "data\n" 0644   g "" 0600   x "" 0000   d/ 0755   d/e "e\n" 0644   e/ 0700
 *   s -> f   dl -> d   z -> nowhere
 * The calls that change nothing (stat, lstat, access, readlink) may name any fixture path.  open
 * and creat may name fixture paths too, but only directories and names under them that do not
 * exist, so nothing they do can change the fixture.  Everything that adds or removes a directory
 * entry is confined to /scratch/t, or to fixture paths that fail whatever the arguments (ENOENT,
 * ENOTDIR, EISDIR, ENOTEMPTY, ...), so a case leaves the fixture exactly as it found it.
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

#define LP_S_IFMT 0170000
#define LP_S_IFIFO 0010000
#define LP_S_IFCHR 0020000
#define LP_S_IFDIR 0040000
#define LP_S_IFBLK 0060000
#define LP_S_IFREG 0100000
#define LP_S_IFSOCK 0140000
#define LP_S_IFLNK 0120000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define LP_NR_open 2
#define LP_NR_stat 4
#define LP_NR_fstat 5
#define LP_NR_lstat 6
#define LP_NR_access 21
#define LP_NR_rename 82
#define LP_NR_mkdir 83
#define LP_NR_rmdir 84
#define LP_NR_creat 85
#define LP_NR_link 86
#define LP_NR_unlink 87
#define LP_NR_symlink 88
#define LP_NR_readlink 89
#define LP_NR_chmod 90
#define LP_NR_mknod 133

#define LP_ROOT "/scratch/t"

static char lp_long[300];   /* "/scratch/t/" + a 256-byte name: ENAMETOOLONG */
static char lp_huge[4200];  /* a 4100-byte symlink target: ENAMETOOLONG */

static void lp_cat(char *o, const char *a, const char *b) {
    while (*a) *o++ = *a++;
    while (*b) *o++ = *b++;
    *o = 0;
}

static int lp_lstat(const char *p, u8 *st) {
    memset_(st, 0, 144);
    return (int)sc4(NR_newfstatat, AT_FDCWD, p, st, AT_SYMLINK_NOFOLLOW);
}
#define LP_MODE(st) (*(u32 *)((st) + 24))
#define LP_ISDIR(st) ((LP_MODE(st) & LP_S_IFMT) == LP_S_IFDIR)

/* Names in directory p, without . and .., sorted. Returns how many (at most 32). */
static int lp_list(const char *p, char names[][40]) {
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

static void lp_rm(const char *p) {
    u8 st[144];
    if (lp_lstat(p, st)) return;
    if (LP_ISDIR(st)) {
        char names[32][40];
        int n = lp_list(p, names);
        for (int i = 0; i < n; i++) {
            char c[160];
            lp_cat(c, p, "/");
            lp_cat(c + strlen_(p) + 1, names[i], "");
            lp_rm(c);
        }
        sc1(LP_NR_rmdir, p);
    } else {
        sc1(LP_NR_unlink, p);
    }
}

/* One line per entry, depth first, children sorted. */
static void lp_tree_at(const char *p, const char *rel) {
    u8 st[144];
    int rc = lp_lstat(p, st);
    puts_("  "); puts_(rel);
    if (rc) { puts_(" "); putret(rc); putc_('\n'); return; }
    u32 mode = LP_MODE(st), fmt = mode & LP_S_IFMT;
    puts_(fmt == LP_S_IFREG ? " file" : fmt == LP_S_IFDIR ? " dir" : fmt == LP_S_IFLNK ? " link"
          : fmt == LP_S_IFIFO ? " fifo" : fmt == LP_S_IFCHR ? " chr" : fmt == LP_S_IFBLK ? " blk"
          : fmt == LP_S_IFSOCK ? " sock" : " ?");
    puts_(" mode="); putx(mode & 07777);
    puts_(" nlink="); putu(*(u64 *)(st + 16));
    puts_(" uid="); putu(*(u32 *)(st + 28)); puts_(" gid="); putu(*(u32 *)(st + 32));
    if (fmt == LP_S_IFREG || fmt == LP_S_IFLNK) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    if (fmt == LP_S_IFCHR || fmt == LP_S_IFBLK) { puts_(" rdev="); putx(*(u64 *)(st + 40)); }
    if (fmt == LP_S_IFLNK) {
        char t[64];
        i64 n = sc3(LP_NR_readlink, p, t, sizeof t - 1);
        puts_(" -> ");
        if (n >= 0) { t[n] = 0; puts_(t); } else putret(n);
    }
    putc_('\n');
    if (fmt != LP_S_IFDIR) return;
    char names[32][40];
    int n = lp_list(p, names);
    for (int i = 0; i < n; i++) {
        char c[160], cr[160];
        lp_cat(c, p, "/");
        lp_cat(c + strlen_(p) + 1, names[i], "");
        if (rel[0] == '.' && !rel[1]) lp_cat(cr, names[i], "");
        else { lp_cat(cr, rel, "/"); lp_cat(cr + strlen_(rel) + 1, names[i], ""); }
        lp_tree_at(c, cr);
    }
}

static void lp_tree(void) {
    puts_("tree:\n");
    lp_tree_at(LP_ROOT, ".");
}

static void lp_mkfile(const char *p, u64 mode, const char *data) {
    i64 fd = sc2(LP_NR_creat, p, 0600);
    if (fd < 0) return;
    if (*data) sc3(NR_write, fd, data, strlen_(data));
    sc1(NR_close, fd);
    sc2(LP_NR_chmod, p, mode);
}

static void lp_setup(void) {
    if (!lp_long[0]) {
        lp_cat(lp_long, LP_ROOT "/", "");
        size_t k = strlen_(lp_long);
        for (int i = 0; i < 256; i++) lp_long[k++] = 'a';
        lp_long[k] = 0;
        for (int i = 0; i < 4100; i++) lp_huge[i] = (char)('a' + i % 26);
        lp_huge[4100] = 0;
    }
    sc1(NR_umask, 022);
    lp_rm(LP_ROOT);
    sc2(LP_NR_mkdir, LP_ROOT, 0755);
    lp_mkfile(LP_ROOT "/f", 0644, "data\n");
    lp_mkfile(LP_ROOT "/g", 0600, "");
    lp_mkfile(LP_ROOT "/x", 0, "");
    sc2(LP_NR_mkdir, LP_ROOT "/d", 0755);
    lp_mkfile(LP_ROOT "/d/e", 0644, "e\n");
    sc2(LP_NR_mkdir, LP_ROOT "/e", 0700);
    sc2(LP_NR_symlink, "f", LP_ROOT "/s");
    sc2(LP_NR_symlink, "d", LP_ROOT "/dl");
    sc2(LP_NR_symlink, "nowhere", LP_ROOT "/z");
}

static void lp_teardown(void) {
    lp_rm(LP_ROOT);
    sc1(NR_umask, 022);
}

/* ---- picking a path ---- */

/* Which kinds of path a call may be given besides names under /scratch/t. */
enum {
    LP_FIX = 1,   /* fixture paths: for calls that change nothing */
    LP_PAR = 2,   /* paths relative to the cwd (/): for calls that change nothing */
    LP_FIXD = 4,  /* fixture paths a call that creates or truncates cannot change */
};

static const char *const LP_EXIST[] = { "f", "g", "x", "d", "d/e", "e", "s", "dl", "z" };
static const char *const LP_NEW[] = { "n", "m", "d/n", "dl/n", "e/n", "n/m", "d/n/m" };
static const char *const LP_ODD[] = { "d/", "f/", ".", "e/.", "d/../f", "//f", "d/./e", "z/", "s/" };
#define LP_NEXIST (sizeof LP_EXIST / sizeof LP_EXIST[0])
#define LP_NNEW (sizeof LP_NEW / sizeof LP_NEW[0])
#define LP_NODD (sizeof LP_ODD / sizeof LP_ODD[0])
/* Fail for every call made here, whatever the arguments. */
static const char *const LP_FAIL[] = { "/missing", "/missing/x", "/fixture/a.txt/x", "/fixture/dir/x/" };
#define LP_NFAIL (sizeof LP_FAIL / sizeof LP_FAIL[0])
/* Every one of these exists, so a call that changes nothing can only read it. */
static const char *const LP_FIXP[] = {
    "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty", "/fixture/link", "/fixture/dir", "/fixture/dir/sub",
    "/fixture//dir/../a.txt", "/", "/scratch",
};
#define LP_NFIXP (sizeof LP_FIXP / sizeof LP_FIXP[0])
/* Directories, and names under them that do not exist: whatever open() or creat() does to
   one of these, the fixture comes out of the case exactly as it went in. */
static const char *const LP_FIXDIR[] = { "/fixture/dir", "/fixture/dir/sub", "/fixture/dir/x", "/", "/scratch" };
#define LP_NFIXDIR (sizeof LP_FIXDIR / sizeof LP_FIXDIR[0])
static const char *const LP_LINKS[] = { "s", "z", "dl", "f" };
/* Relative to the cwd (/): what the relative names of the fixture and of /scratch/t look like. */
static const char *const LP_PARP[] = { "..", "scratch", "scratch/t", "scratch/t/f" };
#define LP_NPARP (sizeof LP_PARP / sizeof LP_PARP[0])

static const char *lp_under(char *buf, const char *nm) {
    lp_cat(buf, LP_ROOT "/", nm);
    return buf;
}

static const char *lp_pick(rng_t *r, char *buf, int allow) {
    u64 roll = below(r, 100);
    if (roll < 7) return lp_long;
    if (roll < 13) return "";
    if (roll < 21) return LP_FAIL[below(r, LP_NFAIL)];
    if (roll < 29 && (allow & LP_PAR)) return LP_PARP[below(r, LP_NPARP)];
    if (roll < 41 && (allow & LP_FIX)) return LP_FIXP[below(r, LP_NFIXP)];
    if (roll < 41 && (allow & LP_FIXD)) return LP_FIXDIR[below(r, LP_NFIXDIR)];
    u64 how = below(r, 100);
    if (how < 50) return lp_under(buf, LP_EXIST[below(r, LP_NEXIST)]);
    if (how < 88) return lp_under(buf, LP_NEW[below(r, LP_NNEW)]);
    return lp_under(buf, LP_ODD[below(r, LP_NODD)]);
}

static void lp_show(const char *p) {
    if (p == (const char *)BADPTR) puts_("BAD");
    else if (p == lp_long) puts_("\"/scratch/t/a*256\"");
    else if (p == lp_huge) puts_("\"abc..*4100\"");
    else { putc_('"'); puts_(p); putc_('"'); }
}

/* A path that is sometimes a bad pointer: 1 call in 6. */
static const char *lp_maybe_bad(rng_t *r, const char *p) {
    return chance(r, 6) ? (const char *)BADPTR : p;
}

/* struct stat (x86-64): st_nlink @16, st_mode @24, st_uid @28, st_gid @32, st_rdev @40, st_size @48. */
static void lp_putstat(const u8 *st) {
    u32 mode = LP_MODE(st), fmt = mode & LP_S_IFMT;
    puts_("  ");
    puts_(fmt == LP_S_IFREG ? "file" : fmt == LP_S_IFDIR ? "dir" : fmt == LP_S_IFLNK ? "link"
          : fmt == LP_S_IFIFO ? "fifo" : fmt == LP_S_IFCHR ? "chr" : fmt == LP_S_IFBLK ? "blk"
          : fmt == LP_S_IFSOCK ? "sock" : "?");
    puts_(" mode="); putx(mode & 07777);
    puts_(" nlink="); putu(*(u64 *)(st + 16));
    puts_(" uid="); putu(*(u32 *)(st + 28));
    puts_(" gid="); putu(*(u32 *)(st + 32));
    if (fmt == LP_S_IFREG || fmt == LP_S_IFLNK) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    if (fmt == LP_S_IFCHR || fmt == LP_S_IFBLK) { puts_(" rdev="); putx(*(u64 *)(st + 40)); }
    putc_('\n');
}

/* ---- generators ---- */

GEN(open) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, LP_FIXD);
        p = lp_maybe_bad(r, p);
        u64 fl = PICK(r, O_RDONLY, O_RDONLY, O_WRONLY, O_RDWR, O_RDONLY | O_DIRECTORY, O_WRONLY | O_CREAT,
                      O_RDWR | O_CREAT | O_EXCL, O_WRONLY | O_TRUNC, O_RDONLY | O_NOFOLLOW,
                      O_WRONLY | O_APPEND | O_CREAT, O_RDWR | O_DIRECTORY, O_PATH, O_PATH | O_NOFOLLOW, 1ull << 40);
        u64 mode = (fl & O_CREAT) ? PICK(r, 0644, 0644, 0600, 0, 07777, 0110644) : PICK(r, 0, 0, 0, 0, 0, 0, 0, 0644);
        puts_("open("); lp_show(p); puts_(", "); putx(fl); puts_(", "); putx(mode);
        i64 fd = sc3(LP_NR_open, p, fl, mode);
        show(")", fd);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    lp_tree();
    lp_teardown();
}

GEN(creat) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, LP_FIXD);
        p = lp_maybe_bad(r, p);
        u64 mode = PICK(r, 0644, 0600, 0777, 0, 0110644, 04755, 07777, 02000);
        puts_("creat("); lp_show(p); puts_(", "); putx(mode);
        i64 fd = sc2(LP_NR_creat, p, mode);
        show(")", fd);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    lp_tree();
    lp_teardown();
}

static void lp_stat(rng_t *r, int follow) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, LP_FIX | LP_PAR);
        p = lp_maybe_bad(r, p);
        u8 st[144];
        int bad = chance(r, 6);
        puts_(follow ? "lstat(" : "stat(");
        lp_show(p);
        puts_(bad ? ", BAD" : ", st");
        i64 ret = follow ? sc2(LP_NR_lstat, p, bad ? BADPTR : (void *)st)
                         : sc2(LP_NR_stat, p, bad ? BADPTR : (void *)st);
        show(")", ret);
        if (ret == 0) lp_putstat(st);
    }
    lp_tree();
    lp_teardown();
}
GEN(stat) { lp_stat(r, 0); }
GEN(lstat) { lp_stat(r, 1); }

GEN(fstat) {
    lp_setup();
    i64 fds[4];
    fds[0] = sc3(LP_NR_open, LP_ROOT, O_RDONLY | O_DIRECTORY, 0);
    fds[1] = sc3(LP_NR_open, LP_ROOT "/f", O_RDONLY, 0);
    fds[2] = sc3(LP_NR_open, LP_ROOT "/s", O_PATH | O_NOFOLLOW, 0);
    fds[3] = sc3(LP_NR_open, LP_ROOT "/d/e", O_RDONLY, 0);
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        u64 fxs[8];
        fxs[0] = fds[0]; fxs[1] = fds[1]; fxs[2] = fds[2]; fxs[3] = fds[3];
        fxs[4] = 77; fxs[5] = (u64)-1; fxs[6] = 1023; fxs[7] = 0x7fffffff;
        i64 fd = (i64)pick(r, fxs, 8);
        u8 st[144];
        int bad = chance(r, 6);
        puts_("fstat("); putd(fd); puts_(bad ? ", BAD" : ", st");
        i64 ret = sc2(NR_fstat, fd, bad ? BADPTR : (void *)st);
        show(")", ret);
        if (ret == 0) lp_putstat(st);
    }
    for (int i = 0; i < 4; i++)
        if (fds[i] >= 0) show("close", sc1(NR_close, fds[i]));
    lp_tree();
    lp_teardown();
}

GEN(access) {
    lp_setup();
    if (chance(r, 50)) show("chmod(x, 0100)", sc2(LP_NR_chmod, LP_ROOT "/x", 0100));
    if (chance(r, 30)) show("chmod(d, 0)", sc2(LP_NR_chmod, LP_ROOT "/d", 0));
    int n = 4 + (int)below(r, 9);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, LP_FIX | LP_PAR);
        p = lp_maybe_bad(r, p);
        u64 mode = PICK(r, 0, 0, 1, 1, 2, 4, 4, 7, 5, 6, 8, 0x100);
        puts_("access("); lp_show(p); puts_(", "); putd((i64)(i32)mode);
        show(")", sc2(LP_NR_access, p, (i64)(i32)mode));
    }
    lp_tree();
    lp_teardown();
}

GEN(mkdir) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, 0);
        p = lp_maybe_bad(r, p);
        u64 mode = PICK(r, 0755, 0700, 0777, 01777, 0, 0750, 02755, 0100755, 040755);
        puts_("mkdir("); lp_show(p); puts_(", "); putx(mode);
        show(")", sc2(LP_NR_mkdir, p, mode));
    }
    lp_tree();
    lp_teardown();
}

GEN(rmdir) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, 0);
        p = lp_maybe_bad(r, p);
        puts_("rmdir("); lp_show(p);
        show(")", sc1(LP_NR_rmdir, p));
    }
    lp_tree();
    lp_teardown();
}

GEN(unlink) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, 0);
        p = lp_maybe_bad(r, p);
        puts_("unlink("); lp_show(p);
        show(")", sc1(LP_NR_unlink, p));
    }
    lp_tree();
    lp_teardown();
}

GEN(mknod) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, 0);
        p = lp_maybe_bad(r, p);
        u64 mode = PICK(r, 0100644, 0010600, 0020666, 0060640, 0140755, 0040755, 0, 0140644, 0107777, 0011777, 0644,
                        0100000, 0120777, 0060000, 0020000);
        u64 dev = PICK(r, 0, 0x103, 0x700, 0xfffff, 0x80000103, 0x105);
        puts_("mknod("); lp_show(p); puts_(", "); putx(mode); puts_(", "); putx(dev);
        show(")", sc3(LP_NR_mknod, p, mode, dev));
    }
    lp_tree();
    lp_teardown();
}

GEN(link) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char b1[160], b2[160];
        const char *a = lp_pick(r, b1, 0);
        const char *c = lp_pick(r, b2, 0);
        puts_("link("); lp_show(a); puts_(", "); lp_show(c);
        show(")", sc2(LP_NR_link, a, c));
    }
    lp_tree();
    lp_teardown();
}

GEN(rename) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char b1[160], b2[160];
        const char *a = lp_pick(r, b1, 0);
        const char *c = lp_pick(r, b2, 0);
        puts_("rename("); lp_show(a); puts_(", "); lp_show(c);
        show(")", sc2(LP_NR_rename, a, c));
    }
    lp_tree();
    lp_teardown();
}

GEN(symlink) {
    lp_setup();
    static const char *const TARGETS[] = { "f", "/fixture/a.txt", "", "nowhere", "../t/d", "a/b/c", "d/", "." };
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        const char *p = lp_pick(r, buf, 0);
        u64 k = below(r, 12);
        const char *tg = k < 8 ? TARGETS[k] : k < 9 ? lp_long : k < 10 ? lp_huge : k < 11 ? (const char *)BADPTR : "f";
        puts_("symlink("); lp_show(tg); puts_(", "); lp_show(p);
        show(")", sc2(LP_NR_symlink, tg, p));
    }
    lp_tree();
    lp_teardown();
}

GEN(readlink) {
    lp_setup();
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        char buf[160];
        u64 k = below(r, 100);
        const char *p;
        if (k < 20) p = chance(r, 50) ? "/fixture/link" : "/fixture/a.txt";
        else if (k < 45) { lp_cat(buf, LP_ROOT "/", LP_LINKS[below(r, 4)]); p = buf; }
        else p = lp_pick(r, buf, LP_FIX | LP_PAR);
        char out[128];
        memset_(out, 0, sizeof out);
        u64 sz = PICK(r, 64, 64, 96, 96, 1, 3, 5, 0, (u64)-1, 0x80000000);
        int bad = chance(r, 6);
        puts_("readlink("); lp_show(p); puts_(bad ? ", BAD, " : ", buf, "); putd((i32)sz);
        /* Every size fits out[] or is negative, so no overflow and no short read. */
        i64 got = sc3(LP_NR_readlink, p, bad ? BADPTR : (void *)out, (i64)(i32)sz);
        puts_(") = "); putret(got);
        if (got > 0) { puts_(" \""); for (i64 j = 0; j < got && j < 128; j++) putc_(out[j]); putc_('"'); }
        putc_('\n');
    }
    lp_tree();
    lp_teardown();
}
