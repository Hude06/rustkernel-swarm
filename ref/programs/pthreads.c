/* Milestone pthreads v2 (task check-pthreads-v2, supervisor #96 review): a
 * seeded glibc-static -pthread program. Exercises clone-based threads
 * (pthread_create/join with real return values), TLS (__thread +
 * pthread_key), pthread_once, a barrier rendezvous, mutex+condvar phase
 * ordering, a CONTENDED mutex counter (K seeded iterations per worker so
 * threads overlap across timer ticks) plus the same loop with
 * __atomic_fetch_add, a producer/consumer bounded queue (capacity 4, mutex +
 * two condvars), concurrent rwlock readers with a writer checking for torn
 * reads, pthread_kill consumed by sigwaitinfo, a detached thread, and 64
 * short-lived threads joined in batches of 8 (thread exit + CLEARTID wake).
 *
 * Output determinism: every value is stored in main-thread arrays indexed by
 * thread number; main prints everything in a fixed order after joining.
 * Phases are ordered by condvar/barrier waits, never by print order. No
 * pids, addresses, times or floats.
 *
 * Built by scripts/checks/rk.py with: cc -static -pthread -O1 -DSEED=<seed>.
 * On a kernel without thread support pthread_create fails and the program
 * prints PT-create-failed and exits non-zero, so the check fails loudly.
 */
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef SEED
#define SEED 0
#endif

#define MAXT 8

static int nthreads;
static int exit_code;
static int k_iters;          /* contended-mutex iterations per worker */
static int pc_items;         /* items per producer */
static int rw_rounds;        /* rwlock writer rounds */

static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cv = PTHREAD_COND_INITIALIZER;
static int phase1_done;
static int phase2_go;
static pthread_barrier_t bar;

/* contended counters */
static pthread_mutex_t cm = PTHREAD_MUTEX_INITIALIZER;
static long shared_lock;
static _Atomic long shared_atomic;

/* producer/consumer bounded queue, capacity 4 */
static pthread_mutex_t qm = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t qnotfull = PTHREAD_COND_INITIALIZER;
static pthread_cond_t qnotempty = PTHREAD_COND_INITIALIZER;
static int qbuf[4];
static int qhead, qtail, qcount;
static int qprod_left, qcons_left;   /* remaining producers / consumers */
static long qsum;

/* rwlock torn-read test */
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static int rw_a, rw_b;
static int torn_count;

static pthread_once_t once = PTHREAD_ONCE_INIT;
static pthread_key_t key;
static int shared_init;
static _Thread_local int tls_v;
static long sums[MAXT];
static int tls_seen[MAXT];
static int got_sig[MAXT];
static long join_val[MAXT];
static int detached_done;
static long det_val;
static pthread_mutex_t dmx = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t dcv = PTHREAD_COND_INITIALIZER;
static int shortjoined;

static void once_init(void) { shared_init = SEED * 3 + 11; }

static void *worker(void *arg) {
    long i = (long)arg;
    pthread_once(&once, once_init);
    tls_v = (int)(i * 100 + SEED);
    pthread_setspecific(key, &tls_v);
    int *sp = pthread_getspecific(key);
    tls_seen[i] = sp ? *sp : -1;

    /* rendezvous: all workers arrive here before any phase-1 work */
    pthread_barrier_wait(&bar);

    /* deterministic per-thread integer work */
    long s = 0;
    for (long k = 0; k < 1000; k++)
        s += (i * k + SEED + k) % 97;
    sums[i] = s;

    /* contended mutex counter: K lock/unlock rounds, threads overlap */
    for (int k = 0; k < k_iters; k++) {
        pthread_mutex_lock(&cm);
        shared_lock++;
        pthread_mutex_unlock(&cm);
    }
    /* same volume without the lock */
    for (int k = 0; k < k_iters; k++)
        atomic_fetch_add_explicit(&shared_atomic, 1, memory_order_relaxed);

    /* phase 1: announce, then wait for main to open phase 2 */
    pthread_mutex_lock(&m);
    phase1_done++;
    pthread_cond_broadcast(&cv);
    while (!phase2_go)
        pthread_cond_wait(&cv, &m);
    pthread_mutex_unlock(&m);

    /* rwlock readers: rdlock in rounds, check the writer's pair is never torn */
    for (int r = 0; r < rw_rounds; r++) {
        pthread_rwlock_rdlock(&rw);
        if (rw_a != rw_b)
            __atomic_fetch_add(&torn_count, 1, __ATOMIC_RELAXED);
        pthread_rwlock_unlock(&rw);
    }

    /* thread 0 consumes a pthread_kill'd SIGUSR1 via sigwaitinfo */
    if (i == 0) {
        sigset_t set;
        sigemptyset(&set);
        sigaddset(&set, SIGUSR1);
        int sig = sigwaitinfo(&set, NULL);
        got_sig[0] = (sig == SIGUSR1);
    }
    return (void *)(intptr_t)(i * 1000 + SEED);
}

