/* Legacy path syscalls: open, creat, stat, lstat, fstat, access, mkdir, rmdir, link,
 * unlink, symlink, readlink, rename, mknod (2, 85, 4, 6, 5, 21, 83, 84, 86, 87, 88, 89,
 * 82, 133).  Each is the *at() family with AT_FDCWD, so the same tree-under-/scratch
 * discipline as fat.c applies: every generator rebuilds a fixed tree under /scratch/l
 * (lg_setup), makes seeded and directed calls and prints the tree it left behind
 * (lg_tree: sorted names, type, mode, nlink, uid, gid, sizes, symlink targets, device
 * numbers).  stat-family results print mode, nlink, uid, gid and size only: never
 * addresses, inode numbers, device numbers of files or times.
 *   /scratch/l/f "data\n" 0644   g "" 0600   x "" 0000   d/ 0755   d/e "e\n" 0644
 *   e/ 0700   s -> f   dl -> d   z -> nowhere   loop -> loop
 * The fixture tree elsewhere (/fixture, /scratch, /tmp) is never modified. */
#define LG_AT_FDCWD -100
#define LG_O_RDONLY 0
#define LG_O_WRONLY 1
#define LG_O_RDWR 2
#define LG_O_CREAT 0100
#define LG_O_EXCL 0200
#define LG_O_TRUNC 01000
#define LG_O_APPEND 02000
#define LG_O_DIRECTORY 0200000
#define LG_O_NOFOLLOW 0400000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define LG_NR_open 2
#define LG_NR_creat 85
#define LG_NR_stat 4
#define LG_NR_lstat 6
#define LG_NR_fstat 5
#define LG_NR_access 21
#define LG_NR_mkdir 83
#define LG_NR_rmdir 84
#define LG_NR_link 86
#define LG_NR_unlink 87
#define LG_NR_symlink 88
#define LG_NR_readlink 89
#define LG_NR_rename 82
#define LG_NR_mknod 133
#define LG_NR_chmod 90

#define LG_ROOT "/scratch/l"

/* struct stat (x86-64): nlink @16, mode @24, uid @28, gid @32, rdev @40, size @48. */
#define LG_MODE(st) (*(u32 *)((st) + 24))
#define LG_FMT(st) (LG_MODE(st) & 0170000)

static void lg_lstat(const char *p, u8 *st) {
    memset_(st, 0, 144);
    sc4(NR_newfstatat, LG_AT_FDCWD, p, st, 0x100);
}

