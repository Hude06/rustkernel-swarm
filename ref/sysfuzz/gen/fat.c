/* The *at() path syscalls: mknodat, fchownat, unlinkat, renameat, renameat2, linkat,
 * symlinkat, readlinkat, fchmodat, fchmodat2, faccessat, faccessat2, utimensat, openat2
 * (259-269, 280, 316, 437, 439, 452).
 *
 * Every generator first rebuilds a fixed tree under /scratch/t (fat_setup: removes any
 * leftover, then creates the same entries), makes seeded and directed calls, and prints
 * the tree it left behind (fat_tree: sorted names, type, mode, nlink, uid, gid, sizes,
 * symlink targets, device numbers).  Cases therefore never see each other's leftovers,
 * and the printed tree pins down what every mutating call really did.
 *   /scratch/t/f "data\n" 0644   g "" 0600   x "" 0000   d/ 0755   d/e "e\n" 0644
 *   e/ 0700   s -> f   dl -> d   z -> nowhere   loop -> loop
 * Never printed: inode numbers, directory sizes, times a case did not set, addresses.
 * The fixture tree elsewhere (/fixture, /scratch, /tmp) is never modified. */
#define FT_AT_FDCWD -100
#define FT_O_RDONLY 0
#define FT_O_WRONLY 1
#define FT_O_RDWR 2
#define FT_O_CREAT 0100
#define FT_O_EXCL 0200
#define FT_O_TRUNC 01000
#define FT_O_DIRECTORY 0200000
#define FT_O_PATH 010000000
#define FT_AT_SYMLINK_NOFOLLOW 0x100
#define FT_AT_REMOVEDIR 0x200
#define FT_AT_EACCESS 0x200
#define FT_AT_SYMLINK_FOLLOW 0x400

/* x86-64 numbers (ref/syscall_64.tbl). */
#define FT_NR_symlink 88
#define FT_NR_chmod 90
#define FT_NR_mknodat 259
#define FT_NR_fchownat 260
#define FT_NR_unlinkat 263
#define FT_NR_renameat 264
#define FT_NR_linkat 265
#define FT_NR_symlinkat 266
#define FT_NR_readlinkat 267
#define FT_NR_fchmodat 268
#define FT_NR_faccessat 269
#define FT_NR_utimensat 280
#define FT_NR_renameat2 316
#define FT_NR_openat2 437
#define FT_NR_faccessat2 439
#define FT_NR_fchmodat2 452

#define FT_ROOT "/scratch/t"

/* struct stat (x86-64): nlink @16, mode @24, uid @28, gid @32, rdev @40, size @48,
 * atim @72, mtim @88 (each a {sec, nsec} pair). */
#define FT_MODE(st) (*(u32 *)((st) + 24))
#define FT_FMT(st) (FT_MODE(st) & 0170000)

static void ft_lstat(const char *p, u8 *st) {
    memset_(st, 0, 144);
    sc4(NR_newfstatat, FT_AT_FDCWD, p, st, FT_AT_SYMLINK_NOFOLLOW);
}

/* Remove p and everything under it; ignore errors (the path may not exist). */
static void ft_rmrf(const char *p) {
    u8 st[144];
    ft_lstat(p, st);
    if (FT_FMT(st) == 0040000) {
        static char names[32][40];
        int cnt = 0;
        i64 fd = sc4(NR_openat, FT_AT_FDCWD, p, FT_O_RDONLY | FT_O_DIRECTORY, 0);
        if (fd >= 0) {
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
        }
        for (int i = 0; i < cnt; i++) {
            char c[160]; char *o = c;
            const char *a = p;
            while (*a) *o++ = *a++;
            *o++ = '/';
            const char *b = names[i];
            while (*b) *o++ = *b++;
            *o = 0;
            ft_rmrf(c);
        }
        sc3(FT_NR_unlinkat, FT_AT_FDCWD, p, FT_AT_REMOVEDIR);
    } else {
        sc3(FT_NR_unlinkat, FT_AT_FDCWD, p, 0);
    }
}