static void *producer(void *arg) {
    long id = (long)arg;
    for (int n = 0; n < pc_items; n++) {
        int v = (int)((id * 37 + n * 11 + SEED) % 101);
        pthread_mutex_lock(&qm);
        while (qcount == 4)
            pthread_cond_wait(&qnotfull, &qm);
        qbuf[qtail] = v;
        qtail = (qtail + 1) & 3;
        qcount++;
        pthread_cond_signal(&qnotempty);
        pthread_mutex_unlock(&qm);
    }
    pthread_mutex_lock(&qm);
    qprod_left--;
    pthread_cond_broadcast(&qnotempty);
    pthread_mutex_unlock(&qm);
    return NULL;
}

static void *consumer(void *arg) {
    long total = 0;
    for (;;) {
        int v;
        pthread_mutex_lock(&qm);
        while (qcount == 0 && qcons_left > 0) {
            if (qprod_left == 0 && qcount == 0)
                break;
            pthread_cond_wait(&qnotempty, &qm);
        }
        if (qcount == 0) {
            pthread_mutex_unlock(&qm);
            break;
        }
        v = qbuf[qhead];
        qhead = (qhead + 1) & 3;
        qcount--;
        pthread_cond_signal(&qnotfull);
        pthread_mutex_unlock(&qm);
        total += v;
    }
    pthread_mutex_lock(&qm);
    qcons_left--;
    qsum += total;
    pthread_cond_broadcast(&qnotfull);
    pthread_mutex_unlock(&qm);
    return (void *)(intptr_t)total;
}

static void *writer(void *arg) {
    for (int r = 1; r <= rw_rounds; r++) {
        pthread_rwlock_wrlock(&rw);
        rw_a = r;
        rw_b = r;
        pthread_rwlock_unlock(&rw);
    }
    return NULL;
}

static void *shortlived(void *arg) {
    long s = 0;
    for (long k = 0; k < 50; k++)
        s += (k + SEED) % 31;
    return (void *)(intptr_t)s;
}

static void *detached(void *arg) {
    long s = 0;
    for (long k = 0; k < 500; k++)
        s += (k * k + SEED) % 89;
    pthread_mutex_lock(&dmx);
    det_val = s; /* own slot: rw_a belongs to the writer thread */
    detached_done = 1;
    pthread_cond_broadcast(&dcv);
    pthread_mutex_unlock(&dmx);
    pthread_exit(NULL);
    return NULL;
}

