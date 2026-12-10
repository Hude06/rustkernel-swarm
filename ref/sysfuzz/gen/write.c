/* write: to fd 1 (the console) with printable payloads, and the error paths. */
GEN(write) {
    int n = 3 + (int)below(r, 8);
    for (int i = 0; i < n; i++) {
        flush();
        switch (below(r, 6)) {
        case 0: case 1: case 2: {
            char b[64]; size_t len = (size_t)below(r, 40);
            b[0] = ' '; b[1] = 'w'; b[2] = ':';
            for (size_t k = 0; k < len; k++) b[3 + k] = (char)('!' + below(r, 94));
            b[3 + len] = '\n';
            show("write(1, line)", sc3(NR_write, 1, b, len + 4));
            break;
        }
        case 3: show("write(1, buf, 0)", sc3(NR_write, 1, "x", 0)); break;
        case 4: {
            i64 fd = (i64)PICK(r, -1, 3, 77, 1023, 1024, 0x7fffffff);
            puts_("write("); putd(fd); show(", buf, 3)", sc3(NR_write, fd, "abc", 3));
            break;
        }
        case 5: show("write(1, BAD, 5)", sc3(NR_write, 1, BADPTR, 5)); break;
        }
    }
}
