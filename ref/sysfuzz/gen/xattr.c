/* Extended-attribute syscalls: setxattr, lsetxattr, fsetxattr, getxattr,
 * lgetxattr, fgetxattr, listxattr, llistxattr, flistxattr, removexattr,
 * lremovexattr, fremovexattr (188-199).
 * Verified against Linux 6.12 on the harness initramfs.  The reference root
 * stores real xattrs: user.* and trusted.* names reach filesystem handlers
 * (set -> 0 and the value reads back, list shows the stored names, remove
 * -> 0, XATTR_CREATE over an existing name -> -EEXIST, XATTR_REPLACE over
 * a missing one -> -ENODATA), security.* is answered by the no-LSM fallback
 * (-ENODATA on get), and system.posix_acl_* by the VFS ACL layer (get unset
 * -> -ENODATA, remove -> 0, a well-formed empty acl -> 0, a malformed one
 * -> -EINVAL; on a symlink -> -EOPNOTSUPP).  Names with no handler (User.*,
 * system.test) answer -EOPNOTSUPP.  The VFS rules exercised here: an empty
 * name suffix ("user.") -> -EINVAL, names of 256+ bytes -> -ERANGE, set
 * sizes above 65536 -> -E2BIG, unknown flag bits -> -EINVAL before the path
 * is looked up, user.* on symlinks and char devices -> -EPERM on write and
 * -ENODATA on read, a self-referential symlink -> -ELOOP, and -EBADF,
 * -EFAULT, -ENOENT and -ENOTDIR on the f* family and on bad paths.  The
 * directed round trips store user.probe / trusted.probe and read, list and
 * remove them back, so the stored-value path is covered on every seed.
 * The fixture tree the harness puts in the initramfs:
 *   /fixture/a.txt  /fixture/b.bin  /fixture/empty  /fixture/link -> a.txt
 *   /fixture/dir/{x,y,sub/}   /scratch/ (empty, writable)   /tmp/
 * Only return values, errno names, sizes, stored bytes and fd numbers are
 * printed; addresses, times, inode numbers and anything else that can
 * differ between runs are never printed. */
#define O_RDONLY 0
#define AT_FDCWD -100
#define XATTR_CREATE 1
#define XATTR_REPLACE 2
#define XA_SIZE_MAX 65536

#define NR_symlink 88
#define NR_setxattr 188
#define NR_lsetxattr 189
#define NR_fsetxattr 190
#define NR_getxattr 191
#define NR_lgetxattr 192
#define NR_fgetxattr 193
#define NR_listxattr 194
#define NR_llistxattr 195
#define NR_flistxattr 196
#define NR_removexattr 197
#define NR_lremovexattr 198
#define NR_fremovexattr 199

static const char *const XA_PATHS[] = {
    "/fixture/a.txt", "/fixture/b.bin", "/fixture/empty", "/fixture/link",
    "/fixture/dir", "/fixture/dir/sub", "/scratch", "/tmp",
    "/dev/console", "/dev/null",
    "/missing", "/missing/deep", "/fixture/a.txt/x", "/fixture/dir/nope",
    "/scratch/xloop",
};
#define NXA_PATHS (sizeof XA_PATHS / sizeof XA_PATHS[0])

static const char *const XA_NAMES[] = {
    "user.test", "user.", "trusted.test", "security.test", "system.test",
    "system.posix_acl_access", "system.posix_acl_default", "User.test",
};
#define NXA_NAMES (sizeof XA_NAMES / sizeof XA_NAMES[0])

static const char *const XA_FDS[] = {
    "/fixture/a.txt", "/fixture/dir", "/fixture/link", "/dev/null", "/scratch",
};
#define NXA_FDS (sizeof XA_FDS / sizeof XA_FDS[0])

