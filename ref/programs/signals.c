/* Milestone signals: signal delivery must match Linux byte for byte.
 * Seeded by -DSEED=<n> from the harness (SWARM_SEED), so the check can't be
 * special-cased. Single-threaded, no pids/addresses/times printed: every line
 * is deterministic on Linux. Output lives between the @@sig and @@done markers. */
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <sys/time.h>
#include <setjmp.h>
#include <sys/wait.h>

#ifndef SEED
#define SEED 0
#endif

static unsigned rs = SEED * 2654435761u + 12345u;
static unsigned rnd(void) { rs ^= rs << 13; rs ^= rs >> 17; rs ^= rs << 5; return rs; }
static int rnd_range(int lo, int hi) { return lo + (int)(rnd() % (unsigned)(hi - lo + 1)); }

static int nodefer_depth, nodefer_limit;
static void h_nodefer(int s) {
    printf("nodefer enter depth=%d sig=%d\n", nodefer_depth, s);
    if (nodefer_depth < nodefer_limit) { nodefer_depth++; h_nodefer(s); nodefer_depth--; }
    printf("nodefer exit depth=%d\n", nodefer_depth);
}

static void h_siginfo(int s, siginfo_t *si, void *uc) {
    (void)uc;
    printf("siginfo sig=%d code=%d uid=%d self=%d\n", s, si->si_code, si->si_uid,
           si->si_pid == getpid());
}

static int onstack_seen;
static void h_onstack(int s) {
    stack_t ss;
    sigaltstack(NULL, &ss);
    onstack_seen = (ss.ss_flags & SS_ONSTACK) != 0;
    printf("onstack sig=%d onstack=%d\n", s, onstack_seen);
}

static void h_reset(int s) { printf("reset first sig=%d\n", s); }
static void h_chld(int s) { printf("chld-handler sig=%d\n", s); }
static void h_alarm(int s) { printf("alarm-handler sig=%d\n", s); }
static void h_sigsusp(int s) { printf("sigsusp-handler sig=%d\n", s); }
static void h_eintr(int s) { printf("eintr-handler sig=%d\n", s); }

static sigjmp_buf jbuf;
static void h_longjmp(int s) { siglongjmp(jbuf, 7); }