static int lg_list(const char *p, char names[][40]) {
    int cnt = 0;
    i64 fd = sc4(NR_openat, LG_AT_FDCWD, p, LG_O_RDONLY | LG_O_DIRECTORY, 0);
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

static void lg_rmrf(const char *p) {
    u8 st[144];
    lg_lstat(p, st);
    if (LG_FMT(st) == 0040000) {
        static char names[32][40];
        int n = lg_list(p, names);
        for (int i = 0; i < n; i++) {
            char c[160]; char *o = c;
            const char *a = p;
            while (*a) *o++ = *a++;
            *o++ = '/';
            const char *b = names[i];
            while (*b) *o++ = *b++;
            *o = 0;
            lg_rmrf(c);
        }
        sc1(LG_NR_rmdir, p);
    } else {
        sc1(LG_NR_unlink, p);
    }
}

static void lg_mkdir(const char *p, u64 mode) { sc2(LG_NR_mkdir, p, mode); }

static void lg_file(const char *p, const char *data, u64 mode) {
    i64 fd = sc3(LG_NR_open, p, LG_O_RDWR | LG_O_CREAT | LG_O_TRUNC, mode);
    if (fd >= 0) {
        if (*data) sc3(NR_write, fd, data, strlen_(data));
        sc1(NR_close, fd);
    }
    sc2(LG_NR_chmod, p, mode);
}

static void lg_setup(void) {
    lg_rmrf(LG_ROOT);
    lg_mkdir(LG_ROOT, 0755);
    lg_file(LG_ROOT "/f", "data\n", 0644);
    lg_file(LG_ROOT "/g", "", 0600);
    lg_file(LG_ROOT "/x", "", 0000);
    lg_mkdir(LG_ROOT "/d", 0755);
    lg_file(LG_ROOT "/d/e", "e\n", 0644);
    lg_mkdir(LG_ROOT "/e", 0700);
    sc2(LG_NR_symlink, "f", LG_ROOT "/s");
    sc2(LG_NR_symlink, "d", LG_ROOT "/dl");
    sc2(LG_NR_symlink, "nowhere", LG_ROOT "/z");
    sc2(LG_NR_symlink, "loop", LG_ROOT "/loop");
}

/* One line per entry, depth first, children sorted. */
static void lg_tree(const char *p, const char *rel) {
    u8 st[144];
    lg_lstat(p, st);
    puts_("  "); puts_(rel);
    u32 fmt = LG_FMT(st);
    puts_(fmt == 0100000 ? " file" : fmt == 0040000 ? " dir" : fmt == 0120000 ? " link"
         : fmt == 0010000 ? " fifo" : fmt == 0020000 ? " chr" : fmt == 0060000 ? " blk"
         : fmt == 0140000 ? " sock" : " ?");
    puts_(" mode="); putx(LG_MODE(st) & 07777);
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
        i64 n = sc3(LG_NR_readlink, p, tg, sizeof tg);
        puts_(" -> \"");
        if (n > 0) { size_t L = (size_t)n; if (L > 40) L = 40; for (i64 i = 0; i < (i64)L; i++) putc_(tg[i]); }
        putc_('"');
    }
    putc_('\n');
    if (fmt == 0040000) {
        static char names[32][40];
        int cnt = lg_list(p, names);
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
            lg_tree(c, r);
        }
    }
}

static void lg_done(void) {
    puts_("tree:\n");
    lg_tree(LG_ROOT, "l");
}

/* stat/lstat/fstat result line: type, mode, nlink, uid, gid, size (files) or dev (chr/blk). */
static void lg_showstat(const char *lab, const u8 *st) {
    puts_(lab);
    u32 fmt = LG_FMT(st);
    puts_(fmt == 0100000 ? " file" : fmt == 0040000 ? " dir" : fmt == 0120000 ? " link"
         : fmt == 0010000 ? " fifo" : fmt == 0020000 ? " chr" : fmt == 0060000 ? " blk"
         : fmt == 0140000 ? " sock" : " ?");
    puts_(" mode="); putx(LG_MODE(st) & 07777);
    puts_(" nlink="); putu(*(u64 *)(st + 16));
    puts_(" uid="); putu(*(u32 *)(st + 28));
    puts_(" gid="); putu(*(u32 *)(st + 32));
    if (fmt == 0100000) { puts_(" size="); putd(*(i64 *)(st + 48)); }
    if (fmt == 0020000 || fmt == 0060000) {
        u64 r = *(u64 *)(st + 40);
        puts_(" dev="); putu((r >> 8) & 0xfff); puts_(":"); putu((r & 0xff) | ((r >> 12) & ~0xffu));
    }
    putc_('\n');
}

static const char *const LG_PATHS[] = {
    LG_ROOT "/f", LG_ROOT "/g", LG_ROOT "/x", LG_ROOT "/d", LG_ROOT "/d/e", LG_ROOT "/e",
    LG_ROOT "/s", LG_ROOT "/dl", LG_ROOT "/z", LG_ROOT "/loop", LG_ROOT "/nope",
    "/fixture/a.txt", "/fixture/dir", "/missing", "",
};
#define LG_NPATHS (sizeof LG_PATHS / sizeof LG_PATHS[0])