static u8 XA_BUF[65544];
static int xa_buf_done;
static u8 *xa_buf(void) {
    if (!xa_buf_done) {
        xa_buf_done = 1;
        for (size_t i = 0; i < sizeof XA_BUF; i++) XA_BUF[i] = (u8)(i * 7 + 1);
    }
    return XA_BUF;
}

static char XA_LONG[257];
static int xa_long_done;
static const char *xa_pickname(rng_t *r) {
    if (chance(r, 6)) return (const char *)BADPTR;
    if (chance(r, 5)) return "";
    if (!xa_long_done) {
        xa_long_done = 1;
        for (int i = 0; i < 5; i++) XA_LONG[i] = "user."[i];
        for (int i = 5; i < 256; i++) XA_LONG[i] = 'a';
        XA_LONG[256] = 0;
    }
    if (chance(r, 5)) return XA_LONG;
    return XA_NAMES[below(r, NXA_NAMES)];
}

static unsigned xa_ensure_done;
static void xa_ensure(void) {
    if (xa_ensure_done) return;
    xa_ensure_done = 1;
    sc2(NR_symlink, "/scratch/xloop", "/scratch/xloop");
}

static const char *xat_anypath(rng_t *r) {
    if (chance(r, 6)) return (const char *)BADPTR;
    return XA_PATHS[below(r, NXA_PATHS)];
}

static void xa_showstr(const char *s) {
    if (s == (const char *)BADPTR) { puts_("BAD"); return; }
    putc_('"');
    size_t n = strlen_(s);
    if (n > 40) { for (size_t i = 0; i < 40; i++) putc_(s[i]); puts_("..."); }
    else puts_(s);
    putc_('"');
}

static i64 xa_open(rng_t *r) { return sc4(NR_openat, AT_FDCWD, XA_FDS[below(r, NXA_FDS)], O_RDONLY, 0); }

static i64 xa_badfd(rng_t *r) { static const i64 b[] = { -1, 77, 500 }; return b[below(r, 3)]; }

static void xa_close(i64 fd) { if (fd >= 0) show("close", sc1(NR_close, fd)); }

static void xa_showlist(const u8 *b, i64 n) {
    putc_(' '); putc_('[');
    i64 off = 0;
    int first = 1;
    while (off < n) {
        i64 len = 0;
        while (off + len < n && b[off + len]) len++;
        if (!first) putc_(' ');
        first = 0;
        for (i64 i = 0; i < len; i++) putc_((char)b[off + i]);
        off += len + 1;
    }
    putc_(']');
}

static void xa_set(rng_t *r, i64 nr, int usefd) {
    const char *p = xat_anypath(r);
    i64 fd = usefd ? (chance(r, 20) ? xa_badfd(r) : xa_open(r)) : 0;
    const char *nm = xa_pickname(r);
    u64 fl = PICK(r, 0, XATTR_CREATE, XATTR_REPLACE, XATTR_CREATE | XATTR_REPLACE, 0x100, 0x8000);
    u64 size = PICK(r, 0, 1, 3, 16, 255, XA_SIZE_MAX, XA_SIZE_MAX + 1);
    const u8 *v = chance(r, 8) ? (const u8 *)BADPTR : xa_buf();
    if (usefd) { puts_("fsetxattr(fd="); putd(fd); }
    else { puts_("setxattr("); xa_showstr(p); }
    puts_(", "); xa_showstr(nm);
    puts_(", "); putu(size);
    puts_(", "); putx(fl);
    puts_(") = ");
    putret(usefd ? sc5(nr, fd, nm, v, size, fl) : sc5(nr, p, nm, v, size, fl));
    putc_('\n');
    if (usefd) xa_close(fd);
}

