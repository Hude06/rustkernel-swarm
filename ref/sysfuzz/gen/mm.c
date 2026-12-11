/* mprotect, mremap, msync, mincore, madvise, mlock, munlock, mlock2, mlockall,
 * munlockall, memfd_create.
 *
 * Addresses differ between kernels and are never printed: results are return
 * values, errno names, sums of page contents, mincore bits and lengths.  Every
 * case maps its own anonymous memory (msync also uses its own file under
 * /scratch) and unmaps or closes everything before returning, so later cases
 * in the same process see the same state.  mlockall cases end with munlockall
 * so the RLIMIT_MEMLOCK budget is back for the next case. */
#ifndef PROT_READ
#define PROT_READ 1
#define PROT_WRITE 2
#define PROT_EXEC 4
#endif
#ifndef MAP_SHARED
#define MAP_SHARED 1
#define MAP_PRIVATE 2
#define MAP_ANON 0x20
#endif
#ifndef AT_FDCWD
#define AT_FDCWD -100
#endif
#ifndef O_RDWR
#define O_RDWR 2
#endif
#ifndef O_CREAT
#define O_CREAT 0100
#define O_TRUNC 01000
#endif

/* PROT, MREMAP, MS, MADV, MCL and MFD values no kernel knows, for EINVAL. */
#define MM_PROT_BAD 0x400
#define MM_REMAP_BAD 0x100
#define MM_MS_BAD 8
#define MM_MADV_BAD 0x2000
#define MM_MCL_BAD 4
#define MM_MFD_BAD 8

#define MM_MREMAP_MAYMOVE 1
#define MM_MREMAP_FIXED 2
#define MM_MS_ASYNC 1
#define MM_MS_SYNC 2
#define MM_MS_INVALIDATE 4
#define MM_MADV_DONTNEED 4
#define MM_MLOCK_ONFAULT 1
#define MM_MFD_CLOEXEC 1
#define MM_MFD_ALLOW_SEALING 2
#define MM_MFD_HUGETLB 4
#define MM_MCL_CURRENT 1
#define MM_MCL_FUTURE 2

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MM_NR_mremap 25
#define MM_NR_msync 26
#define MM_NR_mincore 27
#define MM_NR_madvise 28
#define MM_NR_ftruncate 77
#define MM_NR_mlock 149
#define MM_NR_munlock 150
#define MM_NR_mlockall 151
#define MM_NR_munlockall 152
#define MM_NR_memfd_create 319
#define MM_NR_mlock2 325

/* The first byte of every page gets a pattern; the sum of all bytes identifies
 * the contents.  Sums are small and depend only on the kernel's behaviour. */
static void mm_fill(u8 *q, u64 len) {
    for (u64 a = 0; a < len; a += 4096) q[a] = (u8)(0x30 + ((a >> 12) % 10));
}
static u64 mm_sum(const u8 *q, u64 len) {
    u64 s = 0;
    for (u64 a = 0; a < len; a++) s += q[a];
    return s;
}
static void mm_show_sum(const u8 *q, u64 len) { puts_(" sum="); putu(mm_sum(q, len)); putc_('\n'); }

GEN(mprotect) {
    u64 len = PICK(r, 4096, 8192, 16384, 65536);
    u64 prot = PICK(r, 3, 1, 3 | 4, 0, 3 | MM_PROT_BAD);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm_fill((u8 *)p, len);
    int mode = (int)below(r, 6);
    i64 ret;
    switch (mode) {
    case 0: ret = sc3(NR_mprotect, p, len, prot); break;
    case 1: ret = sc3(NR_mprotect, p + 1, len, prot); break;
    case 2: ret = sc3(NR_mprotect, p, 0, prot); break;
    case 3: ret = sc3(NR_mprotect, p, len - 1, prot); break;
    case 4: ret = sc3(NR_mprotect, BADPTR, len, prot); break;
    case 5: ret = sc3(NR_mprotect, p, len - 4096, prot); break;
    }
    puts_("mprotect(mode="); putd(mode); puts_(" len="); putu(len); puts_(" prot="); putx(prot);
    puts_(") = "); putret(ret); putc_('\n');
    if (ret == 0 && len && (prot & PROT_READ)) {
        mm_show_sum((u8 *)p, len);
        sc3(NR_mprotect, p, len, PROT_READ | PROT_WRITE);
        puts_(" restored");
        mm_show_sum((u8 *)p, len);
    }
    sc2(NR_munmap, p, len);
}