GEN(open) {
    lg_setup();
    int n = 3 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        const char *p; char nm[32];
        if (chance(r, 25)) {
            const char *b = "/scratch/l/o"; size_t k = 0;
            while (b[k]) { nm[k] = b[k]; k++; }
            nm[k++] = (char)('a' + below(r, 4)); nm[k] = 0; p = nm;
        } else p = LG_PATHS[below(r, LG_NPATHS)];
        u64 fl = PICK(r, LG_O_RDONLY, LG_O_WRONLY, LG_O_RDWR, LG_O_RDONLY | LG_O_DIRECTORY,
                      LG_O_WRONLY | LG_O_CREAT, LG_O_RDWR | LG_O_CREAT | LG_O_EXCL,
                      LG_O_WRONLY | LG_O_TRUNC, LG_O_RDONLY | LG_O_NOFOLLOW,
                      LG_O_WRONLY | LG_O_APPEND | LG_O_CREAT, LG_O_RDWR | LG_O_DIRECTORY);
        u64 mode = PICK(r, 0644, 0600, 0777, 0);
        int bad = chance(r, 8);
        puts_("open("); if (bad) puts_("BAD"); else { putc_('"'); puts_(p); putc_('"'); }
        puts_(", "); putx(fl); puts_(", "); putx(mode);
        i64 fd = bad ? sc3(LG_NR_open, BADPTR, fl, mode) : sc3(LG_NR_open, p, fl, mode);
        show(")", fd);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    if (chance(r, 30)) show("open(77)", sc3(LG_NR_open, "x", 0, 0));
    lg_done();
}

GEN(creat) {
    lg_setup();
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        char p[32]; const char *b = "/scratch/l/c"; size_t k = 0;
        while (b[k]) { p[k] = b[k]; k++; }
        p[k++] = (char)('a' + below(r, 4)); p[k] = 0;
        u64 mode = PICK(r, 0644, 0600, 0777, 0);
        puts_("creat(\""); puts_(p); puts_("\", "); putx(mode);
        i64 fd = sc2(LG_NR_creat, p, mode);
        show("\")", fd);
        if (fd >= 0) show("close", sc1(NR_close, fd));
    }
    show("creat existing f", sc2(LG_NR_creat, LG_ROOT "/f", 0644));
    show("creat missing parent", sc2(LG_NR_creat, LG_ROOT "/nope/c", 0644));
    show("creat BAD", sc2(LG_NR_creat, BADPTR, 0644));
    lg_done();
}

GEN(stat) {
    lg_setup();
    int n = 3 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = LG_PATHS[below(r, LG_NPATHS)];
        u8 st[144];
        int bad = chance(r, 8);
        puts_("stat("); if (bad) puts_("BAD"); else { putc_('"'); puts_(p); putc_('"'); }
        i64 ret = bad ? sc2(LG_NR_stat, BADPTR, st) : sc2(LG_NR_stat, p, st);
        if (ret) { show(")", ret); }
        else { puts_(")"); lg_showstat("", st); }
    }
    show("stat(77 path)", sc2(LG_NR_stat, "x", (u8[144]){0}));
    lg_done();
}

GEN(lstat) {
    lg_setup();
    int n = 3 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = LG_PATHS[below(r, LG_NPATHS)];
        u8 st[144];
        int bad = chance(r, 8);
        puts_("lstat("); if (bad) puts_("BAD"); else { putc_('"'); puts_(p); putc_('"'); }
        i64 ret = bad ? sc2(LG_NR_lstat, BADPTR, st) : sc2(LG_NR_lstat, p, st);
        if (ret) { show(")", ret); }
        else { puts_(")"); lg_showstat("", st); }
    }
    lg_done();
}

GEN(fstat) {
    lg_setup();
    static const char *const fds[] = {LG_ROOT "/f", LG_ROOT "/d", LG_ROOT "/s", "/dev/null", "/fixture/a.txt"};
    int n = 3 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        const char *p = fds[below(r, 5)];
        i64 fd = sc3(LG_NR_open, p, LG_O_RDONLY, 0);
        puts_("fstat(fd="); putd(fd); puts_(") ");
        if (fd < 0) { putret(fd); putc_('\n'); continue; }
        u8 st[144];
        i64 ret = sc2(LG_NR_fstat, fd, st);
        if (ret) putret(ret); else lg_showstat("", st);
        putc_('\n');
        sc1(NR_close, fd);
    }
    u8 st[144];
    show("fstat(77)", sc2(LG_NR_fstat, 77, st));
    show("fstat(-1)", sc2(LG_NR_fstat, -1, st));
    lg_done();
}

