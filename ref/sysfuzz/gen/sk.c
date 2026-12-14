/* Sockets: socket, connect, accept, accept4, sendto, recvfrom, sendmsg, recvmsg,
 * sendmmsg, recvmmsg, shutdown, bind, listen, getsockname, getpeername, socketpair,
 * setsockopt, getsockopt (41, 42, 43, 288, 44, 45, 46, 47, 307, 299, 48, 49, 50, 51,
 * 52, 53, 54, 55).
 *
 * Most work runs on an AF_UNIX socketpair so no network state is involved.  bind/listen/
 * connect/accept use a unix socket.  sockaddr families are printed, not raw addresses.
 * sendmsg/recvmsg use a single iovec; sendmmsg/recvmmsg use one message.  The fixture
 * tree (/fixture, /scratch, /tmp) is not otherwise touched. */
#define SK_UNIX 1
#define SK_STREAM 1
#define SK_SOCK_CLOEXEC 0x80000
#define SK_SHUT_RD 0
#define SK_SHUT_WR 1
#define SK_SO_REUSEADDR 2
#define SK_SO_TYPE 3
#define SOL_SOCKET 1
#define MSG_DONTWAIT 0x1000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define SK_NR_socket 41
#define SK_NR_connect 42
#define SK_NR_accept 43
#define SK_NR_accept4 288
#define SK_NR_sendto 44
#define SK_NR_recvfrom 45
#define SK_NR_sendmsg 46
#define SK_NR_recvmsg 47
#define SK_NR_sendmmsg 307
#define SK_NR_recvmmsg 299
#define SK_NR_shutdown 48
#define SK_NR_bind 49
#define SK_NR_listen 50
#define SK_NR_getsockname 51
#define SK_NR_getpeername 52
#define SK_NR_socketpair 53
#define SK_NR_setsockopt 54
#define SK_NR_getsockopt 55

struct sk_sockaddr { unsigned short family; char data[14]; };
struct sk_iov { void *base; size_t len; };
struct sk_msghdr { void *name; unsigned nname; struct sk_iov *iov; unsigned niov; void *ctrl; unsigned clen; unsigned flags; };

static i64 sk_pair(i64 *a, i64 *b) {
    static i64 sv[2];
    i64 r = sc4(SK_NR_socketpair, SK_UNIX, SK_STREAM, 0, (i64)sv);
    *a = sv[0]; *b = sv[1];
    return r;
}

GEN(socket) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    puts_("socket = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("socket cloexec", sc3(SK_NR_socket, SK_UNIX, SK_STREAM, SK_SOCK_CLOEXEC));
    i64 fd2 = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, SK_SOCK_CLOEXEC);
    if (fd2 >= 0) sc1(NR_close, fd2);
    show("socket bad dom", sc3(SK_NR_socket, 99, SK_STREAM, 0));
}

GEN(connect) {
    i64 a, b;
    sk_pair(&a, &b);
    show("connect self", sc3(SK_NR_connect, a, (i64)0, 0));
    show("connect bad", sc3(SK_NR_connect, 77, (i64)0, 0));
    sc1(NR_close, a); sc1(NR_close, b);
}

GEN(accept) {
    i64 srv = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static struct sk_sockaddr sa;
    memset_(&sa, 0, sizeof sa);
    sa.family = SK_UNIX;
    sc3(SK_NR_bind, srv, (i64)&sa, sizeof sa);
    sc2(SK_NR_listen, srv, 1);
    i64 cli = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    sc3(SK_NR_connect, cli, (i64)&sa, sizeof sa);
    i64 acc = sc3(SK_NR_accept, srv, (i64)0, 0);
    puts_("accept = "); putd(acc); putc_('\n');
    if (acc >= 0) sc1(NR_close, acc);
    sc1(NR_close, cli); sc1(NR_close, srv);
}