static void xa_get(rng_t *r, i64 nr, int usefd) {
    const char *p = xat_anypath(r);
    i64 fd = usefd ? (chance(r, 20) ? xa_badfd(r) : xa_open(r)) : 0;
    const char *nm = xa_pickname(r);
    u64 size = PICK(r, 0, 1, 16, 256, XA_SIZE_MAX, 100000);
    u8 *v = chance(r, 6) ? (u8 *)BADPTR : xa_buf();
    if (usefd) { puts_("fgetxattr(fd="); putd(fd); }
    else { puts_("getxattr("); xa_showstr(p); }
    puts_(", "); xa_showstr(nm);
    puts_(", "); putu(size);
    puts_(") = ");
    i64 ret = usefd ? sc4(nr, fd, nm, v, size) : sc4(nr, p, nm, v, size);
    putret(ret);
    if (ret > 0 && v != (u8 *)BADPTR) { puts_(" "); puthex_bytes(v, (size_t)(ret > 32 ? 32 : ret)); }
    putc_('\n');
    if (usefd) xa_close(fd);
}

static void xa_list(rng_t *r, i64 nr, int usefd) {
    const char *p = xat_anypath(r);
    i64 fd = usefd ? (chance(r, 20) ? xa_badfd(r) : xa_open(r)) : 0;
    u64 size = PICK(r, 0, 1, 16, 256, XA_SIZE_MAX, 100000);
    u8 *list = chance(r, 6) ? (u8 *)BADPTR : xa_buf();
    if (usefd) { puts_("flistxattr(fd="); putd(fd); }
    else { puts_("listxattr("); xa_showstr(p); }
    puts_(", "); putu(size);
    puts_(") = ");
    i64 ret = usefd ? sc3(nr, fd, list, size) : sc3(nr, p, list, size);
    putret(ret);
    if (ret > 0 && list != (u8 *)BADPTR) xa_showlist(list, ret);
    putc_('\n');
    if (usefd) xa_close(fd);
}

static void xa_rm(rng_t *r, i64 nr, int usefd) {
    const char *p = xat_anypath(r);
    i64 fd = usefd ? (chance(r, 20) ? xa_badfd(r) : xa_open(r)) : 0;
    const char *nm = xa_pickname(r);
    if (usefd) { puts_("fremovexattr(fd="); putd(fd); }
    else { puts_("removexattr("); xa_showstr(p); }
    puts_(", "); xa_showstr(nm);
    puts_(") = ");
    putret(usefd ? sc2(nr, fd, nm) : sc2(nr, p, nm));
    putc_('\n');
    if (usefd) xa_close(fd);
}

GEN(setxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_set(r, NR_setxattr, 0);
    show("setxattr(\"/missing\", \"user.test\", 3, 0)", sc5(NR_setxattr, "/missing", "user.test", xa_buf(), 3, 0));
    show("setxattr(\"/dev/console\", \"user.test\", 3, 0)", sc5(NR_setxattr, "/dev/console", "user.test", xa_buf(), 3, 0));
    show("setxattr(\"/scratch/xloop\", \"user.test\", 3, 0)", sc5(NR_setxattr, "/scratch/xloop", "user.test", xa_buf(), 3, 0));
    show("setxattr(\"/fixture/a.txt\", \"\", 3, 0)", sc5(NR_setxattr, "/fixture/a.txt", "", xa_buf(), 3, 0));
    show("setxattr(\"/fixture/a.txt\", \"user.test\", 65537, 0)", sc5(NR_setxattr, "/fixture/a.txt", "user.test", xa_buf(), 65537, 0));
    show("setxattr(\"/fixture/a.txt\", \"user.test\", 3, 3)", sc5(NR_setxattr, "/fixture/a.txt", "user.test", xa_buf(), 3, 3));
    show("setxattr(\"/fixture/empty\", \"user.probe\", 5, 1)", sc5(NR_setxattr, "/fixture/empty", "user.probe", xa_buf(), 5, 1));
    show("setxattr(\"/fixture/empty\", \"user.probe\", 5, 1)", sc5(NR_setxattr, "/fixture/empty", "user.probe", xa_buf(), 5, 1));
    show("setxattr(\"/fixture/empty\", \"user.probe\", 5, 2)", sc5(NR_setxattr, "/fixture/empty", "user.probe", xa_buf(), 5, 2));
}