GEN(access) {
    lg_setup();
    static const char *const am[] = {"F", "W", "R", "X", "WRX"};
    static const u64 av[] = {0, 2, 4, 1, 7};
    for (int i = 0; i < 5; i++)
        for (int k = 0; k < 8; k++) {
            puts_("access "); puts_(LG_PATHS[k]); puts_(" "); puts_(am[i]); puts_(" = ");
            putret(sc2(LG_NR_access, LG_PATHS[k], av[i]));
            putc_('\n');
        }
    show("access bad mode", sc2(LG_NR_access, LG_ROOT "/f", 0x100));
    show("access BAD", sc2(LG_NR_access, BADPTR, 0));
    lg_done();
}

GEN(mkdir) {
    lg_setup();
    int n = 2 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        char p[32]; const char *b = "/scratch/l/m"; size_t k = 0;
        while (b[k]) { p[k] = b[k]; k++; }
        p[k++] = (char)('a' + below(r, 3)); p[k] = 0;
        const char *path = chance(r, 25) ? LG_PATHS[below(r, LG_NPATHS)] : p;
        u64 mode = PICK(r, 0755, 0700, 0777, 01777);
        puts_("mkdir(\""); puts_(path); puts_("\", "); putx(mode);
        show("\")", sc2(LG_NR_mkdir, path, mode));
    }
    show("mkdir missing parent", sc2(LG_NR_mkdir, LG_ROOT "/nope/m", 0755));
    show("mkdir BAD", sc2(LG_NR_mkdir, BADPTR, 0755));
    lg_done();
}

GEN(rmdir) {
    lg_setup();
    show("rmdir e (empty)", sc1(LG_NR_rmdir, LG_ROOT "/e"));
    show("rmdir d (non-empty)", sc1(LG_NR_rmdir, LG_ROOT "/d"));
    show("rmdir d/e", sc1(LG_NR_rmdir, LG_ROOT "/d/e"));
    show("rmdir f (file)", sc1(LG_NR_rmdir, LG_ROOT "/f"));
    show("rmdir s (link)", sc1(LG_NR_rmdir, LG_ROOT "/s"));
    show("rmdir missing", sc1(LG_NR_rmdir, LG_ROOT "/nope"));
    show("rmdir BAD", sc1(LG_NR_rmdir, BADPTR));
    lg_mkdir(LG_ROOT "/empty2", 0755);
    show("rmdir empty2", sc1(LG_NR_rmdir, LG_ROOT "/empty2"));
    lg_done();
}

GEN(link) {
    lg_setup();
    show("link f->h", sc2(LG_NR_link, LG_ROOT "/f", LG_ROOT "/h"));
    show("link s->h2 (follow)", sc2(LG_NR_link, LG_ROOT "/s", LG_ROOT "/h2"));
    show("link s->h3 (EMLINK)", sc2(LG_NR_link, LG_ROOT "/s", LG_ROOT "/h3"));
    show("link z->h4 (ENOENT)", sc2(LG_NR_link, LG_ROOT "/z", LG_ROOT "/h4"));
    show("link f->f (EEXIST)", sc2(LG_NR_link, LG_ROOT "/f", LG_ROOT "/f"));
    show("link missing", sc2(LG_NR_link, LG_ROOT "/nope", LG_ROOT "/h5"));
    show("link BAD", sc2(LG_NR_link, BADPTR, LG_ROOT "/h6"));
    lg_done();
}

GEN(unlink) {
    lg_setup();
    show("unlink g", sc1(LG_NR_unlink, LG_ROOT "/g"));
    show("unlink x", sc1(LG_NR_unlink, LG_ROOT "/x"));
    show("unlink s", sc1(LG_NR_unlink, LG_ROOT "/s"));
    show("unlink z", sc1(LG_NR_unlink, LG_ROOT "/z"));
    show("unlink loop", sc1(LG_NR_unlink, LG_ROOT "/loop"));
    show("unlink d (EISDIR)", sc1(LG_NR_unlink, LG_ROOT "/d"));
    show("unlink missing", sc1(LG_NR_unlink, LG_ROOT "/nope"));
    show("unlink BAD", sc1(LG_NR_unlink, BADPTR));
    lg_done();
}

