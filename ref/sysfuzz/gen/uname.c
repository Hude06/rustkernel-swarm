/* uname: every field but `version` (a build timestamp). The kernel must report Linux's values. */
GEN(uname) {
    static char u[6][65];
    int n = 1 + (int)below(r, 3);
    for (int i = 0; i < n; i++) {
        memset_(u, 'Z', sizeof u);
        if (chance(r, 25)) { show("uname(BAD)", sc1(NR_uname, BADPTR)); continue; }
        i64 ret = sc1(NR_uname, u);
        show("uname(buf)", ret);
        if (ret != 0) continue;
        static const char *const f[6] = {"sysname", "nodename", "release", "version", "machine", "domainname"};
        for (int k = 0; k < 6; k++) {
            if (k == 3) continue;
            u[k][64] = 0;
            puts_("  "); puts_(f[k]); puts_("="); puts_(u[k]); putc_('\n');
        }
    }
}