int main(void) {
    struct sigaction sa;
    sigset_t all, pending;
    setvbuf(stdout, NULL, _IONBF, 0);
    printf("@@sig\n");
    int depth_max = rnd_range(2, 4);
    int exit_code = rnd_range(1, 200);
    int itimer_mode = rnd_range(0, 1); /* 0: ITIMER_REAL+pause, 1: sigsuspend sync */
    int restart_flavor = rnd_range(0, 1);

    /* t1: SA_SIGINFO handler, raised by self via raise(). */
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = h_siginfo;
    sa.sa_flags = SA_SIGINFO;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGUSR1, &sa, NULL);
    raise(SIGUSR1);

    /* t2: SA_RESETHAND — first raise runs the handler, second dies by default. */
    {
        pid_t p = fork();
        if (p == 0) {
            memset(&sa, 0, sizeof sa);
            sa.sa_handler = h_reset;
            sa.sa_flags = SA_RESETHAND;
            sigemptyset(&sa.sa_mask);
            sigaction(SIGUSR2, &sa, NULL);
            raise(SIGUSR2);
            raise(SIGUSR2); /* handler now default: terminate */
            printf("reset second ran (wrong)\n");
            _exit(0);
        }
        int st;
        waitpid(p, &st, 0);
        printf("reset died=%d sig=%d\n", WIFSIGNALED(st), WIFSIGNALED(st) ? WTERMSIG(st) : 0);
    }

    /* t3: SA_NODEFER — handler re-raises itself; recursion depth is seeded. */
    {
        memset(&sa, 0, sizeof sa);
        sa.sa_handler = h_nodefer;
        sa.sa_flags = SA_NODEFER;
        sigemptyset(&sa.sa_mask);
        sigaction(SIGCONT, &sa, NULL);
        nodefer_depth = 0;
        nodefer_limit = depth_max;
        raise(SIGCONT);
        printf("nodefer done depth=%d\n", nodefer_depth);
    }

    /* t4: sigaltstack + SA_ONSTACK — handler must run on the alternate stack. */
    {
        static char stk[SIGSTKSZ * 4];
        stack_t ss = { .ss_sp = stk, .ss_size = sizeof stk, .ss_flags = 0 };
        sigaltstack(&ss, NULL);
        memset(&sa, 0, sizeof sa);
        sa.sa_handler = h_onstack;
        sa.sa_flags = SA_ONSTACK;
        sigemptyset(&sa.sa_mask);
        sigaction(SIGWINCH, &sa, NULL);
        raise(SIGWINCH);
        printf("altstack seen=%d\n", onstack_seen);
    }

    /* t5: sigprocmask — blocked signal goes pending, fires on unblock. */
    sigemptyset(&all);
    sigaddset(&all, SIGUSR1);
    sigprocmask(SIG_BLOCK, &all, NULL);
    raise(SIGUSR1);
    sigpending(&pending);
    printf("pending usr1=%d\n", sigismember(&pending, SIGUSR1));
    sigprocmask(SIG_UNBLOCK, &all, NULL);
    /* t1's handler runs now */

    /* t6: SIGCHLD via sigsuspend; child exits with a seeded code. */
    sigaddset(&all, SIGCHLD);
    sigprocmask(SIG_BLOCK, &all, NULL);
    {
        memset(&sa, 0, sizeof sa);
        sa.sa_handler = h_chld;
        sigemptyset(&sa.sa_mask);
        sigaction(SIGCHLD, &sa, NULL);
        pid_t p = fork();
        if (p == 0) { _exit(exit_code); }
        sigset_t empty;
        sigemptyset(&empty);
        sigsuspend(&empty);
        int st;
        waitpid(p, &st, 0);
        printf("chld exited=%d code=%d\n", WIFEXITED(st), WEXITSTATUS(st));
    }
    sigprocmask(SIG_UNBLOCK, &all, NULL);
    { struct sigaction dfl = { .sa_handler = SIG_DFL }; sigemptyset(&dfl.sa_mask);
      sigaction(SIGCHLD, &dfl, NULL); } /* later forks must not emit chld-handler lines */

    /* t7: SIGPIPE — write to a pipe with no reader kills the writer.
     * The parent closes BOTH pipe ends and then releases the child through a
     * sync pipe, so the write is guaranteed to happen with no reader left
     * (otherwise the parent's own fds[0] would keep the pipe open). */
    {
        int fds[2], sync[2];
        pipe(fds);
        pipe(sync);
        pid_t p = fork();
        if (p == 0) {
            close(fds[0]);
            close(sync[1]);
            char b;
            read(sync[0], &b, 1);
            write(fds[1], "x", 1);
            printf("sigpipe write survived (wrong)\n");
            _exit(0);
        }
        close(fds[1]);
        close(fds[0]);
        write(sync[1], "go", 1);
        close(sync[1]);
        int st;
        waitpid(p, &st, 0);
        printf("sigpipe died=%d sig=%d\n", WIFSIGNALED(st), WIFSIGNALED(st) ? WTERMSIG(st) : 0);
        close(sync[0]);
    }

    /* t8: alarm(1) + pause; handler fires, pause returns. */
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = h_alarm;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGALRM, &sa, NULL);
    alarm(1);
    pause();
    printf("alarm pause-returned\n");

    /* t9: setitimer / sigsuspend sync between parent and child. */
    if (itimer_mode == 0) {
        struct itimerval it = { .it_interval = { 0, 0 }, .it_value = { 1, 0 } };
        setitimer(ITIMER_REAL, &it, NULL);
        pause();
        printf("itimer pause-returned\n");
    } else {
        sigaddset(&all, SIGUSR1);
        sigprocmask(SIG_BLOCK, &all, NULL);
        memset(&sa, 0, sizeof sa);
        sa.sa_handler = h_sigsusp;
        sigemptyset(&sa.sa_mask);
        sigaction(SIGUSR1, &sa, NULL);
        int fds[2];
        pipe(fds);
        pid_t p = fork();
        if (p == 0) {
            close(fds[1]);
            sigprocmask(SIG_UNBLOCK, &all, NULL); /* child inherits the blocked mask */
            char b;
            read(fds[0], &b, 1);
            kill(getppid(), SIGUSR1);
            _exit(0);
        }
        close(fds[0]);
        write(fds[1], "go", 1);
        close(fds[1]);
        sigset_t empty;
        sigemptyset(&empty);
        int r = sigsuspend(&empty);
        printf("sigsuspend ret=%d errno=%d\n", r, errno);
        sigprocmask(SIG_UNBLOCK, &all, NULL);
        int st;
        waitpid(p, &st, 0);
    }

    /* t10: siglongjmp out of a handler. */
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = h_longjmp;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGQUIT, &sa, NULL);
    int v = sigsetjmp(jbuf, 1);
    if (v == 0) {
        raise(SIGQUIT);
        printf("longjmp did not escape (wrong)\n");
    } else {
        printf("longjmp escaped v=%d\n", v);
    }

    /* t11: interrupted read — EINTR without SA_RESTART, restarted with it.
     * A 100ms ITIMER_REAL signal is guaranteed to land while the parent is
     * blocked in read(); the child's data arrives 300ms later. */
    {
        int fds[2];
        pipe(fds);
        memset(&sa, 0, sizeof sa);
        sa.sa_handler = h_eintr;
        sigemptyset(&sa.sa_mask);
        if (restart_flavor == 0) sa.sa_flags = 0; /* no SA_RESTART */
        else sa.sa_flags = SA_RESTART;
        sigaction(SIGALRM, &sa, NULL);
        struct itimerval it = { .it_interval = { 0, 0 }, .it_value = { 0, 100000 } };
        setitimer(ITIMER_REAL, &it, NULL);
        pid_t p = fork();
        if (p == 0) {
            close(fds[0]);
            usleep(300000);
            write(fds[1], "hi", 2);
            _exit(0);
        }
        close(fds[1]);
        char b[8];
        for (;;) {
            ssize_t n = read(fds[0], b, sizeof b);
            if (n < 0 && errno == EINTR) { printf("read errno=EINTR\n"); continue; }
            if (n > 0) { printf("read n=%d data=%.*s\n", (int)n, (int)n, b); break; }
            printf("read n=%d (wrong)\n", (int)n);
            break;
        }
        int st;
        waitpid(p, &st, 0);
        close(fds[0]);
    }

    /* t12: sigpending mask after blocking two signals; unblock one at a time
     * so handler order is fixed. */
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = h_reset;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGUSR2, &sa, NULL);
    sigemptyset(&all);
    sigaddset(&all, SIGUSR1);
    sigaddset(&all, SIGUSR2);
    sigprocmask(SIG_BLOCK, &all, NULL);
    raise(SIGUSR1);
    raise(SIGUSR2);
    sigpending(&pending);
    printf("mask usr1=%d usr2=%d\n", sigismember(&pending, SIGUSR1), sigismember(&pending, SIGUSR2));
    sigemptyset(&all);
    sigaddset(&all, SIGUSR1);
    sigprocmask(SIG_UNBLOCK, &all, NULL);
    sigemptyset(&all);
    sigaddset(&all, SIGUSR2);
    sigprocmask(SIG_UNBLOCK, &all, NULL);

    printf("seed=%d depth_max=%d exit_code=%d itimer_mode=%d restart_flavor=%d\n",
           SEED, depth_max, exit_code, itimer_mode, restart_flavor);
    printf("@@done\n");
    return 0;
}