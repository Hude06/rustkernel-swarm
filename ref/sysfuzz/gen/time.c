/* clock_gettime: which clocks exist, error paths, and that monotonic clocks don't go backwards.
 * Clock values themselves are never printed. */
GEN(clock_gettime) {
    int n = 2 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        i64 clk = (i64)PICK(r, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 100, -1);
        struct { i64 s, ns; } a = {0, 0}, b = {0, 0};
        puts_("clock_gettime("); putd(clk);
        if (chance(r, 10)) { show(", BAD)", sc2(NR_clock_gettime, clk, BADPTR)); continue; }
        i64 r1 = sc2(NR_clock_gettime, clk, &a);
        i64 r2 = sc2(NR_clock_gettime, clk, &b);
        puts_(") = "); putret(r1); puts_(","); putret(r2);
        if (r1 == 0 && r2 == 0) {
            puts_(" ns_ok="); putu(a.ns >= 0 && a.ns < 1000000000 && b.ns >= 0 && b.ns < 1000000000);
            if (clk == 1 || clk == 4 || clk == 6 || clk == 7)
                { puts_(" nondecreasing="); putu(b.s > a.s || (b.s == a.s && b.ns >= a.ns)); }
        }
        putc_('\n');
    }
}