int main(void) {
    nthreads = 2 + SEED % 4;          /* 2..5 workers */
    exit_code = 1 + SEED % 250;
    k_iters = 200000 + SEED % 800000; /* 200k..1M contended iterations */
    pc_items = 50 + SEED % 150;       /* items per producer */
    rw_rounds = 10 + SEED % 20;       /* writer rounds */

    /* SIGUSR1 blocked everywhere; worker 0 consumes it with sigwaitinfo */
    sigset_t set;
    sigemptyset(&set);
    sigaddset(&set, SIGUSR1);
    pthread_sigmask(SIG_BLOCK, &set, NULL);

    pthread_key_create(&key, NULL);
    pthread_barrier_init(&bar, NULL, nthreads);
    qprod_left = 2;
    qcons_left = 2;

    pthread_t th[MAXT];
    for (long i = 0; i < nthreads; i++) {
        if (pthread_create(&th[i], NULL, worker, (void *)i) != 0) {
            printf("PT-create-failed i=%ld\n", i);
            return 90;
        }
    }
    pthread_t w;
    if (pthread_create(&w, NULL, writer, NULL) != 0) {
        printf("PT-create-failed writer\n");
        return 91;
    }
    pthread_t p[2], c[2];
    for (int i = 0; i < 2; i++) {
        if (pthread_create(&p[i], NULL, producer, (void *)(intptr_t)i) != 0) {
            printf("PT-create-failed producer\n");
            return 92;
        }
        if (pthread_create(&c[i], NULL, consumer, (void *)(intptr_t)i) != 0) {
            printf("PT-create-failed consumer\n");
            return 93;
        }
    }

    /* main waits for all workers to finish phase 1, then opens phase 2 */
    pthread_mutex_lock(&m);
    while (phase1_done < nthreads)
        pthread_cond_wait(&cv, &m);
    phase2_go = 1;
    pthread_cond_broadcast(&cv);
    pthread_mutex_unlock(&m);

    /* pthread_kill: wake worker 0's sigwaitinfo */
    if (pthread_kill(th[0], SIGUSR1) != 0) {
        printf("PT-kill-failed\n");
        return 94;
    }

    /* detached thread, synchronized through its condvar before we print */
    pthread_t dt;
    if (pthread_create(&dt, NULL, detached, NULL) != 0) {
        printf("PT-detach-create-failed\n");
        return 95;
    }
    pthread_detach(dt);
    pthread_mutex_lock(&dmx);
    while (!detached_done)
        pthread_cond_wait(&dcv, &dmx);
    pthread_mutex_unlock(&dmx);

    /* join everything; workers return seeded values through pthread_join */
    for (long i = 0; i < nthreads; i++) {
        void *r;
        pthread_join(th[i], &r);
        join_val[i] = (long)(intptr_t)r;
    }
    void *pr, *cr;
    long csum0 = 0;
    pthread_join(w, &pr);
    for (int i = 0; i < 2; i++) {
        pthread_join(p[i], &pr);
        pthread_join(c[i], &cr);
        csum0 += (long)(intptr_t)cr;
    }

    /* 64 short-lived threads in batches of 8: exit + CLEARTID futex wake */
    for (int b = 0; b < 8; b++) {
        pthread_t s[8];
        for (int i = 0; i < 8; i++) {
            if (pthread_create(&s[i], NULL, shortlived, NULL) != 0) {
                printf("PT-short-create-failed b=%d\n", b);
                return 96;
            }
        }
        for (int i = 0; i < 8; i++) {
            void *r;
            pthread_join(s[i], &r);
            shortjoined++;
        }
    }

    /* rwlock write phase is done by the writer thread; readers already ran */

    printf("PT seed %d nthreads %d\n", SEED, nthreads);
    printf("PT once shared_init=%d\n", shared_init);
    for (long i = 0; i < nthreads; i++)
        printf("PT t%ld tls=%d sum=%ld got=%d join=%ld\n",
               i, tls_seen[i], sums[i], got_sig[i], join_val[i]);
    printf("PT contended lock=%ld atomic=%ld expect=%ld\n",
           shared_lock, (long)shared_atomic, (long)nthreads * k_iters);
    printf("PT pc items=%d sum=%ld csum=%ld\n", 2 * pc_items, qsum, csum0);
    printf("PT rw torn=%d val=%d rounds=%d det=%ld\n", torn_count, rw_a, rw_rounds, det_val);
    printf("PT short joined=%d\n", shortjoined);
    printf("PT detached ok\n");
    printf("PT-DONE exit %d\n", exit_code);
    return exit_code;
}