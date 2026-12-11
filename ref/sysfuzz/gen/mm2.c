/* mbind, set_mempolicy, get_mempolicy, set_mempolicy_home_node, migrate_pages,
 * move_pages, remap_file_pages, process_madvise, process_mrelease,
 * process_vm_readv, process_vm_writev, pkey_mprotect, pkey_alloc, pkey_free,
 * memfd_secret, mseal, cachestat, userfaultfd.
 *
 * Addresses differ between kernels and are never printed: results are return
 * values, errno names, policy numbers and node bitmaps.  Every case draws one
 * mode with below(), sets up its own memory or file, calls the syscall once and
 * prints what the kernel returned, then restores any state it touched (policy,
 * pkey map, fds, mappings) so later cases in the same process see the same
 * state.  This process is PID 1, so a crash or hang in one mode would lose
 * every case after it; each mode therefore completes without faulting. */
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

/* Policy modes, nodemask flags and move flags (include/uapi/linux/mempolicy.h,
 * include/linux/mempolicy.h).  BAD flags and PROT/pkey values no kernel knows
 * are for the EINVAL cases. */
#define MM2_MPOL_DEFAULT 0
#define MM2_MPOL_PREFERRED 1
#define MM2_MPOL_BIND 2
#define MM2_MPOL_INTERLEAVE 3
#define MM2_MPOL_LOCAL 4
#define MM2_MPOL_PREFERRED_MANY 5
#define MM2_MPOL_WEIGHTED_INTERLEAVE 6
#define MM2_MPOL_MAX 7
#define MM2_MPOL_F_NODE 1
#define MM2_MPOL_F_ADDR 2
#define MM2_MPOL_F_MEMS_ALLOWED 4
#define MM2_MPOL_F_NUMA_BALANCING 0x2000
#define MM2_MPOL_F_RELATIVE_NODES 0x4000
#define MM2_MPOL_F_STATIC_NODES 0x8000
#define MM2_MF_STRICT 1
#define MM2_MF_MOVE 2
#define MM2_MF_MOVE_ALL 4
#define MM2_MF_VALID 0x7
#define MM2_MPOL_MAXNODE 64

#define MM2_MADV_NORMAL 0
#define MM2_MADV_WILLNEED 3
#define MM2_MADV_COLD 20
#define MM2_MADV_PAGEOUT 21

#define MM2_BADFLAG 0x100
#define MM2_PROT_BAD 0x400
#define MM2_PKEY_BAD 99
#define MM2_SECRETMEM_CLOEXEC 0x80000

/* userfaultfd API number, register modes and write-protect mode
 * (include/uapi/linux/userfaultfd.h). */
#define MM2_UFFD_API 0xAA
#define MM2_UFFD_BADFLAG 0x100
#define MM2_UFFD_MISSING 1
#define MM2_UFFD_WP 2
#define MM2_WRITEPROTECT_MODE_WP 1

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MM2_NR_mbind 237
#define MM2_NR_set_mempolicy 238
#define MM2_NR_get_mempolicy 239
#define MM2_NR_migrate_pages 256
#define MM2_NR_move_pages 279
#define MM2_NR_remap_file_pages 216
#define MM2_NR_process_vm_readv 310
#define MM2_NR_process_vm_writev 311
#define MM2_NR_userfaultfd 323
#define MM2_NR_pkey_mprotect 329
#define MM2_NR_pkey_alloc 330
#define MM2_NR_pkey_free 331
#define MM2_NR_pidfd_open 434
#define MM2_NR_process_madvise 440
#define MM2_NR_memfd_secret 447
#define MM2_NR_process_mrelease 448
#define MM2_NR_set_mempolicy_home_node 450
#define MM2_NR_cachestat 451
#define MM2_NR_mseal 462

/* helper syscalls used inside these generators (ref/syscall_64.tbl) */
#define MM2_NR_ioctl 16
#define MM2_NR_fork 57
#define MM2_NR_wait4 61
#define MM2_NR_fsync 74

/* User-space structures these syscalls copy, byte for byte as the kernel sees
 * them.  Sizes matter: the ioctl command numbers encode them. */