GEN(accept4) {
    i64 srv = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static struct sk_sockaddr sa;
    memset_(&sa, 0, sizeof sa);
    sa.family = SK_UNIX;
    sc3(SK_NR_bind, srv, (i64)&sa, sizeof sa);
    sc2(SK_NR_listen, srv, 1);
    i64 cli = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    sc3(SK_NR_connect, cli, (i64)&sa, sizeof sa);
    static u32 sl;
    i64 acc = sc4(SK_NR_accept4, srv, (i64)0, (i64)&sl, SK_SOCK_CLOEXEC);
    puts_("accept4 = "); putd(acc); putc_('\n');
    if (acc >= 0) sc1(NR_close, acc);
    sc1(NR_close, cli); sc1(NR_close, srv);
}

GEN(sendto) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    show("sendto", sc6(SK_NR_sendto, fd, (i64)"hi", 2, MSG_DONTWAIT, (i64)0, 0));
    show("sendto bad", sc6(SK_NR_sendto, 77, (i64)"hi", 2, MSG_DONTWAIT, (i64)0, 0));
    sc1(NR_close, fd);
}

GEN(recvfrom) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static u8 buf[16];
    show("recvfrom", sc6(SK_NR_recvfrom, fd, (i64)buf, sizeof buf, MSG_DONTWAIT, (i64)0, 0));
    show("recvfrom bad", sc6(SK_NR_recvfrom, 77, (i64)buf, sizeof buf, MSG_DONTWAIT, (i64)0, 0));
    sc1(NR_close, fd);
}

GEN(sendmsg) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static u8 msg[4];
    static struct sk_iov iov[1];
    struct sk_iov *iovP = iov;
    iov[0].base = msg; iov[0].len = 2;
    static struct sk_msghdr mh;
    memset_(&mh, 0, sizeof mh);
    mh.iov = iovP; mh.niov = 1;
    show("sendmsg", sc3(SK_NR_sendmsg, fd, (i64)&mh, MSG_DONTWAIT));
    show("sendmsg bad", sc3(SK_NR_sendmsg, 77, (i64)&mh, MSG_DONTWAIT));
    sc1(NR_close, fd);
}

GEN(recvmsg) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static u8 rb[8];
    static struct sk_iov riov[1];
    struct sk_iov *rip = riov;
    riov[0].base = rb; riov[0].len = sizeof rb;
    static struct sk_msghdr rmh;
    memset_(&rmh, 0, sizeof rmh);
    rmh.iov = rip; rmh.niov = 1;
    show("recvmsg", sc3(SK_NR_recvmsg, fd, (i64)&rmh, MSG_DONTWAIT));
    show("recvmsg bad", sc3(SK_NR_recvmsg, 77, (i64)&rmh, MSG_DONTWAIT));
    sc1(NR_close, fd);
}

GEN(sendmmsg) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static u8 msg[4];
    static struct sk_iov iov[1];
    struct sk_iov *iovP = iov;
    iov[0].base = msg; iov[0].len = 2;
    static struct sk_msghdr mh[1];
    struct sk_msghdr *mhp = mh;
    memset_(mh, 0, sizeof mh);
    mh[0].iov = iovP; mh[0].niov = 1;
    show("sendmmsg", sc5(SK_NR_sendmmsg, fd, (i64)mhp, 1, MSG_DONTWAIT, (i64)0));
    show("sendmmsg bad", sc5(SK_NR_sendmmsg, 77, (i64)mhp, 1, MSG_DONTWAIT, (i64)0));
    sc1(NR_close, fd);
}

GEN(recvmmsg) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static u8 rb[8];
    static struct sk_iov riov[1];
    struct sk_iov *rip = riov;
    riov[0].base = rb; riov[0].len = sizeof rb;
    static struct sk_msghdr rmh[1];
    struct sk_msghdr *rmhp = rmh;
    memset_(rmh, 0, sizeof rmh);
    rmh[0].iov = rip; rmh[0].niov = 1;
    show("recvmmsg", sc5(SK_NR_recvmmsg, fd, (i64)rmhp, 1, MSG_DONTWAIT, (i64)0));
    show("recvmmsg bad", sc5(SK_NR_recvmmsg, 77, (i64)rmhp, 1, MSG_DONTWAIT, (i64)0));
    sc1(NR_close, fd);
}

