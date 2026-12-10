/* close, dup, dup2, dup3: fd numbers follow the lowest-free rule; errors for bad fds and flags. */
#define O_CLOEXEC 02000000
static i64 badfd(rng_t *r) { return (i64)PICK(r, -1, 77, 1023, 1024, 0x7fffffff); }

GEN(close) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        if (chance(r, 50)) {
            i64 fd = badfd(r);
            puts_("close("); putd(fd); show(")", sc1(NR_close, fd));
        } else {
            i64 d = sc1(NR_dup, 1);
            show("dup(1)", d);
            if (d >= 0) { show("close(d)", sc1(NR_close, d)); show("close(d) again", sc1(NR_close, d)); }
        }
    }
}

GEN(dup) {
    i64 got[8]; int k = 0;
    int n = 1 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        if (chance(r, 30)) { i64 fd = badfd(r); puts_("dup("); putd(fd); show(")", sc1(NR_dup, fd)); continue; }
        i64 src = (i64)PICK(r, 0, 1, 2);
        i64 d = sc1(NR_dup, src);
        puts_("dup("); putd(src); show(")", d);
        if (d >= 0 && k < 8) got[k++] = d;
        if (k && chance(r, 30)) { k--; show("close(last)", sc1(NR_close, got[k])); }
    }
    while (k) show("close", sc1(NR_close, got[--k]));
}

GEN(dup2) {
    int n = 1 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        i64 a = chance(r, 20) ? badfd(r) : 1;
        i64 b = (i64)PICK(r, 1, 5, 9, 63, 1023, 1024, -1);
        puts_("dup2("); putd(a); puts_(", "); putd(b);
        i64 ret = sc2(NR_dup2, a, b);
        show(")", ret);
        if (ret > 2) show("close", sc1(NR_close, ret));
    }
}

GEN(dup3) {
    int n = 1 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        i64 a = chance(r, 20) ? badfd(r) : 1;
        i64 b = (i64)PICK(r, 1, 6, 40, 1024, -1);
        u64 fl = PICK(r, 0, O_CLOEXEC, 1, 0x80000000ul);
        puts_("dup3("); putd(a); puts_(", "); putd(b); puts_(", "); putx(fl);
        i64 ret = sc3(NR_dup3, a, b, fl);
        show(")", ret);
        if (ret > 2) show("close", sc1(NR_close, ret));
    }
}
