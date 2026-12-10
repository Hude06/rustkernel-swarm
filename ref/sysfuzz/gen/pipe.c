/* pipe2: fd numbers, flags, data through the pipe, EAGAIN on an empty non-blocking pipe, EOF. */
#define O_NONBLOCK 04000
GEN(pipe2) {
    int n = 1 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        int fds[2] = {-1, -1};
        u64 fl = PICK(r, 0, O_NONBLOCK, 02000000, O_NONBLOCK | 02000000, 1);
        int bad = chance(r, 10);
        puts_(bad ? "pipe2(BAD, " : "pipe2(fds, "); putx(fl);
        i64 ret = bad ? sc2(NR_pipe2, BADPTR, fl) : sc2(NR_pipe2, fds, fl);
        show(")", ret);
        if (ret != 0) continue;
        puts_("  fds="); putd(fds[0]); puts_(","); putd(fds[1]); putc_('\n');
        if (fl & O_NONBLOCK) show("  read(empty)", sc3(NR_read, fds[0], obuf + 2048, 8));
        u8 msg[32]; size_t len = 1 + (size_t)below(r, 31);
        for (size_t k = 0; k < len; k++) msg[k] = (u8)next(r);
        show("  write(w, msg)", sc3(NR_write, fds[1], msg, len));
        u8 in[32]; memset_(in, 0, sizeof in);
        i64 got = sc3(NR_read, fds[0], in, sizeof in);
        puts_("  read(r) = "); putret(got); if (got > 0) { puts_(" "); puthex_bytes(in, (size_t)got); } putc_('\n');
        show("  write(r, x)", sc3(NR_write, fds[0], "x", 1));
        show("  close(w)", sc1(NR_close, fds[1]));
        show("  read(r) after close(w)", sc3(NR_read, fds[0], in, 4));
        show("  close(r)", sc1(NR_close, fds[0]));
    }
}
