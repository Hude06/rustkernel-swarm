/* getrandom: lengths and flags. The bytes are random by definition and never printed. */
GEN(getrandom) {
    int n = 2 + (int)below(r, 6);
    for (int i = 0; i < n; i++) {
        u8 buf[300];
        u64 len = PICK(r, 0, 1, 16, 256, 300);
        u64 fl = PICK(r, 0, 1, 2, 4, 6, 8, 3);
        int bad = chance(r, 10);
        if (bad && !len) len = 1;
        puts_(bad ? "getrandom(BAD, " : "getrandom(buf, "); putu(len); puts_(", "); putx(fl);
        show(")", bad ? sc3(NR_getrandom, BADPTR, len, fl) : sc3(NR_getrandom, buf, len, fl));
    }
}