GEN(shutdown) {
    i64 a, b;
    sk_pair(&a, &b);
    show("shutdown RD", sc2(SK_NR_shutdown, a, SK_SHUT_RD));
    show("shutdown WR", sc2(SK_NR_shutdown, a, SK_SHUT_WR));
    show("shutdown bad", sc2(SK_NR_shutdown, 77, 0));
    sc1(NR_close, a); sc1(NR_close, b);
}

GEN(bind) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static struct sk_sockaddr sa;
    memset_(&sa, 0, sizeof sa);
    sa.family = SK_UNIX;
    show("bind", sc3(SK_NR_bind, fd, (i64)&sa, sizeof sa));
    show("bind bad", sc3(SK_NR_bind, 77, (i64)&sa, sizeof sa));
    sc1(NR_close, fd);
}

GEN(listen) {
    i64 fd = sc3(SK_NR_socket, SK_UNIX, SK_STREAM, 0);
    static struct sk_sockaddr sa;
    memset_(&sa, 0, sizeof sa);
    sa.family = SK_UNIX;
    sc3(SK_NR_bind, fd, (i64)&sa, sizeof sa);
    show("listen", sc2(SK_NR_listen, fd, 4));
    show("listen bad", sc2(SK_NR_listen, 77, 4));
    sc1(NR_close, fd);
}

GEN(getsockname) {
    i64 a, b;
    sk_pair(&a, &b);
    static struct sk_sockaddr sa;
    static u32 sl;
    memset_(&sa, 0, sizeof sa);
    show("getsockname", sc3(SK_NR_getsockname, a, (i64)&sa, (i64)&sl));
    puts_("  fam="); putu(sa.family); putc_('\n');
    sc1(NR_close, a); sc1(NR_close, b);
}

GEN(getpeername) {
    i64 a, b;
    sk_pair(&a, &b);
    static struct sk_sockaddr sa;
    static u32 sl;
    memset_(&sa, 0, sizeof sa);
    show("getpeername", sc3(SK_NR_getpeername, a, (i64)&sa, (i64)&sl));
    puts_("  fam="); putu(sa.family); putc_('\n');
    sc1(NR_close, a); sc1(NR_close, b);
}

GEN(socketpair) {
    i64 a, b;
    show("socketpair", sk_pair(&a, &b));
    puts_("  a="); putd(a); puts_(" b="); putd(b); putc_('\n');
    sc1(NR_close, a); sc1(NR_close, b);
    show("socketpair bad", sc4(SK_NR_socketpair, 99, SK_STREAM, 0, (i64)0));
}

GEN(setsockopt) {
    i64 a, b;
    sk_pair(&a, &b);
    static u32 val = 1;
    static u32 sl;
    show("setsockopt REUSEADDR", sc5(SK_NR_setsockopt, a, SOL_SOCKET, SK_SO_REUSEADDR, (i64)&val, 4));
    show("getsockopt", sc5(SK_NR_getsockopt, a, SOL_SOCKET, SK_SO_TYPE, (i64)&val, (i64)&sl));
    sc1(NR_close, a); sc1(NR_close, b);
}

GEN(getsockopt) {
    i64 a, b;
    sk_pair(&a, &b);
    static u32 val;
    static u32 sl;
    show("getsockopt TYPE", sc5(SK_NR_getsockopt, a, SOL_SOCKET, SK_SO_TYPE, (i64)&val, (i64)&sl));
    puts_("  type="); putu(val); putc_('\n');
    sc1(NR_close, a); sc1(NR_close, b);
    show("getsockopt bad", sc5(SK_NR_getsockopt, 77, SOL_SOCKET, SK_SO_TYPE, (i64)&val, (i64)&sl));
}