static void ft_mkdir(const char *p, u64 mode) { sc3(NR_mkdirat, FT_AT_FDCWD, p, mode); }

static void ft_file(const char *p, const char *data, u64 mode) {
    i64 fd = sc4(NR_openat, FT_AT_FDCWD, p, FT_O_RDWR | FT_O_CREAT | FT_O_TRUNC, mode);
    if (fd >= 0) {
        if (*data) sc3(NR_write, fd, data, strlen_(data));
        sc1(NR_close, fd);
    }
    sc2(FT_NR_chmod, p, mode);
}

static void ft_symlink(const char *to, const char *from) { sc2(FT_NR_symlink, to, from); }

static void ft_setup(void) {
    ft_rmrf(FT_ROOT);
    ft_mkdir(FT_ROOT, 0755);
    ft_file(FT_ROOT "/f", "data\n", 0644);
    ft_file(FT_ROOT "/g", "", 0600);
    ft_file(FT_ROOT "/x", "", 0000);
    ft_mkdir(FT_ROOT "/d", 0755);
    ft_file(FT_ROOT "/d/e", "e\n", 0644);
    ft_mkdir(FT_ROOT "/e", 0700);
    ft_symlink("f", FT_ROOT "/s");
    ft_symlink("d", FT_ROOT "/dl");
    ft_symlink("nowhere", FT_ROOT "/z");
    ft_symlink("loop", FT_ROOT "/loop");
}

static void ft_showtime(const char *lab, const u8 *st, int off) {
    puts_(lab); putd(*(i64 *)(st + off)); puts_("."); putu(*(u64 *)(st + off + 8));
}
#define FT_ATIM 72
#define FT_MTIM 88

/* One line per entry, depth first, children sorted: the order a directory lists in
 * is not part of the contract. */
static void ft_tree(const char *p, const char *rel) {
    u8 st[144];
    ft_lstat(p, st);
    puts_("  "); puts_(rel);
    u32 fmt = FT_FMT(st);
    puts_(fmt == 0100000 ? " file" : fmt == 0040000 ? " dir" : fmt == 0120000 ? " link"
         : fmt == 0010000 ? " fifo" : fmt == 0020000 ? " chr" : fmt == 0060000 ? " blk"
         : fmt == 0140000 ? " sock" : " ?");
    puts_(" mode="); putx(FT_MODE(st) & 07777);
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
        i64 n = sc4(FT_NR_readlinkat, FT_AT_FDCWD, p, tg, sizeof tg);
        puts_(" -> \"");
        if (n > 0) { size_t L = (size_t)n; if (L > 40) L = 40; for (i64 i = 0; i < (i64)L; i++) putc_(tg[i]); }
        putc_('"');
    }
    putc_('\n');
    if (fmt == 0040000) {
        static char names[32][40];
        int cnt = 0;
        i64 fd = sc4(NR_openat, FT_AT_FDCWD, p, FT_O_RDONLY | FT_O_DIRECTORY, 0);
        if (fd >= 0) {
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
        }
        for (int a = 0; a < cnt; a++)
            for (int b = a + 1; b < cnt; b++) {
                const char *x = names[a], *y = names[b];
                while (*x && *x == *y) { x++; y++; }
                if ((u8)*x > (u8)*y) {
                    char t[40];
                    for (int k = 0; k < 40; k++) { t[k] = names[a][k]; names[a][k] = names[b][k]; names[b][k] = t[k]; }
                }
            }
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
            ft_tree(c, r);
        }
    }
}

static void ft_done(void) {
    puts_("tree:\n");
    ft_tree(FT_ROOT, "t");
}

static i64 ft_open(rng_t *r, const char *p) {
    return sc4(NR_openat, FT_AT_FDCWD, p, FT_O_RDONLY, 0);
}

