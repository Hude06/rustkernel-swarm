/* xattr probes: nail down the ACL/security/flag matrix against the
 * reference. Not part of any check; run with boot ref/cand. */
#include "rt.h"
void *memset(void *d, int c, size_t n) { return memset_(d, c, n); }

#define AT_FDCWD (-100)
#define NR_setxattr 188
#define NR_lsetxattr 189
#define NR_getxattr 191
#define NR_lgetxattr 192
#define NR_listxattr 194
#define NR_llistxattr 195
#define NR_removexattr 197
#define NR_lremovexattr 198
#define NR_fsetxattr 190
#define NR_fgetxattr 193

static char BUF[70000];

static void xa_show(const char *s) { putc_('"'); puts_(s); putc_('"'); }

static void probe(const char *path, const char *name, size_t size, unsigned long flags) {
    puts_("set("); xa_show(path); puts_(" "); xa_show(name); putu(size); putx(flags); puts_(") = ");
    putret(sc5(NR_setxattr, path, name, BUF, size, flags));
    puts_(" get = ");
    putret(sc4(NR_getxattr, path, name, BUF, 256));
    if (sc4(NR_getxattr, path, name, BUF, 256) > 0) puts_(" [");
    puts_("] list = ");
    i64 lr = sc3(NR_listxattr, path, BUF, 256);
    putret(lr);
    if (lr > 0) {
        i64 off = 0; int first = 1;
        while (off < lr) {
            i64 len = 0;
            while (off + len < lr && BUF[off + len]) len++;
            if (!first) putc_(' ');
            first = 0;
            for (i64 i = 0; i < len; i++) putc_((char)BUF[off + i]);
            off += len + 1;
        }
    }
    puts_(" rm = ");
    putret(sc2(NR_removexattr, path, name));
    putc_('\n');
}

