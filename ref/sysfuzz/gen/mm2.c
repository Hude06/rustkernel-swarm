/* NUMA, protection keys and cross-process memory: mbind, set_mempolicy, get_mempolicy,
 * set_mempolicy_home_node, migrate_pages, move_pages, remap_file_pages, process_madvise,
 * process_mrelease, process_vm_readv, process_vm_writev, pkey_mprotect, pkey_alloc,
 * pkey_free, memfd_secret, mseal, cachestat, userfaultfd
 * (237, 238, 239, 450, 256, 279, 216, 440, 448, 310, 311, 329, 330, 331, 447, 454?,
 * 451, 323).
 *
 * Every generator maps one anonymous region (ma_region) and makes seeded and directed
 * calls on it or on its own pid.  Addresses are never printed; move_pages prints the
 * per-page status bytes, get_mempolicy prints mode and nodemask, process_vm_readv
 * prints the bytes it copied.  The VM has one node (0), so node-0 policies are valid
 * and other nodes are not.
 * The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define MA_PROT_READ 1
#define MA_PROT_WRITE 2
#define MA_MAP_PRIVATE 2
#define MA_MAP_ANONYMOUS 0x20
#define MA_MPOL_DEFAULT 0
#define MA_MPOL_PREFERRED 1
#define MA_MPOL_BIND 2
#define MA_MPOL_INTERLEAVE 3

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MA_NR_mbind 237
#define MA_NR_set_mempolicy 238
#define MA_NR_get_mempolicy 239
#define MA_NR_set_mempolicy_home_node 450
#define MA_NR_migrate_pages 256
#define MA_NR_move_pages 279
#define MA_NR_remap_file_pages 216
#define MA_NR_process_madvise 440
#define MA_NR_process_mrelease 448
#define MA_NR_process_vm_readv 310
#define MA_NR_process_vm_writev 311
#define MA_NR_pkey_mprotect 329
#define MA_NR_pkey_alloc 330
#define MA_NR_pkey_free 331
#define MA_NR_memfd_secret 447
#define MA_NR_mseal 462
#define MA_NR_cachestat 451
#define MA_NR_userfaultfd 323

#define MA_LEN 0x4000

static void *ma_base;

static void *ma_region(void) {
    if (!ma_base)
        ma_base = (void *)sc6(NR_mmap, 0, MA_LEN, MA_PROT_READ | MA_PROT_WRITE,
                              MA_MAP_PRIVATE | MA_MAP_ANONYMOUS, -1, 0);
    return ma_base;
}

static u8 ma_maskbuf[8];
static u8 *ma_mask = ma_maskbuf;
static void ma_mask0(void) { memset_(ma_maskbuf, 0, sizeof ma_maskbuf); ma_mask[0] = 1; }

GEN(mbind) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    ma_mask0();
    show("mbind BIND node0", sc6(MA_NR_mbind, (i64)p, MA_LEN, MA_MPOL_BIND, (i64)ma_mask, 64, 0));
    show("mbind PREFERRED node0", sc6(MA_NR_mbind, (i64)p, MA_LEN, MA_MPOL_PREFERRED, (i64)ma_mask, 64, 0));
    show("mbind DEFAULT", sc6(MA_NR_mbind, (i64)p, MA_LEN, MA_MPOL_DEFAULT, (i64)ma_mask, 64, 0));
    show("mbind INTERLEAVE", sc6(MA_NR_mbind, (i64)p, MA_LEN, MA_MPOL_INTERLEAVE, (i64)ma_mask, 64, 0));
    show("mbind bad mode", sc6(MA_NR_mbind, (i64)p, MA_LEN, 4, (i64)ma_mask, 64, 0));
    show("mbind bad flag", sc6(MA_NR_mbind, (i64)p, MA_LEN, MA_MPOL_BIND, (i64)ma_mask, 64, 0x100));
    show("mbind(77)", sc6(MA_NR_mbind, (i64)77, MA_LEN, MA_MPOL_BIND, (i64)ma_mask, 64, 0));
}

GEN(set_mempolicy) {
    ma_mask0();
    show("set_mempolicy BIND", sc3(MA_NR_set_mempolicy, MA_MPOL_BIND, ma_mask, 64));
    show("set_mempolicy DEFAULT", sc3(MA_NR_set_mempolicy, MA_MPOL_DEFAULT, ma_mask, 64));
    show("set_mempolicy PREFERRED", sc3(MA_NR_set_mempolicy, MA_MPOL_PREFERRED, ma_mask, 64));
    show("set_mempolicy INTERLEAVE", sc3(MA_NR_set_mempolicy, MA_MPOL_INTERLEAVE, ma_mask, 64));
    show("set_mempolicy bad mode", sc3(MA_NR_set_mempolicy, 4, ma_mask, 64));
    
    show("set_mempolicy bad flag2", sc4(MA_NR_set_mempolicy, MA_MPOL_BIND, ma_mask, 64, 0x100));
}

GEN(get_mempolicy) {
    ma_mask0();
    sc3(MA_NR_set_mempolicy, MA_MPOL_BIND, ma_mask, 64);
    static u32 mode; static u8 maskbuf[8]; u8 *mask = maskbuf;
    memset_(maskbuf, 0, sizeof maskbuf);
    show("get_mempolicy", sc5(MA_NR_get_mempolicy, &mode, mask, 64, (void *)0, 0));
    puts_("  mode="); putu(mode);
    puts_(" mask="); putu(mask[0]);
    putc_('\n');
    sc3(MA_NR_set_mempolicy, MA_MPOL_DEFAULT, ma_mask, 64);
    show("get_mempolicy default", sc5(MA_NR_get_mempolicy, &mode, mask, 64, (void *)0, 0));
    puts_("  mode="); putu(mode);
    puts_(" mask="); putu(mask[0]);
    putc_('\n');
    show("get_mempolicy bad flag", sc5(MA_NR_get_mempolicy, &mode, mask, 64, (void *)0, 0x100));
}

GEN(set_mempolicy_home_node) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    show("home_node 0", sc4(MA_NR_set_mempolicy_home_node, p, MA_LEN, 0, 0));
    show("home_node bad flag", sc4(MA_NR_set_mempolicy_home_node, p, MA_LEN, 0, 0x100));
    show("home_node(77)", sc4(MA_NR_set_mempolicy_home_node, (void *)77, MA_LEN, 0, 0));
}

GEN(migrate_pages) {
    ma_mask0();
    i64 pid = sc0(NR_getpid);
    show("migrate_pages self", sc4(MA_NR_migrate_pages, pid, 64, ma_mask, ma_mask));
    show("migrate_pages bad pid", sc4(MA_NR_migrate_pages, 999999, 64, ma_mask, ma_mask));
}

GEN(move_pages) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    i64 pid = sc0(NR_getpid);
    static void *pages[4]; static u32 status[4];
    void **pp = pages; u32 *sp = status;
    for (int i = 0; i < 4; i++) { pages[i] = (char *)p + i * 0x1000; status[i] = 0xff; }
    show("move_pages", sc6(MA_NR_move_pages, pid, 4, (i64)pp, (i64)sp, 0, 0));
    puts_("  status=");
    for (int i = 0; i < 4; i++) putu(sp[i]);
    putc_('\n');
    show("move_pages bad pid", sc6(MA_NR_move_pages, 999999, 4, (i64)pp, (i64)sp, 0, 0));
}

GEN(remap_file_pages) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    show("rfp anon", sc5(MA_NR_remap_file_pages, p, MA_LEN, MA_PROT_READ | MA_PROT_WRITE, 0, 0));
    show("rfp bad prot", sc5(MA_NR_remap_file_pages, p, MA_LEN, 0x100, 0, 0));
    show("rfp(77)", sc5(MA_NR_remap_file_pages, (void *)77, MA_LEN, 3, 0, 0));
}

struct ma_iov { void *base; size_t len; };

GEN(process_madvise) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    i64 pid = sc0(NR_getpid);
    static u8 b[16];
    static struct ma_iov v[1];
    struct ma_iov *vp = v;
    v[0].base = b; v[0].len = 8;
    show("pmadvise DONTNEED", sc5(MA_NR_process_madvise, pid, vp, 1, MA_MPOL_DEFAULT, 0));
    show("pmadvise bad advice", sc5(MA_NR_process_madvise, pid, vp, 1, 0x100, 0));
    show("pmadvise bad pid", sc5(MA_NR_process_madvise, 999999, vp, 1, 4, 0));
}

GEN(process_mrelease) {
    i64 pid = sc0(NR_getpid);
    show("pmrelease self", sc1(MA_NR_process_mrelease, pid));
    show("pmrelease bad pid", sc1(MA_NR_process_mrelease, 999999));
}

GEN(process_vm_readv) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    i64 pid = sc0(NR_getpid);
    static u8 rb[32];
    static struct ma_iov lv[1], rv[1];
    struct ma_iov *lp = lv, *rp = rv;
    lv[0].base = rb; lv[0].len = sizeof rb;
    rv[0].base = p; rv[0].len = 8;
    show("pvw write first", sc6(MA_NR_process_vm_writev, pid, (i64)rp, 1, (i64)lp, 1, 0));
    memset_(rb, 0, sizeof rb);
    show("pvr", sc6(MA_NR_process_vm_readv, pid, (i64)lp, 1, (i64)rp, 1, 0));
    puts_("  bytes=");
    puthex_bytes(rb, 8);
    putc_('\n');
    show("pvr bad pid", sc6(MA_NR_process_vm_readv, 999999, (i64)lp, 1, (i64)rp, 1, 0));
}

GEN(process_vm_writev) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    i64 pid = sc0(NR_getpid);
    static u8 wb[8];
    for (int i = 0; i < 8; i++) wb[i] = (u8)('A' + i);
    static struct ma_iov lv[1], rv[1];
    struct ma_iov *lp = lv, *rp = rv;
    lv[0].base = wb; lv[0].len = 8;
    rv[0].base = p; rv[0].len = 8;
    show("pvw", sc6(MA_NR_process_vm_writev, pid, (i64)lp, 1, (i64)rp, 1, 0));
    static u8 rb[8];
    static struct ma_iov rl[1];
    struct ma_iov *rlp = rl;
    rl[0].base = rb; rl[0].len = 8;
    show("pvr back", sc6(MA_NR_process_vm_readv, pid, (i64)rlp, 1, (i64)rp, 1, 0));
    puts_("  bytes=");
    puthex_bytes(rb, 8);
    putc_('\n');
    show("pvw bad pid", sc6(MA_NR_process_vm_writev, 999999, (i64)lp, 1, (i64)rp, 1, 0));
}

GEN(pkey_mprotect) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    i64 pk = sc2(MA_NR_pkey_alloc, 0, 0);
    puts_("pkey_alloc = "); putd(pk); putc_('\n');
    if (pk >= 0) {
        show("pkey_mprotect", sc4(MA_NR_pkey_mprotect, p, MA_LEN, MA_PROT_READ | MA_PROT_WRITE, pk));
        show("pkey_free", sc1(MA_NR_pkey_free, pk));
    }
    show("pkey_mprotect bad pkey", sc4(MA_NR_pkey_mprotect, p, MA_LEN, 3, 99));
    show("pkey_free bad", sc1(MA_NR_pkey_free, 99));
    show("pkey_alloc bad flags", sc2(MA_NR_pkey_alloc, 0x100, 0));
}

GEN(pkey_alloc) {
    i64 pk = sc2(MA_NR_pkey_alloc, 0, 0);
    puts_("pkey_alloc = "); putd(pk); putc_('\n');
    if (pk >= 0) show("pkey_free", sc1(MA_NR_pkey_free, pk));
    show("pkey_alloc access_disable", sc2(MA_NR_pkey_alloc, 1, 0));
    i64 pk2 = sc2(MA_NR_pkey_alloc, 0, 0);
    puts_("pkey_alloc2 = "); putd(pk2); putc_('\n');
    if (pk2 >= 0) show("pkey_free2", sc1(MA_NR_pkey_free, pk2));
}

GEN(pkey_free) {
    i64 pk = sc2(MA_NR_pkey_alloc, 0, 0);
    puts_("pkey_alloc = "); putd(pk); putc_('\n');
    if (pk >= 0) show("pkey_free", sc1(MA_NR_pkey_free, pk));
    show("pkey_free bad", sc1(MA_NR_pkey_free, 99));
}

GEN(memfd_secret) {
    show("memfd_secret 0", sc1(MA_NR_memfd_secret, 0));
    show("memfd_secret CLOEXEC", sc1(MA_NR_memfd_secret, 1));
    show("memfd_secret bad flag", sc1(MA_NR_memfd_secret, 0x100));
}

GEN(mseal) {
    void *p = ma_region();
    if ((i64)p < 0) return;
    show("mseal", sc3(MA_NR_mseal, p, 0x1000, 0));
    show("mseal again", sc3(MA_NR_mseal, p, 0x1000, 0));
    show("mseal bad flag", sc3(MA_NR_mseal, p, 0x1000, 1));
    show("mseal(77)", sc3(MA_NR_mseal, (void *)77, 0x1000, 0));
}

/* struct cachestat: nr_cache @0, nr_dirty @8, nr_writeback @16, nr_evicted @24,
 * nr_recently_evicted @32 (u64 each). */
GEN(cachestat) {
    i64 fd = sc4(NR_openat, -100, "/fixture/a.txt", 0, 0);
    puts_("open = "); putd(fd); putc_('\n');
    static u8 csbuf[48]; u8 *cs = csbuf;
    memset_(csbuf, 0, sizeof csbuf);
    show("cachestat", sc5(MA_NR_cachestat, fd, (u8[144]){0}, (u8[144]){0}, cs, 0));
    puts_("  cache="); putu(*(u64 *)(cs + 0));
    puts_(" dirty="); putu(*(u64 *)(cs + 8));
    putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("cachestat(77)", sc5(MA_NR_cachestat, 77, (u8[144]){0}, (u8[144]){0}, cs, 0));
}

GEN(userfaultfd) {
    show("uffd 0", sc1(MA_NR_userfaultfd, 0));
    show("uffd CLOEXEC", sc1(MA_NR_userfaultfd, 1));
    show("uffd bad flag", sc1(MA_NR_userfaultfd, 0x100));
}