typedef struct { u64 base; u64 len; } mm2_iovec;
typedef struct { u64 api; u64 features; u64 ioctls; } mm2_uffdio_api;
typedef struct { u64 start; u64 len; } mm2_uffdio_range;
typedef struct { mm2_uffdio_range range; u64 mode; u64 ioctls; } mm2_uffdio_register;
typedef struct { u64 dst; u64 src; u64 len; u64 mode; i64 copy; } mm2_uffdio_copy;
typedef struct { mm2_uffdio_range range; u64 mode; i64 zeropage; } mm2_uffdio_zeropage;
typedef struct { mm2_uffdio_range range; u64 mode; } mm2_uffdio_writeprotect;
typedef struct { u64 off; u64 len; } mm2_cachestat_range;
typedef struct { u64 nr_cache; u64 nr_dirty; u64 nr_writeback; u64 nr_evicted;
                 u64 nr_recently_evicted; } mm2_cachestat;

/* userfaultfd ioctl command numbers: _IOWR/_IOR of (0xAA, nr, struct). */
#define MM2_UFFDIO_API 0xC018AA3FULL
#define MM2_UFFDIO_REGISTER 0xC020AA00ULL
#define MM2_UFFDIO_UNREGISTER 0x8010AA01ULL
#define MM2_UFFDIO_COPY 0xC028AA03ULL
#define MM2_UFFDIO_ZEROPAGE 0xC020AA04ULL
#define MM2_UFFDIO_WRITEPROTECT 0xC018AA06ULL

/* The first byte of every page gets a pattern; the sum of all bytes identifies
 * the contents.  Sums are small and depend only on the kernel's behaviour. */
static void mm2_fill(u8 *q, u64 len) {
    for (u64 a = 0; a < len; a += 4096) q[a] = (u8)(0x30 + ((a >> 12) % 10));
}
static u64 mm2_sum(const u8 *q, u64 len) {
    u64 s = 0;
    for (u64 a = 0; a < len; a++) s += q[a];
    return s;
}
static void mm2_show_sum(const u8 *q, u64 len) { puts_(" sum="); putu(mm2_sum(q, len)); putc_('\n'); }

/* A handle-returning syscall answers with a non-negative fd/pkey or an errno;
 * print "ok" for the former so the number itself never varies between kernels. */
static void mm2_putok(i64 r) { if (r >= 0) puts_("ok"); else putret(r); }

/* Initialise a userfaultfd context: UFFDIO_API with the magic and no features.
 * The kernel writes back the features and ioctls it supports. */
static i64 mm2_api(i64 uffd, mm2_uffdio_api *a) {
    a->api = MM2_UFFD_API;
    a->features = 0;
    a->ioctls = 0;
    return sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_API, (i64)a);
}

static u8 mm2_uffd_src[4096];
static u8 mm2_pv_src[4096];
static u8 mm2_pv_dst[4096];
static u8 mm2_cs_buf[16384];

GEN(mbind) {
    int mode = (int)below(r, 10);
    i64 p = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    u64 n0[2] = { 1, 0 }, n1[2] = { 2, 0 };
    i64 mpol = MM2_MPOL_BIND, mlen = 8192, addr = p, maxnode = MM2_MPOL_MAXNODE;
    i64 nmask = (i64)n0, flags = 0;
    switch (mode) {
    case 1: mpol = MM2_MPOL_DEFAULT; break;
    case 2: mpol = MM2_MPOL_BIND; nmask = (i64)n1; break;
    case 3: addr = p + 1; break;
    case 4: mlen = 0; break;
    case 5: flags = MM2_BADFLAG; break;
    case 6: nmask = (i64)BADPTR; break;
    case 7: mpol = MM2_MPOL_INTERLEAVE; break;
    case 8: mpol = MM2_MPOL_PREFERRED; nmask = 0; maxnode = 0; break;
    case 9: mpol = MM2_MPOL_DEFAULT; nmask = 0; maxnode = 0; break;
    }
    i64 ret = sc6(MM2_NR_mbind, addr, mlen, mpol, nmask, maxnode, flags);
    puts_("mbind(mode="); putd(mode); puts_(" mpol="); putx((u64)mpol);
    puts_(" len="); putu((u64)mlen); puts_(" flags="); putx((u64)flags);
    puts_(") = "); putret(ret); putc_('\n');
    sc2(NR_munmap, p, 8192);
}

