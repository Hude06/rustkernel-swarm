/* brk, mmap, munmap. Addresses differ between kernels and are never printed:
 * brk results are printed relative to the first brk(0), mmap results as ok/errno,
 * and every successful mapping is written and read back. */
#define PROT_READ 1
#define PROT_WRITE 2
#define MAP_SHARED 1
#define MAP_PRIVATE 2
#define MAP_FIXED 0x10
#define MAP_ANON 0x20

GEN(brk) {
    static u64 base;
    if (!base) base = (u64)sc1(NR_brk, 0);
    u64 cur = (u64)sc1(NR_brk, 0);
    puts_("brk(0) = base+"); putd((i64)(cur - base)); putc_('\n');
    int n = 2 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 delta = (i64)PICK(r, 0, 1, 100, 4096, 8192, 65536, 1 << 20, (u64)-4096, (u64)-100);
        u64 want = (chance(r, 10) ? 0x1000 : cur + (u64)delta);
        u64 got = (u64)sc1(NR_brk, want);
        puts_("brk(cur"); if (want == 0x1000) puts_("=LOW"); else { puts_("+"); putd(delta); }
        puts_(") = base+"); putd((i64)(got - base));
        if (got == want && got > cur) {
            u8 *p = (u8 *)cur; u64 sum = 0;
            for (u64 a = 0; a < got - cur; a += 512) sum += p[a];
            puts_(" zero="); putu(sum == 0);
            for (u64 a = 0; a < got - cur; a += 512) p[a] = 1;
        }
        putc_('\n');
        cur = got;
    }
    sc1(NR_brk, base + 4096 * 4);
}

static void use_map(u8 *p, u64 len, u64 prot) {
    if (!(prot & PROT_READ)) return;
    u64 sum = 0;
    for (u64 a = 0; a < len; a += 4096) sum += p[a];
    puts_(" zero="); putu(sum == 0);
    if (prot & PROT_WRITE) {
        for (u64 a = 0; a < len; a += 4096) p[a] = (u8)(a >> 12);
        u64 s2 = 0; for (u64 a = 0; a < len; a += 4096) s2 += p[a];
        puts_(" sum="); putu(s2);
    }
}

GEN(mmap) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u64 len = PICK(r, 4096, 8192, 1, 4095, 65536, 1 << 20, 0);
        u64 prot = PICK(r, PROT_READ | PROT_WRITE, PROT_READ, 0, PROT_READ | PROT_WRITE | 4, 0x80);
        u64 fl = PICK(r, MAP_PRIVATE | MAP_ANON, MAP_SHARED | MAP_ANON, MAP_ANON, MAP_PRIVATE, MAP_PRIVATE | MAP_SHARED | MAP_ANON);
        i64 fd = (fl & MAP_ANON) ? (i64)PICK(r, -1, -1, 0) : (i64)PICK(r, -1, 77);
        u64 off = PICK(r, 0, 0, 0, 4096, 1);
        puts_("mmap(0, "); putu(len); puts_(", "); putx(prot); puts_(", "); putx(fl); puts_(", "); putd(fd);
        puts_(", "); putu(off); puts_(") = ");
        i64 p = sc6(NR_mmap, 0, (i64)len, (i64)prot, (i64)fl, fd, (i64)off);
        if (p < 0 && p > -4096) { putret(p); putc_('\n'); continue; }
        puts_("ok aligned="); putu(((u64)p & 4095) == 0);
        u64 rl = (len + 4095) & ~4095ul;
        use_map((u8 *)p, rl, prot);
        putc_('\n');
        show("  munmap", sc2(NR_munmap, p, rl));
    }
}

GEN(munmap) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u64 len = PICK(r, 4096, 8192, 16384);
        i64 p = sc6(NR_mmap, 0, (i64)len, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
        if (p < 0 && p > -4096) { show("mmap", p); continue; }
        switch (below(r, 5)) {
        case 0: show("munmap(p, len)", sc2(NR_munmap, p, len)); break;
        case 1: show("munmap(p+1, len)", sc2(NR_munmap, p + 1, len)); show("munmap(p, len)", sc2(NR_munmap, p, len)); break;
        case 2: show("munmap(p, 0)", sc2(NR_munmap, p, 0)); show("munmap(p, len)", sc2(NR_munmap, p, len)); break;
        case 3: show("munmap(p, 4096)", sc2(NR_munmap, p, 4096)); show("munmap(p, len) again", sc2(NR_munmap, p, len)); break;
        case 4: show("munmap(p, len)", sc2(NR_munmap, p, len)); show("munmap(p, len) twice", sc2(NR_munmap, p, len)); break;
        }
    }
    show("munmap(HIGH, 4096)", sc2(NR_munmap, 0xffff800000000000ul, 4096));
}