GEN(symlink) {
    lg_setup();
    show("symlink newtarget->n1", sc2(LG_NR_symlink, "newtarget", LG_ROOT "/n1"));
    show("symlink onto s (EEXIST)", sc2(LG_NR_symlink, "f", LG_ROOT "/s"));
    show("symlink BAD target", sc2(LG_NR_symlink, BADPTR, LG_ROOT "/n2"));
    show("symlink missing dir", sc2(LG_NR_symlink, "q", LG_ROOT "/nope/q"));
    show("symlink BAD path", sc2(LG_NR_symlink, "q", BADPTR));
    lg_done();
}

GEN(readlink) {
    lg_setup();
    char buf[80];
    struct { const char *lab; const char *p; size_t sz; int bad; } cs[] = {
        {"s", LG_ROOT "/s", 0, 0}, {"z", LG_ROOT "/z", 0, 0}, {"loop", LG_ROOT "/loop", 0, 0},
        {"f (EINVAL)", LG_ROOT "/f", 0, 0}, {"d (EINVAL)", LG_ROOT "/d", 0, 0},
        {"s tiny", LG_ROOT "/s", 2, 0}, {"s zero", LG_ROOT "/s", 0, 0},
        {"s BAD", LG_ROOT "/s", 0, 1},
    };
    for (size_t i = 0; i < sizeof cs / sizeof cs[0]; i++) {
        puts_("readlink "); puts_(cs[i].lab); puts_(" = ");
        i64 n = sc3(LG_NR_readlink, cs[i].p, cs[i].bad ? (void *)BADPTR : buf, cs[i].sz);
        putret(n);
        if (n > 0 && !cs[i].bad) { puts_(" \""); for (i64 k = 0; k < n; k++) putc_(buf[k]); puts_("\""); }
        putc_('\n');
    }
    lg_done();
}

GEN(rename) {
    lg_setup();
    show("rename f->g (replace)", sc2(LG_NR_rename, LG_ROOT "/f", LG_ROOT "/g"));
    show("rename d/e->f2", sc2(LG_NR_rename, LG_ROOT "/d/e", LG_ROOT "/f2"));
    show("rename dl->s2", sc2(LG_NR_rename, LG_ROOT "/dl", LG_ROOT "/s2"));
    show("rename f->d (EISDIR)", sc2(LG_NR_rename, LG_ROOT "/f", LG_ROOT "/d"));
    show("rename d->g (ENOTDIR)", sc2(LG_NR_rename, LG_ROOT "/d", LG_ROOT "/g"));
    show("rename into missing", sc2(LG_NR_rename, LG_ROOT "/f", LG_ROOT "/nope/x"));
    show("rename self", sc2(LG_NR_rename, LG_ROOT "/f", LG_ROOT "/f"));
    show("rename BAD", sc2(LG_NR_rename, BADPTR, LG_ROOT "/f"));
    lg_done();
}

GEN(mknod) {
    lg_setup();
    show("mknod fifo", sc3(LG_NR_mknod, LG_ROOT "/fifo", 0010666, 0));
    show("mknod chr 5:1", sc3(LG_NR_mknod, LG_ROOT "/chr", 0020666, (5 << 8) | 1));
    show("mknod blk 7:0", sc3(LG_NR_mknod, LG_ROOT "/blk", 0060600, (7 << 8) | 0));
    show("mknod sock", sc3(LG_NR_mknod, LG_ROOT "/sock", 0140666, 0));
    show("mknod reg", sc3(LG_NR_mknod, LG_ROOT "/reg", 0100644, 0));
    show("mknod mode0", sc3(LG_NR_mknod, LG_ROOT "/m0", 0, 0));
    show("mknod existing", sc3(LG_NR_mknod, LG_ROOT "/f", 0010666, 0));
    show("mknod missing parent", sc3(LG_NR_mknod, LG_ROOT "/nope/q", 0010666, 0));
    show("mknod BAD", sc3(LG_NR_mknod, BADPTR, 0010666, 0));
    lg_done();
}