GEN(set_mempolicy) {
    int mode = (int)below(r, 12);
    u64 n0[2] = { 1, 0 }, n1[2] = { 2, 0 };
    i64 mpol = 0, nmask = 0, maxnode = 0;
    switch (mode) {
    case 0: mpol = MM2_MPOL_BIND; nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 1: mpol = MM2_MPOL_BIND; nmask = (i64)n1; maxnode = MM2_MPOL_MAXNODE; break;
    case 2: mpol = MM2_MPOL_INTERLEAVE; nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 3: mpol = MM2_MPOL_PREFERRED; nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 4: mpol = MM2_MPOL_PREFERRED; break;
    case 5: mpol = MM2_MPOL_LOCAL; nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 6: mpol = MM2_MPOL_LOCAL; break;
    case 7: mpol = MM2_MPOL_MAX; nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 8: mpol = MM2_MPOL_BIND | MM2_MPOL_F_STATIC_NODES | MM2_MPOL_F_RELATIVE_NODES;
            nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 9: mpol = MM2_MPOL_BIND | MM2_MPOL_F_NUMA_BALANCING;
            nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 10: mpol = MM2_MPOL_INTERLEAVE | MM2_MPOL_F_NUMA_BALANCING;
             nmask = (i64)n0; maxnode = MM2_MPOL_MAXNODE; break;
    case 11: mpol = MM2_MPOL_BIND; nmask = (i64)BADPTR; maxnode = MM2_MPOL_MAXNODE; break;
    }
    i64 ret = sc3(MM2_NR_set_mempolicy, mpol, nmask, maxnode);
    puts_("set_mempolicy(mode="); putd(mode); puts_(" mpol="); putx((u64)mpol);
    puts_(") = "); putret(ret); putc_('\n');
    sc3(MM2_NR_set_mempolicy, MM2_MPOL_DEFAULT, 0, 0);
}

GEN(get_mempolicy) {
    int mode = (int)below(r, 9);
    u64 n0[2] = { 1, 0 };
    i32 pol = 0;
    u64 nmask = 0;
    i64 pol_arg = (i64)&pol, nmask_arg = (i64)&nmask, addr = 0, flags = 0;
    switch (mode) {
    case 0: sc3(MM2_NR_set_mempolicy, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE); break;
    case 1: sc3(MM2_NR_set_mempolicy, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE);
            flags = MM2_MPOL_F_MEMS_ALLOWED; break;
    case 2: sc3(MM2_NR_set_mempolicy, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE);
            addr = 0x7ffffffff000; flags = MM2_MPOL_F_ADDR; break;
    case 3: addr = 0x1000; break;
    case 4: flags = MM2_BADFLAG; break;
    case 5: sc3(MM2_NR_set_mempolicy, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE);
            pol_arg = (i64)BADPTR; break;
    case 6: sc3(MM2_NR_set_mempolicy, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE);
            nmask_arg = (i64)BADPTR; break;
    case 7: sc3(MM2_NR_set_mempolicy, MM2_MPOL_INTERLEAVE, (i64)n0, MM2_MPOL_MAXNODE);
            flags = MM2_MPOL_F_NODE; nmask_arg = 0; break;
    case 8: sc3(MM2_NR_set_mempolicy, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE);
            flags = MM2_MPOL_F_NODE; break;
    }
    i64 ret = sc5(MM2_NR_get_mempolicy, pol_arg, nmask_arg, MM2_MPOL_MAXNODE, addr, flags);
    puts_("get_mempolicy(mode="); putd(mode); puts_(" addr="); putx((u64)addr);
    puts_(" flags="); putx((u64)flags); puts_(") = "); putret(ret);
    puts_(" pol="); putd(pol); puts_(" n="); putx(nmask); putc_('\n');
    sc3(MM2_NR_set_mempolicy, MM2_MPOL_DEFAULT, 0, 0);
}