GEN(mknodat) {
    ft_setup();
    show("mknodat fifo", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/fifo", 0010666, 0));
    show("mknodat chr 5:1", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/chr", 0020666, (5 << 8) | 1));
    show("mknodat blk 7:0", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/blk", 0060600, (7 << 8) | 0));
    show("mknodat sock", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/sock", 0140666, 0));
    show("mknodat reg", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/reg", 0100644, 0));
    show("mknodat mode0", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/m0", 0, 0));
    show("mknodat existing", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/f", 0010666, 0));
    show("mknodat on dir", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/d", 0010666, 0));
    show("mknodat missing parent", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/nope/q", 0010666, 0));
    show("mknodat BAD", sc4(FT_NR_mknodat, FT_AT_FDCWD, BADPTR, 0010666, 0));
    show("mknodat dir mode", sc4(FT_NR_mknodat, FT_AT_FDCWD, FT_ROOT "/dm", 0040755, 0));
    show("mknodat(77)", sc4(FT_NR_mknodat, 77, "q", 0010666, 0));
    ft_done();
}

GEN(fchownat) {
    ft_setup();
    show("fchownat f 1000:1000", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/f", 1000, 1000, 0));
    show("fchownat x", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/x", 0, 0, 0));
    show("fchownat s NOFOLLOW", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/s", 7, 7, FT_AT_SYMLINK_NOFOLLOW));
    show("fchownat s follow", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/s", 0, 0, 0));
    show("fchownat dl NOFOLLOW", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/dl", 3, 4, FT_AT_SYMLINK_NOFOLLOW));
    show("fchownat z NOFOLLOW", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/z", 5, 5, FT_AT_SYMLINK_NOFOLLOW));
    show("fchownat d", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/d", 9, 9, 0));
    i64 dfd = ft_open(r, FT_ROOT "/d");
    puts_("fchownat(dfd, \"e\") = ");
    putret(dfd >= 0 ? sc5(FT_NR_fchownat, dfd, "e", 11, 11, 0) : dfd);
    putc_('\n');
    if (dfd >= 0) sc1(NR_close, dfd);
    show("fchownat missing", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/nope", 0, 0, 0));
    show("fchownat BAD", sc5(FT_NR_fchownat, FT_AT_FDCWD, BADPTR, 0, 0, 0));
    show("fchownat(77)", sc5(FT_NR_fchownat, 77, "f", 0, 0, 0));
    show("fchownat flag 0x200", sc5(FT_NR_fchownat, FT_AT_FDCWD, FT_ROOT "/g", 0, 0, 0x200));
    ft_done();
}

GEN(unlinkat) {
    ft_setup();
    show("unlinkat g", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/g", 0));
    show("unlinkat x", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/x", 0));
    show("unlinkat s", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/s", 0));
    show("unlinkat z", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/z", 0));
    show("unlinkat loop", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/loop", 0));
    show("unlinkat d REMOVEDIR", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/d", FT_AT_REMOVEDIR));
    show("unlinkat e REMOVEDIR", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/d/e", FT_AT_REMOVEDIR));
    show("unlinkat d noflag", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/d", 0));
    show("unlinkat s NOFOLLOW|RM", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/s", FT_AT_REMOVEDIR | FT_AT_SYMLINK_NOFOLLOW));
    show("unlinkat missing", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/nope", 0));
    show("unlinkat BAD", sc3(FT_NR_unlinkat, FT_AT_FDCWD, BADPTR, 0));
    show("unlinkat(77)", sc3(FT_NR_unlinkat, 77, "f", 0));
    show("unlinkat flag 0x400", sc3(FT_NR_unlinkat, FT_AT_FDCWD, FT_ROOT "/f", 0x400));
    ft_done();
}

GEN(renameat) {
    ft_setup();
    show("renameat f->g (replace)", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/g"));
    show("renameat d/e->f2", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/d/e", FT_AT_FDCWD, FT_ROOT "/f2"));
    show("renameat dl->s2", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/dl", FT_AT_FDCWD, FT_ROOT "/s2"));
    show("renameat f->d (EISDIR)", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/d"));
    show("renameat d->g (ENOTDIR)", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/d", FT_AT_FDCWD, FT_ROOT "/g"));
    show("renameat into missing", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/nope/x"));
    show("renameat self", sc4(FT_NR_renameat, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/f"));
    show("renameat BAD", sc4(FT_NR_renameat, FT_AT_FDCWD, BADPTR, FT_AT_FDCWD, FT_ROOT "/f"));
    show("renameat(77)", sc4(FT_NR_renameat, 77, "f", FT_AT_FDCWD, FT_ROOT "/f"));
    ft_done();
}

#define FT_RENAME_NOREPLACE 1
#define FT_RENAME_EXCHANGE 2
#define FT_RENAME_WHITEOUT 4

GEN(renameat2) {
    ft_setup();
    ft_file(FT_ROOT "/n1", "n1\n", 0644);
    ft_file(FT_ROOT "/n2", "n2\n", 0644);
    show("renameat2 n1->n3 NOREPLACE", sc5(FT_NR_renameat2, FT_AT_FDCWD, FT_ROOT "/n1", FT_AT_FDCWD, FT_ROOT "/n3", FT_RENAME_NOREPLACE));
    show("renameat2 n1->f NOREPLACE", sc5(FT_NR_renameat2, FT_AT_FDCWD, FT_ROOT "/n1", FT_AT_FDCWD, FT_ROOT "/f", FT_RENAME_NOREPLACE));
    show("renameat2 f<->g EXCHANGE", sc5(FT_NR_renameat2, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/g", FT_RENAME_EXCHANGE));
    show("renameat2 d/e->w WHITEOUT", sc5(FT_NR_renameat2, FT_AT_FDCWD, FT_ROOT "/d/e", FT_AT_FDCWD, FT_ROOT "/w", FT_RENAME_WHITEOUT));
    show("renameat2 bad flag", sc5(FT_NR_renameat2, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/g", 0x100));
    show("renameat2 missing old", sc5(FT_NR_renameat2, FT_AT_FDCWD, FT_ROOT "/nope", FT_AT_FDCWD, FT_ROOT "/g", 0));
    show("renameat2 BAD", sc5(FT_NR_renameat2, FT_AT_FDCWD, BADPTR, FT_AT_FDCWD, FT_ROOT "/g", 0));
    show("renameat2(77)", sc5(FT_NR_renameat2, 77, "f", FT_AT_FDCWD, FT_ROOT "/g", 0));
    ft_done();
}

GEN(linkat) {
    ft_setup();
    show("linkat f->h", sc5(FT_NR_linkat, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/h", 0));
    show("linkat s->h2 FOLLOW", sc5(FT_NR_linkat, FT_AT_FDCWD, FT_ROOT "/s", FT_AT_FDCWD, FT_ROOT "/h2", FT_AT_SYMLINK_FOLLOW));
    show("linkat s->h3 noflag", sc5(FT_NR_linkat, FT_AT_FDCWD, FT_ROOT "/s", FT_AT_FDCWD, FT_ROOT "/h3", 0));
    show("linkat z->h4 FOLLOW", sc5(FT_NR_linkat, FT_AT_FDCWD, FT_ROOT "/z", FT_AT_FDCWD, FT_ROOT "/h4", FT_AT_SYMLINK_FOLLOW));
    show("linkat f->f EEXIST", sc5(FT_NR_linkat, FT_AT_FDCWD, FT_ROOT "/f", FT_AT_FDCWD, FT_ROOT "/f", 0));
    show("linkat missing", sc5(FT_NR_linkat, FT_AT_FDCWD, FT_ROOT "/nope", FT_AT_FDCWD, FT_ROOT "/h5", 0));
    show("linkat BAD", sc5(FT_NR_linkat, FT_AT_FDCWD, BADPTR, FT_AT_FDCWD, FT_ROOT "/h6", 0));
    show("linkat(77)", sc5(FT_NR_linkat, 77, "f", FT_AT_FDCWD, FT_ROOT "/h7", 0));
    ft_done();
}

GEN(symlinkat) {
    ft_setup();
    show("symlinkat newtarget->n1", sc3(FT_NR_symlinkat, "newtarget", FT_AT_FDCWD, FT_ROOT "/n1"));
    show("symlinkat onto s", sc3(FT_NR_symlinkat, "f", FT_AT_FDCWD, FT_ROOT "/s"));
    show("symlinkat BAD target", sc3(FT_NR_symlinkat, BADPTR, FT_AT_FDCWD, FT_ROOT "/n2"));
    show("symlinkat missing dir", sc3(FT_NR_symlinkat, "q", FT_AT_FDCWD, FT_ROOT "/nope/q"));
    i64 dfd = ft_open(r, FT_ROOT "/d");
    puts_("symlinkat(\"q\", dfd, \"q\") = ");
    putret(dfd >= 0 ? sc3(FT_NR_symlinkat, "q", dfd, "q") : dfd);
    putc_('\n');
    if (dfd >= 0) sc1(NR_close, dfd);
    show("symlinkat(77)", sc3(FT_NR_symlinkat, "q", 77, "q"));
    ft_done();
}

GEN(readlinkat) {
    ft_setup();
    char buf[80];
    struct { const char *lab; const char *p; size_t sz; int bad; } cs[] = {
        {"s", FT_ROOT "/s", 0, 0}, {"z", FT_ROOT "/z", 0, 0}, {"loop", FT_ROOT "/loop", 0, 0},
        {"f", FT_ROOT "/f", 0, 0}, {"d", FT_ROOT "/d", 0, 0},
        {"s tiny", FT_ROOT "/s", 2, 0}, {"s zero", FT_ROOT "/s", 0, 0},
        {"s BAD", FT_ROOT "/s", 0, 1},
    };
    for (size_t i = 0; i < sizeof cs / sizeof cs[0]; i++) {
        puts_("readlinkat "); puts_(cs[i].lab); puts_(" = ");
        i64 n = sc4(FT_NR_readlinkat, FT_AT_FDCWD, cs[i].p, cs[i].bad ? (void *)BADPTR : buf, cs[i].sz);
        putret(n);
        if (n > 0 && !cs[i].bad) { puts_(" \""); for (i64 k = 0; k < n; k++) putc_(buf[k]); puts_("\""); }
        putc_('\n');
    }
    show("readlinkat(77)", sc4(FT_NR_readlinkat, 77, FT_ROOT "/s", buf, sizeof buf));
    ft_done();
}

GEN(fchmodat) {
    ft_setup();
    show("fchmodat f 0600", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/f", 0600, 0));
    show("fchmodat s 0777 follow", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/s", 0777, 0));
    show("fchmodat s 0700 NOFOLLOW", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/s", 0700, FT_AT_SYMLINK_NOFOLLOW));
    show("fchmodat d 0700", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/d", 0700, 0));
    show("fchmodat x 0644", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/x", 0644, 0));
    show("fchmodat missing", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/nope", 0644, 0));
    show("fchmodat BAD", sc4(FT_NR_fchmodat, FT_AT_FDCWD, BADPTR, 0644, 0));
    show("fchmodat flag 0x200", sc4(FT_NR_fchmodat, FT_AT_FDCWD, FT_ROOT "/f", 0644, 0x200));
    show("fchmodat(77)", sc4(FT_NR_fchmodat, 77, "f", 0644, 0));
    ft_done();
}

GEN(fchmodat2) {
    ft_setup();
    show("fchmodat2 f 0600", sc3(FT_NR_fchmodat2, FT_ROOT "/f", 0600, 0));
    show("fchmodat2 s 0777 follow", sc3(FT_NR_fchmodat2, FT_ROOT "/s", 0777, 0));
    show("fchmodat2 s 0700 NOFOLLOW", sc3(FT_NR_fchmodat2, FT_ROOT "/s", 0700, FT_AT_SYMLINK_NOFOLLOW));
    show("fchmodat2 d 0700", sc3(FT_NR_fchmodat2, FT_ROOT "/d", 0700, 0));
    show("fchmodat2 missing", sc3(FT_NR_fchmodat2, FT_ROOT "/nope", 0644, 0));
    show("fchmodat2 BAD", sc3(FT_NR_fchmodat2, BADPTR, 0644, 0));
    show("fchmodat2 flag 0x8000", sc3(FT_NR_fchmodat2, FT_ROOT "/f", 0644, 0x8000));
    ft_done();
}

#define FT_W_OK 4
#define FT_R_OK 2
#define FT_X_OK 1

GEN(faccessat) {
    ft_setup();
    static const char *const am[] = {"F", "W", "R", "X", "WRX"};
    static const u64 av[] = {0, FT_W_OK, FT_R_OK, FT_X_OK, FT_R_OK | FT_W_OK | FT_X_OK};
    static const char *const pp[] = {FT_ROOT "/f", FT_ROOT "/x", FT_ROOT "/d", FT_ROOT "/s", FT_ROOT "/z", FT_ROOT "/nope"};
    for (int i = 0; i < 5; i++)
        for (int k = 0; k < 6; k++) {
            puts_("faccessat "); puts_(pp[k]); puts_(" "); puts_(am[i]); puts_(" = ");
            putret(sc4(FT_NR_faccessat, FT_AT_FDCWD, pp[k], av[i], 0));
            putc_('\n');
        }
    show("faccessat f EACCESS", sc4(FT_NR_faccessat, FT_AT_FDCWD, FT_ROOT "/f", FT_R_OK, FT_AT_EACCESS));
    show("faccessat bad mode", sc4(FT_NR_faccessat, FT_AT_FDCWD, FT_ROOT "/f", 0x100, 0));
    show("faccessat flag 0x400", sc4(FT_NR_faccessat, FT_AT_FDCWD, FT_ROOT "/f", 0, 0x400));
    show("faccessat BAD", sc4(FT_NR_faccessat, FT_AT_FDCWD, BADPTR, 0, 0));
    show("faccessat(77)", sc4(FT_NR_faccessat, 77, "f", 0, 0));
    ft_done();
}

GEN(faccessat2) {
    ft_setup();
    show("faccessat2 f F", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/f", 0, 0));
    show("faccessat2 x R (root)", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/x", FT_R_OK, 0));
    show("faccessat2 x R EACCESS", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/x", FT_R_OK, FT_AT_EACCESS));
    show("faccessat2 s X NOFOLLOW", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/s", FT_X_OK, FT_AT_SYMLINK_NOFOLLOW));
    show("faccessat2 z F", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/z", 0, 0));
    show("faccessat2 bad mode", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/f", 0x100, 0));
    show("faccessat2 flag 0x8000", sc4(FT_NR_faccessat2, FT_AT_FDCWD, FT_ROOT "/f", 0, 0x8000));
    show("faccessat2 BAD", sc4(FT_NR_faccessat2, FT_AT_FDCWD, BADPTR, 0, 0));
    show("faccessat2(77)", sc4(FT_NR_faccessat2, 77, "f", 0, 0));
    ft_done();
}

GEN(utimensat) {
    ft_setup();
    /* utimensat's times argument is struct timespec times[2]: [0] = atime, [1] = mtime. */
    static i64 t1[4] = {1000000000, 500000000, 2000000000, 0};
    static i64 tn[4] = {1073741823, 1073741823, 1073741823, 1073741823};   /* UTIME_NOW  = (1<<30)-1 */
    static i64 to[4] = {1073741822, 1073741822, 1073741822, 1073741822};   /* UTIME_OMIT = (1<<30)-2 */
    static i64 tbig[4] = {1000000000, 1000000000, 0, 0};                   /* nsec too big */
    show("utimensat f fixed", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/f", t1, 0));
    u8 st[144];
    ft_lstat(FT_ROOT "/f", st);
    puts_("  f after: "); ft_showtime("atime=", st, FT_ATIM); puts_(" "); ft_showtime("mtime=", st, FT_MTIM); putc_('\n');
    show("utimensat f now", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/f", tn, 0));
    show("utimensat f fixed again", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/f", t1, 0));
    show("utimensat f omit both", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/f", to, 0));
    ft_lstat(FT_ROOT "/f", st);
    puts_("  f after omit both (must equal fixed): ");
    ft_showtime("atime=", st, FT_ATIM); puts_(" "); ft_showtime("mtime=", st, FT_MTIM); putc_('\n');
    show("utimensat s NOFOLLOW", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/s", t1, FT_AT_SYMLINK_NOFOLLOW));
    ft_lstat(FT_ROOT "/s", st);
    puts_("  s: "); ft_showtime("atime=", st, FT_ATIM); puts_(" "); ft_showtime("mtime=", st, FT_MTIM); putc_('\n');
    show("utimensat d", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/d", t1, 0));
    show("utimensat big nsec", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/g", tbig, 0));
    show("utimensat missing", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/nope", t1, 0));
    show("utimensat BAD", sc4(FT_NR_utimensat, FT_AT_FDCWD, BADPTR, t1, 0));
    show("utimensat flag 0x200", sc4(FT_NR_utimensat, FT_AT_FDCWD, FT_ROOT "/f", t1, 0x200));
    show("utimensat(77)", sc4(FT_NR_utimensat, 77, "f", t1, 0));
    ft_done();
}

#define FT_RESOLVE_NO_SYMLINKS 1
#define FT_RESOLVE_NO_XDEV 2
#define FT_RESOLVE_NO_MAGICLINKS 4
#define FT_RESOLVE_BENEATH 8
#define FT_RESOLVE_IN_ROOT 16

GEN(openat2) {
    ft_setup();
    struct { u64 flags, mode, resolve; } how;
    static char o2[64];
    /* size must be the size of the struct the kernel sees: 24 bytes. */
    how.flags = FT_O_RDWR | FT_O_CREAT; how.mode = 0644; how.resolve = 0;
    i64 fd = sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/o1", &how, 24);
    show("openat2 create o1", fd);
    if (fd >= 0) { sc3(NR_write, fd, "o1\n", 3); sc1(NR_close, fd); }
    how.flags = FT_O_RDONLY; how.mode = 0; how.resolve = 0;
    fd = sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 24);
    show("openat2 open f", fd);
    if (fd >= 0) sc1(NR_close, fd);
    how.flags = FT_O_RDONLY | FT_O_DIRECTORY;
    fd = sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/d", &how, 24);
    show("openat2 open d", fd);
    if (fd >= 0) sc1(NR_close, fd);
    how.flags = FT_O_PATH;
    fd = sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/s", &how, 24);
    show("openat2 O_PATH s", fd);
    if (fd >= 0) sc1(NR_close, fd);
    how.flags = FT_O_RDONLY; how.resolve = FT_RESOLVE_NO_SYMLINKS;
    show("openat2 s NO_SYMLINKS", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/s", &how, 24));
    show("openat2 f NO_SYMLINKS", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 24));
    how.resolve = FT_RESOLVE_BENEATH;
    show("openat2 f BENEATH", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 24));
    show("openat2 d/.. BENEATH", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/d/..", &how, 24));
    how.resolve = FT_RESOLVE_IN_ROOT;
    show("openat2 f IN_ROOT", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 24));
    how.resolve = 0x100;
    show("openat2 bad resolve", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 24));
    how.resolve = 0;
    show("openat2 size 8", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 8));
    show("openat2 size 32", sc4(FT_NR_openat2, FT_AT_FDCWD, FT_ROOT "/f", &how, 32));
    show("openat2 BAD", sc4(FT_NR_openat2, FT_AT_FDCWD, BADPTR, &how, 24));
    show("openat2(77)", sc4(FT_NR_openat2, 77, "f", &how, 24));
    (void)o2;
    ft_done();
}