GEN(lsetxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_set(r, NR_lsetxattr, 0);
    show("lsetxattr(\"/fixture/link\", \"user.test\", 3, 0)", sc5(NR_lsetxattr, "/fixture/link", "user.test", xa_buf(), 3, 0));
    show("lsetxattr(\"/fixture/dir\", \"trusted.test\", 3, 0)", sc5(NR_lsetxattr, "/fixture/dir", "trusted.test", xa_buf(), 3, 0));
    show("lsetxattr(\"/scratch/xloop\", \"user.test\", 3, 0)", sc5(NR_lsetxattr, "/scratch/xloop", "user.test", xa_buf(), 3, 0));
}

GEN(fsetxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_set(r, NR_fsetxattr, 1);
    show("fsetxattr(77, \"user.test\", 3, 0)", sc5(NR_fsetxattr, 77, "user.test", xa_buf(), 3, 0));
    i64 fd = sc4(NR_openat, AT_FDCWD, "/dev/null", O_RDONLY, 0);
    show("fsetxattr(devnull, \"user.test\", 3, 0)", sc5(NR_fsetxattr, fd, "user.test", xa_buf(), 3, 0));
    xa_close(fd);
}

GEN(getxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_get(r, NR_getxattr, 0);
    show("getxattr(\"/missing\", \"user.test\", 16)", sc4(NR_getxattr, "/missing", "user.test", xa_buf(), 16));
    show("getxattr(\"/fixture/link\", \"user.test\", 16)", sc4(NR_getxattr, "/fixture/link", "user.test", xa_buf(), 16));
    show("getxattr(\"/fixture/a.txt\", \"\", 16)", sc4(NR_getxattr, "/fixture/a.txt", "", xa_buf(), 16));
    show("setxattr(\"/fixture/empty\", \"user.probe\", 5, 0)", sc5(NR_setxattr, "/fixture/empty", "user.probe", xa_buf(), 5, 0));
    puts_("getxattr(\"/fixture/empty\", \"user.probe\", 256) = ");
    i64 rt = sc4(NR_getxattr, "/fixture/empty", "user.probe", xa_buf(), 256);
    putret(rt);
    if (rt > 0) { puts_(" "); puthex_bytes(xa_buf(), (size_t)rt); }
    putc_('\n');
}

GEN(lgetxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_get(r, NR_lgetxattr, 0);
    show("lgetxattr(\"/fixture/link\", \"user.test\", 16)", sc4(NR_lgetxattr, "/fixture/link", "user.test", xa_buf(), 16));
    show("lgetxattr(\"/fixture/link\", \"security.test\", 16)", sc4(NR_lgetxattr, "/fixture/link", "security.test", xa_buf(), 16));
    show("lgetxattr(\"/missing\", \"user.test\", 16)", sc4(NR_lgetxattr, "/missing", "user.test", xa_buf(), 16));
    show("lsetxattr(\"/fixture/dir\", \"trusted.probe\", 5, 0)", sc5(NR_lsetxattr, "/fixture/dir", "trusted.probe", xa_buf(), 5, 0));
    puts_("lgetxattr(\"/fixture/dir\", \"trusted.probe\", 256) = ");
    i64 rt = sc4(NR_lgetxattr, "/fixture/dir", "trusted.probe", xa_buf(), 256);
    putret(rt);
    if (rt > 0) { puts_(" "); puthex_bytes(xa_buf(), (size_t)rt); }
    putc_('\n');
}

GEN(fgetxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_get(r, NR_fgetxattr, 1);
    show("fgetxattr(77, \"user.test\", 16)", sc4(NR_fgetxattr, 77, "user.test", xa_buf(), 16));
    i64 fd = sc4(NR_openat, AT_FDCWD, "/dev/null", O_RDONLY, 0);
    show("fgetxattr(devnull, \"user.test\", 16)", sc4(NR_fgetxattr, fd, "user.test", xa_buf(), 16));
    xa_close(fd);
}

