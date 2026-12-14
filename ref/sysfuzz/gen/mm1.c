/* Memory management: mprotect, mremap, msync, mincore, madvise, mlock, munlock,
 * mlock2, mlockall, munlockall, memfd_create (10, 25, 26, 27, 28, 149, 150, 151, 152,
 * 319, 325).
 *
 * Every generator maps an anonymous region once (mm_region), makes seeded and directed
 * calls on it and prints return values and errno names.  Addresses are never printed:
 * the region pointer is used but not shown, and mincore prints its per-page vector
 * bytes only.  memfd_create results are checked by writing and reading the fd back.
 * The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define MM_PROT_NONE 0
#define MM_PROT_READ 1
#define MM_PROT_WRITE 2
#define MM_PROT_EXEC 4
#define MM_MAP_PRIVATE 2
#define MM_MAP_ANONYMOUS 0x20
#define MM_MAP_FIXED 0x10
#define MM_MREMAP_MAYMOVE 1
#define MM_MREMAP_FIXED 2
#define MM_MADV_NORMAL 0
#define MM_MADV_SEQUENTIAL 2
#define MM_MADV_RANDOM 1
#define MM_MADV_WILLNEED 3
#define MM_MADV_DONTNEED 4
#define MM_MADV_REMOVE 9
#define MM_MS_ASYNC 1
#define MM_MS_SYNC 2
#define MM_MS_INVALIDATE 4
#define MM_MCL_CURRENT 1
#define MM_MCL_FUTURE 2
#define MM_MFD_CLOEXEC 1
#define MM_MFD_ALLOW_SEALING 2

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MM_NR_mprotect 10
#define MM_NR_mremap 25
#define MM_NR_msync 26
#define MM_NR_mincore 27
#define MM_NR_madvise 28
#define MM_NR_mlock 149
#define MM_NR_munlock 150
#define MM_NR_mlockall 151
#define MM_NR_munlockall 152
#define MM_NR_memfd_create 319
#define MM_NR_mlock2 325

#define MM_LEN 0x4000

static void *mm_base;

static void *mm_region(void) {
    if (!mm_base)
        mm_base = (void *)sc6(NR_mmap, 0, MM_LEN, MM_PROT_READ | MM_PROT_WRITE,
                              MM_MAP_PRIVATE | MM_MAP_ANONYMOUS, -1, 0);
    return mm_base;
}

GEN(mprotect) {
    void *p = mm_region();
    puts_("base ok = "); putd(p != 0 && (i64)p > -4095); putc_('\n');
    if ((i64)p < 0) return;
    show("mprotect RW", sc3(MM_NR_mprotect, p, MM_LEN, MM_PROT_READ | MM_PROT_WRITE));
    show("mprotect R", sc3(MM_NR_mprotect, p, MM_LEN, MM_PROT_READ));
    show("mprotect RWX", sc3(MM_NR_mprotect, p, MM_LEN, 7));
    show("mprotect NONE", sc3(MM_NR_mprotect, p, MM_LEN, 0));
    show("mprotect RW again", sc3(MM_NR_mprotect, p, MM_LEN, 3));
    show("mprotect bad prot", sc3(MM_NR_mprotect, p, MM_LEN, 0x100));
    show("mprotect unaligned", sc3(MM_NR_mprotect, (char *)p + 1, MM_LEN, 3));
    show("mprotect len 0", sc3(MM_NR_mprotect, p, 0, 3));
    show("mprotect(77)", sc3(MM_NR_mprotect, (void *)77, MM_LEN, 3));
}

GEN(mremap) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    show("mremap grow in place", sc4(MM_NR_mremap, p, MM_LEN, MM_LEN * 2, MM_MREMAP_MAYMOVE));
    show("mremap shrink", sc4(MM_NR_mremap, p, MM_LEN * 2, MM_LEN, MM_MREMAP_MAYMOVE));
    show("mremap move", sc5(MM_NR_mremap, p, MM_LEN, MM_LEN, MM_MREMAP_MAYMOVE | MM_MREMAP_FIXED, (void *)0x20000000));
    show("mremap FIXED no MAYMOVE", sc5(MM_NR_mremap, p, MM_LEN, MM_LEN, MM_MREMAP_FIXED, (void *)0x20001000));
    show("mremap bad flag", sc4(MM_NR_mremap, p, MM_LEN, MM_LEN, 0x100));
    show("mremap(77)", sc4(MM_NR_mremap, (void *)77, MM_LEN, MM_LEN, MM_MREMAP_MAYMOVE));
}

GEN(msync) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    show("msync ASYNC", sc3(MM_NR_msync, p, MM_LEN, MM_MS_ASYNC));
    show("msync SYNC", sc3(MM_NR_msync, p, MM_LEN, MM_MS_SYNC));
    show("msync INVALIDATE", sc3(MM_NR_msync, p, MM_LEN, MM_MS_INVALIDATE));
    show("msync ALL", sc3(MM_NR_msync, p, MM_LEN, 7));
    show("msync bad flag", sc3(MM_NR_msync, p, MM_LEN, 0x100));
    show("msync unaligned", sc3(MM_NR_msync, (char *)p + 1, MM_LEN, MM_MS_SYNC));
    show("msync(77)", sc3(MM_NR_msync, (void *)77, MM_LEN, MM_MS_SYNC));
}

GEN(mincore) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    static u8 vec[8];
    memset_(vec, 0, sizeof vec);
    show("mincore", sc3(MM_NR_mincore, p, MM_LEN, vec));
    puts_("  vec=");
    for (int i = 0; i < 4; i++) putu(vec[i]);
    putc_('\n');
    show("mincore unaligned", sc3(MM_NR_mincore, (char *)p + 1, MM_LEN, vec));
    show("mincore(77)", sc3(MM_NR_mincore, (void *)77, MM_LEN, vec));
}

GEN(madvise) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    show("madvise NORMAL", sc3(MM_NR_madvise, p, MM_LEN, MM_MADV_NORMAL));
    show("madvise SEQUENTIAL", sc3(MM_NR_madvise, p, MM_LEN, MM_MADV_SEQUENTIAL));
    show("madvise RANDOM", sc3(MM_NR_madvise, p, MM_LEN, MM_MADV_RANDOM));
    show("madvise WILLNEED", sc3(MM_NR_madvise, p, MM_LEN, MM_MADV_WILLNEED));
    show("madvise DONTNEED", sc3(MM_NR_madvise, p, MM_LEN, MM_MADV_DONTNEED));
    show("madvise REMOVE", sc3(MM_NR_madvise, p, MM_LEN, MM_MADV_REMOVE));
    show("madvise bad", sc3(MM_NR_madvise, p, MM_LEN, 0x100));
    show("madvise unaligned", sc3(MM_NR_madvise, (char *)p + 1, MM_LEN, MM_MADV_NORMAL));
    show("madvise(77)", sc3(MM_NR_madvise, (void *)77, MM_LEN, MM_MADV_NORMAL));
}

GEN(mlock) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    show("mlock", sc2(MM_NR_mlock, p, MM_LEN));
    show("mlock again", sc2(MM_NR_mlock, p, MM_LEN));
    show("munlock", sc2(MM_NR_munlock, p, MM_LEN));
    show("mlock unaligned", sc2(MM_NR_mlock, (char *)p + 1, MM_LEN));
    show("mlock(77)", sc2(MM_NR_mlock, (void *)77, MM_LEN));
    show("munlock(77)", sc2(MM_NR_munlock, (void *)77, MM_LEN));
}

GEN(munlock) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    show("mlock", sc2(MM_NR_mlock, p, MM_LEN));
    show("munlock", sc2(MM_NR_munlock, p, MM_LEN));
    show("munlock again", sc2(MM_NR_munlock, p, MM_LEN));
    show("mlock2 0", sc3(MM_NR_mlock2, p, MM_LEN, 0));
    show("mlock2 MLOCK_ONFAULT", sc3(MM_NR_mlock2, p, MM_LEN, 1));
    show("mlock2 bad flag", sc3(MM_NR_mlock2, p, MM_LEN, 0x100));
    show("mlock2 unaligned", sc3(MM_NR_mlock2, (char *)p + 1, MM_LEN, 0));
    show("mlock2(77)", sc3(MM_NR_mlock2, (void *)77, MM_LEN, 0));
    show("munlockall", sc0(MM_NR_munlockall));
}

GEN(mlock2) {
    void *p = mm_region();
    if ((i64)p < 0) return;
    show("mlock2 0", sc3(MM_NR_mlock2, p, MM_LEN, 0));
    show("mlock2 ONFAULT", sc3(MM_NR_mlock2, p, MM_LEN, 1));
    show("mlock2 bad flag", sc3(MM_NR_mlock2, p, MM_LEN, 2));
    show("munlock", sc2(MM_NR_munlock, p, MM_LEN));
    show("mlock2(77)", sc3(MM_NR_mlock2, (void *)77, MM_LEN, 0));
}

GEN(mlockall) {
    show("mlockall CURRENT", sc1(MM_NR_mlockall, MM_MCL_CURRENT));
    show("mlockall CURRENT|FUTURE", sc1(MM_NR_mlockall, MM_MCL_CURRENT | MM_MCL_FUTURE));
    show("mlockall bad flag", sc1(MM_NR_mlockall, 0x100));
    show("munlockall", sc0(MM_NR_munlockall));
    show("munlockall again", sc0(MM_NR_munlockall));
}

GEN(munlockall) {
    show("mlockall", sc1(MM_NR_mlockall, MM_MCL_CURRENT | MM_MCL_FUTURE));
    show("munlockall", sc0(MM_NR_munlockall));
    show("munlockall again", sc0(MM_NR_munlockall));
}

GEN(memfd_create) {
    i64 fd = sc2(MM_NR_memfd_create, "probe", MM_MFD_CLOEXEC);
    puts_("memfd_create = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("ftruncate 16", sc2(77, fd, 16));
        show("write", sc3(NR_write, fd, "memfd!", 6));
        sc3(8, fd, 0, 0); /* lseek 0 */
        static u8 rb[32];
        i64 got = sc3(NR_read, fd, rb, sizeof rb);
        puts_("read = "); putd(got);
        if (got > 0) { puts_(" "); puthex_bytes(rb, (size_t)got); }
        putc_('\n');
        u8 st[144];
        memset_(st, 0, sizeof st);
        show("fstat", sc2(5, fd, st));
        puts_("  size="); putd(*(i64 *)(st + 48)); putc_('\n');
        sc1(NR_close, fd);
    }
    fd = sc2(MM_NR_memfd_create, "seal", MM_MFD_ALLOW_SEALING);
    puts_("memfd_create seal = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("memfd_create empty name", sc2(MM_NR_memfd_create, "", 0));
    show("memfd_create bad flag", sc2(MM_NR_memfd_create, "x", 0x100));
    show("memfd_create BAD", sc2(MM_NR_memfd_create, BADPTR, 0));
}