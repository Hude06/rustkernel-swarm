/* umask: returns the previous mask; only the low 9 bits are kept. */
GEN(umask) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u64 m = chance(r, 20) ? next(r) : below(r, 01000);
        puts_("umask("); putx(m); puts_(")"); show("", sc1(NR_umask, m));
    }
    show("umask(022) restore", sc1(NR_umask, 022));
}