GEN(listxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_list(r, NR_listxattr, 0);
    show("listxattr(\"/fixture/dir\", 256)", sc3(NR_listxattr, "/fixture/dir", xa_buf(), 256));
    show("listxattr(\"/missing\", 256)", sc3(NR_listxattr, "/missing", xa_buf(), 256));
    show("listxattr(\"/fixture/a.txt\", 256)", sc3(NR_listxattr, "/fixture/a.txt", xa_buf(), 256));
    show("setxattr(\"/fixture/dir\", \"user.probe\", 5, 0)", sc5(NR_setxattr, "/fixture/dir", "user.probe", xa_buf(), 5, 0));
    puts_("listxattr(\"/fixture/dir\", 256) = ");
    i64 rt = sc3(NR_listxattr, "/fixture/dir", xa_buf(), 256);
    putret(rt);
    if (rt > 0) xa_showlist(xa_buf(), rt);
    putc_('\n');
}

GEN(llistxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_list(r, NR_llistxattr, 0);
    show("llistxattr(\"/fixture/link\", 256)", sc3(NR_llistxattr, "/fixture/link", xa_buf(), 256));
    show("llistxattr(\"/missing\", 256)", sc3(NR_llistxattr, "/missing", xa_buf(), 256));
    show("llistxattr(\"/fixture/a.txt\", 256)", sc3(NR_llistxattr, "/fixture/a.txt", xa_buf(), 256));
}

GEN(flistxattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_list(r, NR_flistxattr, 1);
    show("flistxattr(77, 256)", sc3(NR_flistxattr, 77, xa_buf(), 256));
    i64 fd = sc4(NR_openat, AT_FDCWD, "/dev/null", O_RDONLY, 0);
    show("flistxattr(devnull, 256)", sc3(NR_flistxattr, fd, xa_buf(), 256));
    xa_close(fd);
}

GEN(removexattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_rm(r, NR_removexattr, 0);
    show("removexattr(\"/dev/console\", \"user.test\")", sc2(NR_removexattr, "/dev/console", "user.test"));
    show("removexattr(\"/fixture/a.txt\", \"\")", sc2(NR_removexattr, "/fixture/a.txt", ""));
    show("removexattr(\"/missing\", \"user.test\")", sc2(NR_removexattr, "/missing", "user.test"));
    show("setxattr(\"/fixture/empty\", \"user.probe\", 5, 0)", sc5(NR_setxattr, "/fixture/empty", "user.probe", xa_buf(), 5, 0));
    show("removexattr(\"/fixture/empty\", \"user.probe\")", sc2(NR_removexattr, "/fixture/empty", "user.probe"));
}

GEN(lremovexattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_rm(r, NR_lremovexattr, 0);
    show("lremovexattr(\"/fixture/link\", \"user.test\")", sc2(NR_lremovexattr, "/fixture/link", "user.test"));
    show("lremovexattr(\"/fixture/a.txt/x\", \"user.test\")", sc2(NR_lremovexattr, "/fixture/a.txt/x", "user.test"));
    show("lremovexattr(\"/fixture/a.txt\", \"\")", sc2(NR_lremovexattr, "/fixture/a.txt", ""));
}

GEN(fremovexattr) {
    xa_ensure();
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) xa_rm(r, NR_fremovexattr, 1);
    show("fremovexattr(77, \"user.test\")", sc2(NR_fremovexattr, 77, "user.test"));
    i64 fd = sc4(NR_openat, AT_FDCWD, "/dev/null", O_RDONLY, 0);
    show("fremovexattr(devnull, \"user.test\")", sc2(NR_fremovexattr, fd, "user.test"));
    xa_close(fd);
}