GEN(set_mempolicy_home_node) {
    int mode = (int)below(r, 8);
    i64 p = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    u64 n0[2] = { 1, 0 };
    i64 addr = p, mlen = 8192, home = 0, flags = 0;
    if (mode == 0) sc6(MM2_NR_mbind, p, 8192, MM2_MPOL_BIND, (i64)n0, MM2_MPOL_MAXNODE, 0);
    if (mode == 6) sc6(MM2_NR_mbind, p, 8192, MM2_MPOL_INTERLEAVE, (i64)n0, MM2_MPOL_MAXNODE, 0);
    switch (mode) {
    case 1: home = 1; break;
    case 2: flags = MM2_BADFLAG; break;
    case 3: addr = p + 1; break;
    case 4: mlen = 0; break;
    case 7: addr = (i64)BADPTR; break;
    }
    i64 ret = sc4(MM2_NR_set_mempolicy_home_node, addr, mlen, home, flags);
    puts_("set_mempolicy_home_node(mode="); putd(mode); puts_(" len="); putu((u64)mlen);
    puts_(" home="); putd(home); puts_(" flags="); putx((u64)flags);
    puts_(") = "); putret(ret); putc_('\n');
    sc3(MM2_NR_set_mempolicy, MM2_MPOL_DEFAULT, 0, 0);
    sc2(NR_munmap, p, 8192);
}

GEN(migrate_pages) {
    int mode = (int)below(r, 5);
    i64 p = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm2_fill((u8 *)p, 8192);
    u64 n0[2] = { 1, 0 }, n1[2] = { 2, 0 };
    i64 pid = 0, old_n = (i64)n0, new_n = (i64)n0;
    switch (mode) {
    case 1: old_n = (i64)n1; break;
    case 2: new_n = (i64)n1; break;
    case 3: old_n = (i64)BADPTR; break;
    case 4: pid = 99999; break;
    }
    i64 ret = sc4(MM2_NR_migrate_pages, pid, MM2_MPOL_MAXNODE, old_n, new_n);
    puts_("migrate_pages(mode="); putd(mode); puts_(" pid="); putd(pid);
    puts_(") = "); putret(ret); putc_('\n');
    sc2(NR_munmap, p, 8192);
}

