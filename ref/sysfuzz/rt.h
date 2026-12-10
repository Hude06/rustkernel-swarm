/* sysfuzz runtime: freestanding, no libc. The only syscalls the runtime
 * itself makes are write(1, ...) and exit_group, so a kernel that has those
 * two can run every generator, and each generator then tests one syscall.
 *
 * Output must depend only on what the kernel under test returns, never on
 * addresses, timing or Linux build details: generators print return values,
 * errno names and normalized results.  Part of the referee (ref/**, protected). */
#pragma once
typedef unsigned long u64;
typedef long i64;
typedef unsigned int u32;
typedef int i32;
typedef unsigned char u8;
typedef unsigned long size_t;
#define NULL ((void *)0)

static inline i64 sc6(i64 n, i64 a, i64 b, i64 c, i64 d, i64 e, i64 f) {
    register i64 r10 __asm__("r10") = d, r8 __asm__("r8") = e, r9 __asm__("r9") = f;
    i64 ret;
    __asm__ volatile("syscall" : "=a"(ret) : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10), "r"(r8), "r"(r9)
                     : "rcx", "r11", "memory");
    return ret;
}
#define sc0(n) sc6(n, 0, 0, 0, 0, 0, 0)
#define sc1(n, a) sc6(n, (i64)(a), 0, 0, 0, 0, 0)
#define sc2(n, a, b) sc6(n, (i64)(a), (i64)(b), 0, 0, 0, 0)
#define sc3(n, a, b, c) sc6(n, (i64)(a), (i64)(b), (i64)(c), 0, 0, 0)
#define sc4(n, a, b, c, d) sc6(n, (i64)(a), (i64)(b), (i64)(c), (i64)(d), 0, 0)
#define sc5(n, a, b, c, d, e) sc6(n, (i64)(a), (i64)(b), (i64)(c), (i64)(d), (i64)(e), 0)

/* x86-64 numbers used by the runtime and generators (ref/syscall_64.tbl). */
enum {
    NR_read = 0, NR_write = 1, NR_close = 3, NR_fstat = 5, NR_lseek = 8, NR_mmap = 9, NR_mprotect = 10,
    NR_munmap = 11, NR_brk = 12, NR_dup = 32, NR_dup2 = 33, NR_getpid = 39, NR_exit = 60, NR_uname = 63,
    NR_getcwd = 79, NR_chdir = 80, NR_getuid = 102, NR_getgid = 104, NR_geteuid = 107, NR_getegid = 108,
    NR_getppid = 110, NR_umask = 95, NR_gettid = 186, NR_getdents64 = 217, NR_clock_gettime = 228,
    NR_exit_group = 231, NR_openat = 257, NR_mkdirat = 258, NR_newfstatat = 262, NR_dup3 = 292, NR_pipe2 = 293,
    NR_getrandom = 318, NR_sched_yield = 24,
    NR_truncate = 76, NR_ftruncate = 77, NR_getdents = 78, NR_fchdir = 81, NR_chmod = 90, NR_fchmod = 91,
    NR_chown = 92, NR_fchown = 93, NR_lchown = 94, NR_utime = 132, NR_statfs = 137, NR_fstatfs = 138,
    NR_utimes = 235, NR_futimesat = 261, NR_statx = 332,
};

/* ---- output: line-buffered writes to fd 1 ---- */
static char obuf[4096];
static size_t olen;
static void flush(void) {
    size_t off = 0;
    while (off < olen) {
        i64 r = sc3(NR_write, 1, obuf + off, olen - off);
        if (r <= 0) break;
        off += (size_t)r;
    }
    olen = 0;
}
static void putc_(char c) {
    if (olen == sizeof obuf) flush();
    obuf[olen++] = c;
    if (c == '\n') flush();
}
static void puts_(const char *s) { while (*s) putc_(*s++); }
static void putu(u64 v) {
    char t[24]; int n = 0;
    do { t[n++] = (char)('0' + v % 10); v /= 10; } while (v);
    while (n) putc_(t[--n]);
}
static void putd(i64 v) { if (v < 0) { putc_('-'); putu((u64)(-(v + 1)) + 1); } else putu((u64)v); }
static void putx(u64 v) {
    const char *h = "0123456789abcdef"; char t[16]; int n = 0;
    do { t[n++] = h[v & 15]; v >>= 4; } while (v);
    puts_("0x"); while (n) putc_(t[--n]);
}
static void puthex_bytes(const u8 *p, size_t n) {
    const char *h = "0123456789abcdef";
    for (size_t i = 0; i < n; i++) { putc_(h[p[i] >> 4]); putc_(h[p[i] & 15]); }
}

static const char *errname(i64 e) {
    static const char *const names[] = {
        [1] = "EPERM", [2] = "ENOENT", [3] = "ESRCH", [4] = "EINTR", [5] = "EIO", [6] = "ENXIO", [7] = "E2BIG",
        [8] = "ENOEXEC", [9] = "EBADF", [10] = "ECHILD", [11] = "EAGAIN", [12] = "ENOMEM", [13] = "EACCES",
        [14] = "EFAULT", [16] = "EBUSY", [17] = "EEXIST", [18] = "EXDEV", [19] = "ENODEV", [20] = "ENOTDIR",
        [21] = "EISDIR", [22] = "EINVAL", [23] = "ENFILE", [24] = "EMFILE", [25] = "ENOTTY", [27] = "EFBIG",
        [28] = "ENOSPC", [29] = "ESPIPE", [30] = "EROFS", [31] = "EMLINK", [32] = "EPIPE", [34] = "ERANGE",
        [36] = "ENAMETOOLONG", [38] = "ENOSYS", [39] = "ENOTEMPTY", [40] = "ELOOP", [75] = "EOVERFLOW",
        [95] = "EOPNOTSUPP",
    };
    if (e > 0 && e < (i64)(sizeof names / sizeof names[0]) && names[e]) return names[e];
    return 0;
}

/* Print a syscall result: a number, or the errno name. */
static void putret(i64 r) {
    if (r < 0 && r > -4096) {
        const char *n = errname(-r);
        if (n) puts_(n); else { puts_("E#"); putd(-r); }
    } else putd(r);
}

/* "label = result\n" */
static void show(const char *label, i64 r) { puts_(label); puts_(" = "); putret(r); putc_('\n'); }

/* ---- deterministic PRNG (splitmix64) ---- */
typedef struct { u64 s; } rng_t;
static u64 next(rng_t *r) {
    u64 z = (r->s += 0x9e3779b97f4a7c15ull);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
    return z ^ (z >> 31);
}
static u64 below(rng_t *r, u64 n) { return n ? next(r) % n : 0; }
static int chance(rng_t *r, int pct) { return (int)below(r, 100) < pct; }
static u64 pick(rng_t *r, const u64 *xs, size_t n) { return xs[below(r, n)]; }
#define PICK(r, ...) ({ static const u64 _xs[] = {__VA_ARGS__}; pick(r, _xs, sizeof _xs / sizeof _xs[0]); })

static void *memset_(void *d, int c, size_t n) { u8 *p = d; while (n--) *p++ = (u8)c; return d; }
static size_t strlen_(const char *s) { size_t n = 0; while (s[n]) n++; return n; }

/* An address that is never mapped in a process on either kernel: for EFAULT cases. */
#define BADPTR ((void *)0x10)

/* A generator: makes a seeded series of calls to one syscall and prints what happened. */
typedef void (*gen_fn)(rng_t *r);