GEN(madvise) {
    u64 len = PICK(r, 4096, 8192, 16384, 65536);
    /* MADV_HWPOISON (100) is left out: it poisons a page rather than advising
     * on one, and the poison outlives the case.  The first call answers EBUSY
     * because the page GUP finds in untouched memory is the zero page; every
     * call after it finds that page already poisoned and answers with SIGBUS
     * instead.  This process is PID 1, so the signal ends the run and every
     * case after it is lost. */
    u64 adv = PICK(r, 0, 1, 2, 3, MM_MADV_DONTNEED, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 20, 21,
                   MM_MADV_BAD);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm_fill((u8 *)p, len);
    int mode = (int)below(r, 4);
    i64 ret;
    switch (mode) {
    case 0: ret = sc3(MM_NR_madvise, p, len, adv); break;
    case 1: ret = sc3(MM_NR_madvise, p + 1, len - 4096, adv); break;
    case 2: ret = sc3(MM_NR_madvise, BADPTR, len, adv); break;
    case 3: ret = sc3(MM_NR_madvise, p, len + 4096, adv); break;
    }
    puts_("madvise(mode="); putd(mode); puts_(" adv="); putu(adv); puts_(") = ");
    putret(ret); putc_('\n');
    /* MADV_DONTNEED on anonymous memory must zero the pages. */
    if (mode == 0 && ret == 0 && adv == MM_MADV_DONTNEED) {
        puts_(" zero="); putu(mm_sum((u8 *)p, len) == 0); putc_('\n');
    }
    sc2(NR_munmap, p, len);
}

GEN(mremap) {
    u64 len = PICK(r, 8192, 16384, 65536);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm_fill((u8 *)p, len);
    int mode = (int)below(r, 8);
    u64 nlen = len, flags = 0, addr = 0;
    switch (mode) {
    case 0: break;                                /* same size, no flags */
    case 1: nlen = len + 4096; flags = MM_MREMAP_MAYMOVE; break;
    case 2: nlen = len - 4096; flags = MM_MREMAP_MAYMOVE; break;
    case 3: nlen = 0; flags = MM_MREMAP_MAYMOVE; break;
    case 4: flags = MM_MREMAP_MAYMOVE | MM_MREMAP_FIXED; addr = 0x10000000; break;
    case 5: flags = MM_REMAP_BAD; break;
    case 6: flags = MM_MREMAP_FIXED; break;       /* FIXED, no address */
    case 7: flags = MM_MREMAP_MAYMOVE | MM_MREMAP_FIXED; addr = 0x20000000; break;
    }
    i64 ret = sc6(MM_NR_mremap, p, len, nlen, flags, addr, 0);
    puts_("mremap(mode="); putd(mode); puts_(" nlen="); putu(nlen); puts_(" flags=");
    putx(flags); puts_(") = "); putret(ret); putc_('\n');
    if (ret >= 0) {
        if ((u64)ret != (u64)p) {
            puts_("  new aligned="); putu((((u64)ret) & 4095) == 0); putc_('\n');
        }
        mm_show_sum((u8 *)ret, nlen);
        sc2(NR_munmap, ret, nlen);
    } else {
        sc2(NR_munmap, p, len);
    }
}