__attribute__((used)) void hello_main(void) {
    sc2(88, "/scratch/xloop", "/scratch/xloop"); // ensure the self-loop symlink exists
    // get-size behaviour on a stored value
    puts_("set16 = "); putret(sc5(NR_setxattr, "/fixture/dir", "user.probe2", BUF, 16, 0));
    // char-device xattr matrix
    static const char *cdev_names[] = { "user.test", "trusted.test", "security.test", "system.posix_acl_access" };
    static const unsigned long cdev_flags[] = { 0, 1, 2, 3 };
    for (int n = 0; n < 4; n++)
        for (int f = 0; f < 4; f++) {
            puts_("cdev set "); xa_show(cdev_names[n]); putx(cdev_flags[f]); puts_(" = ");
            putret(sc5(NR_setxattr, "/dev/null", cdev_names[n], BUF, 3, cdev_flags[f]));
            puts_(" get = ");
            putret(sc4(NR_getxattr, "/dev/null", cdev_names[n], BUF, 256));
            puts_(" rm = ");
            putret(sc2(NR_removexattr, "/dev/null", cdev_names[n]));
            putc_('\n');
        }
    // symlink xattr matrix
    for (int n = 0; n < 4; n++) {
        puts_("link get "); xa_show(cdev_names[n]); puts_(" = ");
        putret(sc4(NR_getxattr, "/fixture/link", cdev_names[n], BUF, 256));
        puts_(" rm = ");
        putret(sc2(NR_removexattr, "/fixture/link", cdev_names[n]));
        putc_('\n');
    }
    // ACL get sizes on dir and link
    static const size_t as[] = { 0, 1, 3, 4, 255, 256, 65536, 65537, 100000 };
    for (int i = 0; i < 9; i++) {
        puts_("aclget dir size"); putu(as[i]); puts_(" = ");
        putret(sc4(NR_getxattr, "/fixture/dir", "system.posix_acl_access", BUF, as[i]));
        puts_(" link size"); putu(as[i]); puts_(" = ");
        putret(sc4(NR_getxattr, "/fixture/link", "system.posix_acl_access", BUF, as[i]));
        putc_('\n');
    }
    // link with a stored user.* xattr, then ACL gets
    puts_("lset link user.test = ");
    putret(sc5(NR_lsetxattr, "/fixture/link", "user.test", BUF, 3, 0));
    puts_("get link acl 65536 = ");
    putret(sc4(NR_getxattr, "/fixture/link", "system.posix_acl_access", BUF, 65536));
    puts_("get link acl 256 = ");
    putret(sc4(NR_getxattr, "/fixture/link", "system.posix_acl_access", BUF, 256));
    puts_("lget link acl 65536 = ");
    putret(sc4(NR_lgetxattr, "/fixture/link", "system.posix_acl_access", BUF, 65536));
    puts_("get link user = ");
    putret(sc4(NR_getxattr, "/fixture/link", "user.test", BUF, 256));
    puts_("lget link user = ");
    putret(sc4(NR_lgetxattr, "/fixture/link", "user.test", BUF, 256));
    puts_("lrm link acl = ");
    putret(sc2(NR_lremovexattr, "/fixture/link", "system.posix_acl_access"));
    puts_("llist link = ");
    putret(sc3(NR_llistxattr, "/fixture/link", BUF, 256));
    puts_("list link = ");
    putret(sc3(NR_listxattr, "/fixture/link", BUF, 256));
    puts_("lrm link user = ");
    putret(sc2(NR_lremovexattr, "/fixture/link", "user.test"));
    putc_('\n');
    // ordering probes: path x name x size
    static char LONG[257];
    for (int i = 0; i < 5; i++) LONG[i] = "user."[i];
    for (int i = 5; i < 256; i++) LONG[i] = 'a';
    LONG[256] = 0;
    struct { const char *p; const char *n; size_t s; const char *tag; } ord[] = {
        { "/missing", (const char *)0x10, 16, "badpath+badname" },
        { "/missing", LONG, 16, "badpath+longname" },
        { "/scratch/xloop", "user.test", 16, "loop+goodname" },
        { "/scratch/xloop", LONG, 16, "loop+longname" },
        { "/fixture/a.txt", (const char *)0x10, 16, "goodpath+badname" },
        { "/fixture/a.txt", LONG, 16, "goodpath+longname" },
        { "/missing/deep", (const char *)0x10, 65536, "missingdeep+badname" },
    };
    for (int i = 0; i < 7; i++) {
        puts_("ord get "); puts_(ord[i].tag); puts_(" = ");
        putret(sc4(NR_getxattr, ord[i].p, ord[i].n, BUF, ord[i].s));
        puts_(" set = ");
        putret(sc5(NR_setxattr, ord[i].p, ord[i].n, BUF, ord[i].s, 0));
        puts_(" rm = ");
        putret(sc2(NR_removexattr, ord[i].p, ord[i].n));
        putc_('\n');
    }
    // set ordering: E2BIG vs value copy vs path
    puts_("ord set bigval = ");
    putret(sc5(NR_setxattr, "/fixture/a.txt", "user.test", (const void *)0x10, 65537, 0));
    puts_("ord set badpath big = ");
    putret(sc5(NR_setxattr, "/missing", "user.test", BUF, 65537, 0));
    puts_("ord set badpath bigval = ");
    putret(sc5(NR_setxattr, "/missing", "user.test", (const void *)0x10, 65537, 0));
    puts_("ord fset badfd = ");
    putret(sc5(NR_fsetxattr, 77, "user.test", BUF, 3, 0x8000));
    puts_("ord fget badfd = ");
    putret(sc4(NR_fgetxattr, 77, "user.test", BUF, 16));
    puts_("\n");
    // "user." name rules across ops and paths
    struct { const char *p; const char *tag; } pn[] = {
        { "/fixture/a.txt", "file" }, { "/fixture/dir", "dir" },
        { "/fixture/link", "link" }, { "/dev/null", "chr" }, { "/missing", "missing" },
    };
    for (int i = 0; i < 5; i++) {
        puts_("dot get "); puts_(pn[i].tag); puts_(" = ");
        putret(sc4(NR_getxattr, pn[i].p, "user.", BUF, 16));
        puts_(" lget = ");
        putret(sc4(NR_lgetxattr, pn[i].p, "user.", BUF, 16));
        puts_(" set = ");
        putret(sc5(NR_setxattr, pn[i].p, "user.", BUF, 3, 0));
        puts_(" rm = ");
        putret(sc2(NR_removexattr, pn[i].p, "user."));
        puts_(" lrm = ");
        putret(sc2(NR_lremovexattr, pn[i].p, "user."));
        puts_(" |empty get = ");
        putret(sc4(NR_getxattr, pn[i].p, "", BUF, 16));
        puts_(" set = ");
        putret(sc5(NR_setxattr, pn[i].p, "", BUF, 3, 0));
        puts_(" rm = ");
        putret(sc2(NR_removexattr, pn[i].p, ""));
        putc_('\n');
    }
    puts_("set9 = "); putret(sc5(NR_setxattr, "/fixture/dir", "user.probe5", BUF, 9, 0));
    static const size_t ls[] = { 0, 1, 5, 10, 11, 20, 24, 25, 100 };
    for (int i = 0; i < 9; i++) {
        puts_("list size"); putu(ls[i]); puts_(" = ");
        putret(sc3(NR_listxattr, "/fixture/dir", BUF, ls[i]));
        putc_('\n');
    }
    static const size_t gs[] = { 0, 1, 15, 16, 17, 255, 256, 65535, 65536, 65537, 100000 };
    for (int i = 0; i < 11; i++) {
        puts_("get16 size"); putu(gs[i]); puts_(" = ");
        putret(sc4(NR_getxattr, "/fixture/dir", "user.probe2", BUF, gs[i]));
        putc_('\n');
    }
    puts_("set65536 = "); putret(sc5(NR_setxattr, "/fixture/dir", "user.probe3", BUF, 65536, 0));
    for (int i = 0; i < 11; i++) {
        puts_("get65536 size"); putu(gs[i]); puts_(" = ");
        putret(sc4(NR_getxattr, "/fixture/dir", "user.probe3", BUF, gs[i]));
        putc_('\n');
    }
    static const char *names[] = {
        "system.posix_acl_access", "system.posix_acl_default",
        "security.test", "user.test", "User.test", "system.test", "trusted.test",
    };
    static const unsigned long flags[] = { 0, 1, 2, 3, 0x100, 0x8000 };
    static const size_t sizes[] = { 0, 1, 3, 4, 5, 16, 255, 65536, 65537 };
    for (int n = 0; n < 7; n++)
        for (int f = 0; f < 6; f++)
            for (int s = 0; s < 9; s++)
                probe("/fixture/dir", names[n], sizes[s], flags[f]);    puts_("@@done\n");
    flush();
    sc1(NR_exit_group, 0);
    for (;;) {}
}
__asm__(".text\n.global _start\n_start:\n  xor %rbp, %rbp\n  and $-16, %rsp\n  call hello_main\n  hlt\n");