GEN(move_pages) {
    int mode = (int)below(r, 8);
    i64 p = sc6(NR_mmap, 0, 16384, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm2_fill((u8 *)p, 8192);
    u64 pages[1];
    i32 nodes[1] = { 0 };
    i32 status[1] = { -12345 };
    pages[0] = (u64)p;
    i64 pid = 0, pages_arg = (i64)pages, nodes_arg = 0, flags = 0;
    switch (mode) {
    case 1: pages[0] = (u64)(p + 8192); break;
    case 2: pages[0] = 0x7ffffffff000; break;
    case 3: nodes_arg = (i64)nodes; flags = MM2_MF_MOVE; break;
    case 4: nodes[0] = 1; nodes_arg = (i64)nodes; flags = MM2_MF_MOVE; break;
    case 5: pages_arg = (i64)BADPTR; break;
    case 6: flags = MM2_BADFLAG; break;
    case 7: pid = 99999; break;
    }
    i64 ret = sc6(MM2_NR_move_pages, pid, 1, pages_arg, nodes_arg, (i64)status, flags);
    puts_("move_pages(mode="); putd(mode); puts_(" pid="); putd(pid);
    if (mode <= 4) { puts_(" st0="); putd(status[0]); }
    puts_(") = "); putret(ret); putc_('\n');
    sc2(NR_munmap, p, 16384);
}

GEN(remap_file_pages) {
    int mode = (int)below(r, 6);
    i64 p = sc6(NR_mmap, 0, 8192, 3, MAP_SHARED | MAP_ANON, -1, 0);
    i64 q = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if ((p < 0 && p > -4096) || (q < 0 && q > -4096)) {
        show("mmap", p < 0 ? p : q);
        return;
    }
    i64 start = p, size = 8192, prot = 0, pgoff = 0;
    switch (mode) {
    case 1: prot = PROT_READ; break;
    case 2: size = 0; break;
    case 3: start = (i64)BADPTR; break;
    case 4: pgoff = ~(i64)0; break;
    case 5: start = q; break;
    }
    i64 ret = sc5(MM2_NR_remap_file_pages, start, size, prot, pgoff, 0);
    puts_("remap_file_pages(mode="); putd(mode); puts_(" prot="); putx((u64)prot);
    puts_(" size="); putu((u64)size); puts_(" pgoff="); putx((u64)pgoff);
    puts_(") = "); putret(ret); putc_('\n');
    sc2(NR_munmap, p, 8192);
    sc2(NR_munmap, q, 8192);
}

GEN(process_madvise) {
    int mode = (int)below(r, 7);
    i64 len = 8192;
    i64 p = sc6(NR_mmap, 0, len, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    mm2_fill((u8 *)p, (u64)len);
    i64 pidfd = sc2(MM2_NR_pidfd_open, sc0(NR_getpid), 0);
    if (pidfd < 0) { show("pidfd_open", pidfd); sc2(NR_munmap, p, len); return; }
    mm2_iovec vec = { (u64)(unsigned long)p, (u64)len };
    i64 pidfd_arg = pidfd, vec_arg = (i64)&vec, behavior = MM2_MADV_COLD, flags = 0;
    switch (mode) {
    case 1: behavior = MM2_MADV_PAGEOUT; break;
    case 2: behavior = MM2_MADV_WILLNEED; break;
    case 3: behavior = MM2_MADV_NORMAL; break;
    case 4: flags = 1; break;
    case 5: vec_arg = (i64)BADPTR; break;
    case 6: pidfd_arg = -1; break;
    }
    i64 ret = sc5(MM2_NR_process_madvise, pidfd_arg, vec_arg, 1, behavior, flags);
    puts_("process_madvise(mode="); putd(mode); puts_(" behavior="); putd(behavior);
    puts_(" flags="); putx((u64)flags); puts_(") = "); putret(ret); putc_('\n');
    sc1(NR_close, pidfd);
    sc2(NR_munmap, p, len);
}

GEN(process_mrelease) {
    int mode = (int)below(r, 5);
    i64 pidfd_arg = -1, flags = 0;
    if (mode == 4) {
        i64 cpid = sc0(MM2_NR_fork);
        if (cpid == 0) { sc1(NR_exit_group, 0); return; }
        pidfd_arg = sc2(MM2_NR_pidfd_open, cpid, 0);
        i32 wst = 0;
        sc4(MM2_NR_wait4, cpid, (i64)&wst, 0, 0);
    } else if (mode == 3) {
        i64 fd = sc4(NR_openat, AT_FDCWD, "/scratch/mm2_pm", O_RDWR | O_CREAT | O_TRUNC, 0600);
        if (fd >= 0) pidfd_arg = fd;
    } else if (mode == 2) {
        pidfd_arg = -1;
    } else {
        pidfd_arg = sc2(MM2_NR_pidfd_open, sc0(NR_getpid), 0);
        if (mode == 1) flags = 1;
    }
    i64 ret = sc2(MM2_NR_process_mrelease, pidfd_arg, flags);
    puts_("process_mrelease(mode="); putd(mode); puts_(" flags="); putx((u64)flags);
    puts_(") = "); putret(ret); putc_('\n');
    if (pidfd_arg >= 0) sc1(NR_close, pidfd_arg);
}

GEN(process_vm_readv) {
    int mode = (int)below(r, 5);
    mm2_fill(mm2_pv_src, 4096);
    memset_(mm2_pv_dst, 0, 4096);
    mm2_iovec lv = { (u64)(unsigned long)mm2_pv_dst, 4096 };
    mm2_iovec rv = { (u64)(unsigned long)mm2_pv_src, 4096 };
    i64 pid = sc0(NR_getpid), lvec_arg = (i64)&lv, rvec_arg = (i64)&rv, flags = 0;
    switch (mode) {
    case 1: flags = 1; break;
    case 2: pid = 99999; break;
    case 3: lvec_arg = (i64)BADPTR; break;
    case 4: rvec_arg = (i64)BADPTR; break;
    }
    i64 ret = sc6(MM2_NR_process_vm_readv, pid, lvec_arg, 1, rvec_arg, 1, flags);
    puts_("process_vm_readv(mode="); putd(mode); puts_(" pid="); putd(pid);
    puts_(" flags="); putx((u64)flags); puts_(") = "); putret(ret); putc_('\n');
    if (mode == 0) mm2_show_sum(mm2_pv_dst, 4096);
}

GEN(process_vm_writev) {
    int mode = (int)below(r, 5);
    mm2_fill(mm2_pv_src, 4096);
    memset_(mm2_pv_dst, 0, 4096);
    mm2_iovec lv = { (u64)(unsigned long)mm2_pv_src, 4096 };
    mm2_iovec rv = { (u64)(unsigned long)mm2_pv_dst, 4096 };
    i64 pid = sc0(NR_getpid), lvec_arg = (i64)&lv, rvec_arg = (i64)&rv, flags = 0;
    switch (mode) {
    case 1: flags = 1; break;
    case 2: pid = 99999; break;
    case 3: lvec_arg = (i64)BADPTR; break;
    case 4: rvec_arg = (i64)BADPTR; break;
    }
    i64 ret = sc6(MM2_NR_process_vm_writev, pid, lvec_arg, 1, rvec_arg, 1, flags);
    puts_("process_vm_writev(mode="); putd(mode); puts_(" pid="); putd(pid);
    puts_(" flags="); putx((u64)flags); puts_(") = "); putret(ret); putc_('\n');
    if (mode == 0) mm2_show_sum(mm2_pv_dst, 4096);
}

GEN(pkey_mprotect) {
    int mode = (int)below(r, 6);
    i64 p = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    i64 start = p, prot = 3, pkey = 0;
    switch (mode) {
    case 1: { i64 k = sc2(MM2_NR_pkey_alloc, 0, 0); if (k >= 0) pkey = k; break; }
    case 2: pkey = -1; break;
    case 3: pkey = MM2_PKEY_BAD; break;
    case 4: start = 0x7ffffffff000; pkey = -1; break;
    case 5: prot = MM2_PROT_BAD; pkey = 0; break;
    }
    i64 ret = sc4(MM2_NR_pkey_mprotect, start, 8192, prot, pkey);
    puts_("pkey_mprotect(mode="); putd(mode); puts_(" pkey="); putd(pkey);
    puts_(" prot="); putx((u64)prot); puts_(") = "); putret(ret); putc_('\n');
    if (mode == 1 && pkey >= 0) sc1(MM2_NR_pkey_free, pkey);
    sc2(NR_munmap, p, 8192);
}

GEN(pkey_alloc) {
    int mode = (int)below(r, 7);
    i64 flags = 0, init = 0;
    switch (mode) {
    case 1: init = 1; break;
    case 2: init = 2; break;
    case 3: init = 3; break;
    case 4: flags = 1; break;
    case 5: init = 4; break;
    case 6: init = 0x100; break;
    }
    i64 ret = sc2(MM2_NR_pkey_alloc, flags, init);
    puts_("pkey_alloc(mode="); putd(mode); puts_(" flags="); putx((u64)flags);
    puts_(" init="); putu((u64)init); puts_(") = "); mm2_putok(ret); putc_('\n');
    if (ret >= 0 && ret != 0) sc1(MM2_NR_pkey_free, ret);
}

GEN(pkey_free) {
    int mode = (int)below(r, 4);
    i64 k = sc2(MM2_NR_pkey_alloc, 0, 0);
    i64 pkey = (k >= 0) ? k : 0;
    switch (mode) {
    case 1: sc1(MM2_NR_pkey_free, pkey); break;
    case 2: pkey = 5; break;
    case 3: pkey = -1; break;
    }
    i64 ret = sc1(MM2_NR_pkey_free, pkey);
    puts_("pkey_free(mode="); putd(mode); puts_(" pkey="); putd(pkey);
    puts_(") = "); putret(ret); putc_('\n');
    if ((mode == 2 || mode == 3) && k >= 0) sc1(MM2_NR_pkey_free, k);
}

GEN(memfd_secret) {
    int mode = (int)below(r, 4);
    i64 flags = 0;
    switch (mode) {
    case 1: flags = 1; break;
    case 2: flags = MM2_SECRETMEM_CLOEXEC; break;
    case 3: flags = MM2_BADFLAG; break;
    }
    i64 ret = sc1(MM2_NR_memfd_secret, flags);
    puts_("memfd_secret(mode="); putd(mode); puts_(" flags="); putx((u64)flags);
    puts_(") = "); mm2_putok(ret); putc_('\n');
    if (ret >= 0) sc1(NR_close, ret);
}

GEN(mseal) {
    int mode = (int)below(r, 6);
    i64 p = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p < 0 && p > -4096) { show("mmap", p); return; }
    i64 start = p, len = 8192, flags = 0;
    switch (mode) {
    case 1: start = p + 1; break;
    case 2: len = 0; break;
    case 3: len = -1; break;
    case 4: flags = 1; break;
    }
    i64 ret;
    if (mode == 0) {
        ret = sc3(MM2_NR_mseal, p, 8192, 0);
        sc3(NR_mprotect, p, 8192, PROT_READ);
    } else if (mode == 5) {
        sc3(MM2_NR_mseal, p, 8192, 0);
        ret = sc3(MM2_NR_mseal, p, 8192, 0);
    } else {
        ret = sc3(MM2_NR_mseal, start, len, flags);
    }
    puts_("mseal(mode="); putd(mode);
    puts_(" len="); putu(mode == 0 || mode == 5 ? 8192 : (u64)len);
    puts_(" flags="); putx((u64)flags); puts_(") = "); putret(ret); putc_('\n');
    /* a sealed VMA resists munmap, so the two sealing cases leak it on purpose */
    if (mode != 0 && mode != 5) sc2(NR_munmap, p, 8192);
}

GEN(cachestat) {
    int mode = (int)below(r, 7);
    i64 fd = -1;
    if (mode != 3) {
        fd = sc4(NR_openat, AT_FDCWD, "/scratch/mm2_cs", O_RDWR | O_CREAT | O_TRUNC, 0600);
        if (fd >= 0 && mode <= 1) {
            sc3(NR_write, fd, mm2_cs_buf, 16384);
            if (mode == 1) sc2(MM2_NR_fsync, fd, 0);
        }
    }
    mm2_cachestat_range csr = { 0, 16384 };
    mm2_cachestat cs = { 0 };
    i64 fd_arg = fd, csr_arg = (i64)&csr, cs_arg = (i64)&cs, flags = 0;
    switch (mode) {
    case 4: flags = 1; break;
    case 5: csr_arg = (i64)BADPTR; break;
    case 6: cs_arg = (i64)BADPTR; break;
    }
    i64 ret = sc4(MM2_NR_cachestat, fd_arg, csr_arg, cs_arg, flags);
    puts_("cachestat(mode="); putd(mode); puts_(") = "); putret(ret);
    if (ret == 0) {
        puts_(" cache="); putu(cs.nr_cache);
        puts_(" dirty="); putu(cs.nr_dirty);
        puts_(" wb="); putu(cs.nr_writeback);
        puts_(" ev="); putu(cs.nr_evicted);
        puts_(" rev="); putu(cs.nr_recently_evicted);
    }
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
}

GEN(userfaultfd) {
    int mode = (int)below(r, 10);
    mm2_fill(mm2_uffd_src, 4096);
    if (mode == 9) {
        i64 ret = sc1(MM2_NR_userfaultfd, MM2_UFFD_BADFLAG);
        puts_("userfaultfd(mode="); putd(mode); puts_(") = "); putret(ret); putc_('\n');
        return;
    }
    i64 uffd = sc1(MM2_NR_userfaultfd, 0);
    if (uffd < 0) { show("userfaultfd", uffd); return; }
    i64 p = -1;
    if (mode == 1 || mode == 2 || mode == 3 || mode == 6 || mode == 7) {
        p = sc6(NR_mmap, 0, 8192, 3, MAP_PRIVATE | MAP_ANON, -1, 0);
        if (p < 0 && p > -4096) { show("mmap", p); sc1(NR_close, uffd); return; }
    }
    mm2_uffdio_api a = { 0 };
    i64 ret;
    switch (mode) {
    case 0:
        ret = mm2_api(uffd, &a);
        puts_("userfaultfd(mode=0) = "); mm2_putok(ret);
        puts_(" api="); putx(a.api);
        puts_(" features="); putx(a.features);
        puts_(" ioctls="); putx(a.ioctls); putc_('\n');
        break;
    case 1:
    case 2:
    case 3:
    case 6:
    case 7: {
        mm2_api(uffd, &a);
        mm2_uffdio_register reg = { 0 };
        mm2_uffdio_range ur = { 0 };
        i64 reg_ret, un_ret;
        if (mode == 7) {
            reg.range.start = (u64)(unsigned long)p;
            reg.range.len = 4096;
            reg.mode = MM2_UFFD_WP;
        } else {
            reg.range.start = (u64)(unsigned long)(mode == 3 ? p + 4096 : p);
            reg.range.len = 4096;
            reg.mode = MM2_UFFD_MISSING;
        }
        if (mode == 6) { reg.range.start = (u64)(unsigned long)BADPTR; }
        reg_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_REGISTER, (i64)&reg);
        if (mode == 2) {
            mm2_uffdio_copy cp = { 0 };
            cp.dst = (u64)(unsigned long)p;
            cp.src = (u64)(unsigned long)mm2_uffd_src;
            cp.len = 4096;
            cp.mode = 0;
            i64 cp_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_COPY, (i64)&cp);
            ur.start = (u64)(unsigned long)p;
            ur.len = 4096;
            un_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_UNREGISTER, (i64)&ur);
            puts_("userfaultfd(mode=2) reg="); putret(reg_ret);
            puts_(" copy="); putret(cp_ret);
            puts_(" done="); putd(cp.copy);
            puts_(" unreg="); putret(un_ret); putc_('\n');
        } else if (mode == 3) {
            mm2_uffdio_zeropage zp = { 0 };
            zp.range.start = (u64)(unsigned long)(p + 4096);
            zp.range.len = 4096;
            zp.mode = 0;
            i64 zp_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_ZEROPAGE, (i64)&zp);
            ur.start = (u64)(unsigned long)(p + 4096);
            ur.len = 4096;
            un_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_UNREGISTER, (i64)&ur);
            puts_("userfaultfd(mode=3) reg="); putret(reg_ret);
            puts_(" zp="); putret(zp_ret);
            puts_(" done="); putd(zp.zeropage);
            puts_(" unreg="); putret(un_ret); putc_('\n');
        } else if (mode == 7) {
            mm2_uffdio_writeprotect wp = { 0 };
            wp.range.start = (u64)(unsigned long)p;
            wp.range.len = 4096;
            wp.mode = MM2_WRITEPROTECT_MODE_WP;
            i64 wp1 = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_WRITEPROTECT, (i64)&wp);
            wp.mode = 0;
            i64 wp2 = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_WRITEPROTECT, (i64)&wp);
            ur.start = (u64)(unsigned long)p;
            ur.len = 4096;
            un_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_UNREGISTER, (i64)&ur);
            puts_("userfaultfd(mode=7) reg="); putret(reg_ret);
            puts_(" wp1="); putret(wp1);
            puts_(" wp2="); putret(wp2);
            puts_(" unreg="); putret(un_ret); putc_('\n');
        } else {
            ur.start = reg.range.start;
            ur.len = reg.range.len;
            un_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_UNREGISTER, (i64)&ur);
            puts_("userfaultfd(mode="); putd(mode);
            puts_(") reg="); putret(reg_ret);
            puts_(" unreg="); putret(un_ret); putc_('\n');
        }
        break;
    }
    case 4: {
        i64 r1 = mm2_api(uffd, &a);
        i64 r2 = mm2_api(uffd, &a);
        puts_("userfaultfd(mode=4) api1="); putret(r1);
        puts_(" api2="); putret(r2); putc_('\n');
        break;
    }
    case 5: {
        mm2_api(uffd, &a);
        mm2_uffdio_register reg = { 0 };
        reg.range.start = 0x1000;
        reg.range.len = 4096;
        reg.mode = MM2_UFFD_MISSING;
        i64 reg_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_REGISTER, (i64)&reg);
        puts_("userfaultfd(mode=5) reg="); putret(reg_ret); putc_('\n');
        break;
    }
    case 8: {
        mm2_uffdio_register reg = { 0 };
        reg.range.start = 0x2000;
        reg.range.len = 4096;
        reg.mode = MM2_UFFD_MISSING;
        i64 reg_ret = sc3(MM2_NR_ioctl, uffd, MM2_UFFDIO_REGISTER, (i64)&reg);
        puts_("userfaultfd(mode=8) reg="); putret(reg_ret); putc_('\n');
        break;
    }
    }
    if (p >= 0) sc2(NR_munmap, p, 8192);
    sc1(NR_close, uffd);
}