GEN(msync) {
    i64 fd = sc4(NR_openat, AT_FDCWD, "/scratch/mm.bin", O_RDWR | O_CREAT | O_TRUNC, 0600);
    if (fd < 0) { show("openat", fd); return; }
    u64 len = 16384;
    show("ftruncate", sc2(MM_NR_ftruncate, fd, len));
    i64 p = sc6(NR_mmap, 0, (i64)len, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (p < 0 && p > -4096) { show("mmap", p); sc1(NR_close, fd); return; }
    mm_fill((u8 *)p, len);
    u64 flags = PICK(r, MM_MS_ASYNC, MM_MS_SYNC, MM_MS_SYNC | MM_MS_INVALIDATE, MM_MS_INVALIDATE,
                     MM_MS_SYNC | MM_MS_BAD);
    int mode = (int)below(r, 5);
    i64 ret;
    switch (mode) {
    case 0: ret = sc3(MM_NR_msync, p, len, flags); break;
    case 1: ret = sc3(MM_NR_msync, p + 1, len, flags); break;
    case 2: ret = sc3(MM_NR_msync, BADPTR, len, flags); break;
    case 3: ret = sc3(MM_NR_msync, p, len + 4096, flags); break;
    case 4: ret = sc3(MM_NR_msync, p, len, MM_MS_BAD); break;
    }
    puts_("msync(mode="); putd(mode); puts_(" flags="); putx(flags); puts_(") = ");
    putret(ret); putc_('\n');
    mm_show_sum((u8 *)p, len);
    sc2(NR_munmap, p, len);
    sc1(NR_close, fd);
}

GEN(mincore) {
    u64 len = PICK(r, 4096, 8192, 16384, 65536);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    u64 np = len / 4096;
    u64 k = below(r, 4);
    u64 touch = k == 0 ? 0 : k == 1 ? 1 : k == 2 ? np / 2 : np;
    for (u64 a = 0; a < touch * 4096; a += 4096) ((u8 *)p)[a] = 1;
    u8 vec[20];
    memset_(vec, 0, sizeof vec);
    int mode = (int)below(r, 4);
    i64 ret;
    switch (mode) {
    case 0: ret = sc3(MM_NR_mincore, p, len, vec); break;
    case 1: ret = sc3(MM_NR_mincore, p + 1, len, vec); break;
    case 2: ret = sc3(MM_NR_mincore, BADPTR, len, vec); break;
    case 3: ret = sc3(MM_NR_mincore, p, len + 4096, vec); break;
    }
    puts_("mincore(mode="); putd(mode); puts_(" touch="); putu(touch); puts_("/") ; putu(np);
    puts_(") = "); putret(ret); putc_('\n');
    if (ret == 0) {
        for (u64 a = 0; a < np; a++) putc_(vec[a] & 1 ? '1' : '0');
        putc_('\n');
    }
    sc2(NR_munmap, p, len);
}

GEN(mlock) {
    u64 len = PICK(r, 4096, 8192, 16384, 65536);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    int mode = (int)below(r, 5);
    i64 ret;
    switch (mode) {
    case 0: ret = sc2(MM_NR_mlock, p, len); break;
    case 1: ret = sc2(MM_NR_mlock, p + 1, len); break;
    case 2: ret = sc2(MM_NR_mlock, BADPTR, len); break;
    case 3: ret = sc2(MM_NR_mlock, p, 0); break;
    case 4: ret = sc2(MM_NR_mlock, p, len + 4096); break;
    }
    puts_("mlock(mode="); putd(mode); puts_(" len="); putu(len); puts_(") = ");
    putret(ret); putc_('\n');
    if (ret == 0) sc2(MM_NR_munlock, p, len);
    sc2(NR_munmap, p, len);
}

GEN(munlock) {
    u64 len = PICK(r, 4096, 8192, 16384, 65536);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    int mode = (int)below(r, 5);
    i64 ret;
    switch (mode) {
    case 0: ret = sc2(MM_NR_munlock, p, len); break;             /* unlock unlocked */
    case 1:                                                    /* lock, then unlock */
        show("mlock", sc2(MM_NR_mlock, p, len));
        ret = sc2(MM_NR_munlock, p, len);
        break;
    case 2: ret = sc2(MM_NR_munlock, p + 1, len); break;
    case 3: ret = sc2(MM_NR_munlock, BADPTR, len); break;
    case 4: ret = sc2(MM_NR_munlock, p, len + 4096); break;
    }
    puts_("munlock(mode="); putd(mode); puts_(" len="); putu(len); puts_(") = ");
    putret(ret); putc_('\n');
    sc2(MM_NR_munlock, p, len);
    sc2(NR_munmap, p, len);
}

GEN(mlock2) {
    u64 len = PICK(r, 4096, 8192, 16384, 65536);
    u64 flags = PICK(r, 0, MM_MLOCK_ONFAULT);
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    int mode = (int)below(r, 5);
    i64 ret;
    switch (mode) {
    case 0: ret = sc3(MM_NR_mlock2, p, len, flags); break;
    case 1: ret = sc3(MM_NR_mlock2, p + 1, len, flags); break;
    case 2: ret = sc3(MM_NR_mlock2, BADPTR, len, flags); break;
    case 3: ret = sc3(MM_NR_mlock2, p, len, 2); break;           /* unknown flag */
    case 4: ret = sc3(MM_NR_mlock2, p, len + 4096, flags); break;
    }
    puts_("mlock2(mode="); putd(mode); puts_(" flags="); putu(flags); puts_(") = ");
    putret(ret); putc_('\n');
    if (ret == 0) sc2(MM_NR_munlock, p, len);
    sc2(NR_munmap, p, len);
}

GEN(mlockall) {
    u64 flags = PICK(r, MM_MCL_CURRENT, MM_MCL_CURRENT | MM_MCL_FUTURE, MM_MCL_FUTURE, MM_MCL_BAD);
    puts_("mlockall("); putx(flags); puts_(") = ");
    putret(sc1(MM_NR_mlockall, flags)); putc_('\n');
    /* munlockall also clears MCL_FUTURE, so the next cases see an unlocked process. */
    puts_("munlockall() = ");
    putret(sc0(MM_NR_munlockall)); putc_('\n');
}

GEN(munlockall) {
    u64 len = 8192;
    i64 p = sc6(NR_mmap, 0, (i64)len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm_fill((u8 *)p, len);
    show("mlockall", sc1(MM_NR_mlockall, MM_MCL_CURRENT));
    show("munlockall", sc0(MM_NR_munlockall));
    show("munlockall again", sc0(MM_NR_munlockall));
    mm_show_sum((u8 *)p, len);
    sc2(NR_munmap, p, len);
}

GEN(memfd_create) {
    static const char *const names[] = { "f", "", "memfd-test", "a-longer-name-here" };
    const char *name = names[below(r, 4)];
    u64 flags = PICK(r, 0, MM_MFD_CLOEXEC, MM_MFD_ALLOW_SEALING,
                     MM_MFD_CLOEXEC | MM_MFD_ALLOW_SEALING, MM_MFD_HUGETLB, MM_MFD_BAD);
    int mode = (int)below(r, 2);
    puts_("memfd_create(name_len="); putu(strlen_(name)); puts_(" flags="); putx(flags);
    puts_(") = ");
    i64 ret = mode == 1 ? sc2(MM_NR_memfd_create, BADPTR, flags) : sc2(MM_NR_memfd_create, name, flags);
    putret(ret); putc_('\n');
    if (ret >= 0) {
        static const char msg[] = "memfd!";
        u8 buf[8];
        memset_(buf, 0, sizeof buf);
        show("  write", sc3(NR_write, ret, msg, 6));
        show("  lseek", sc2(NR_lseek, ret, 0));
        i64 n = sc3(NR_read, ret, buf, 6);
        show("  read", n);
        if (n == 6) { puts_("  sum="); putu(mm_sum(buf, 6)); putc_('\n'); }
        show("  close", sc1(NR_close, ret));
    }
}