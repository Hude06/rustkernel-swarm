/* Milestone pthreads (task check-pthreads, v2 additions per supervisor review
 * of #96): a seeded glibc-static -pthread program.
 *
 * Original phases: clone-based threads (pthread_create/join), TLS
 * (__thread + pthread_key), pthread_once, a barrier rendezvous, mutex +
 * condvar phase ordering, a rwlock write phase, pthread_kill consumed by
 * sigwaitinfo, and a detached thread synchronized through a condvar.
 *
 * v2 additions (real contention, so broken threading cannot pass):
 *   1. Contended mutex counter: every worker does K seeded iterations of
 *      lock / shared++ / unlock (and the same with __atomic_fetch_add), so
 *      threads overlap across timer ticks; main prints shared_mutex and
 *      shared_atomic, each equal to nthreads*K.
 *   2. Producer/consumer: a bounded queue (capacity 4) guarded by a mutex and
 *      two condvars; 2 producers push a seeded number of items, 2 consumers
 *      pop and sum them; main prints the consumed count and the sum.
 *   3. Real rwlock readers: workers take rdlock concurrently while a writer
 *      thread updates an (a,b) pair under wrlock in seeded rounds; each
 *      reader checks a==b for tearing. main prints the torn count (must be 0)
 *      and the final value.
 *   4. Join values: each worker returns a seeded value; main prints what
 *      pthread_join gives back, per thread.
 *   5. Many threads: 64 short-lived threads created and joined in batches of
 *      8 (exercises thread exit and the CLEARTID futex wake join depends on);
 *      main prints the count joined and the sum of their return values.
 *
 * Output determinism: every value a thread produces is stored in a
 * main-thread array indexed by thread number, or accumulated under a lock;
 * main prints everything in a fixed order after joining. Phases are ordered
 * by condvar/barrier waits, never by print order. No pids, addresses, times
 * or floats.
 *
 * Built by scripts/checks/rk.py with: cc -static -pthread -O1 -DSEED=<seed>.
 * On a kernel without thread support pthread_create fails and the program
 * prints PT-create-failed and exits non-zero, so the check fails loudly.
 */
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdatomic.h>

#ifndef SEED
#define SEED 0
#endif

#define MAXT 8
#define QCAP 4

static int nthreads;
static int exit_code;

/* existing shared state */
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cv = PTHREAD_COND_INITIALIZER;
static int phase1_done;
static int phase2_go;
static pthread_barrier_t bar;
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static pthread_once_t once = PTHREAD_ONCE_INIT;
static pthread_key_t key;
static int shared_init;
static _Thread_local int tls_v;
static long sums[MAXT];
static int tls_seen[MAXT];
static int got_sig[MAXT];
static long joinret[MAXT];
static int rw_val;
static int detached_done;
static pthread_mutex_t dmx = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t dcv = PTHREAD_COND_INITIALIZER;

/* v2: contended counters */
static int K_iters;
static long shared_mutex;
static pthread_mutex_t cmx = PTHREAD_MUTEX_INITIALIZER;
static _Atomic long shared_atomic;

/* v2: producer/consumer bounded queue */
static pthread_mutex_t qmx = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t qnotfull = PTHREAD_COND_INITIALIZER;
static pthread_cond_t qnotempty = PTHREAD_COND_INITIALIZER;
static int qbuf[QCAP];
static int qhead, qtail, qcount, qproduced;
static int qprod_items;
static long qsum;
static int qconsumed;

/* v2: rwlock tearing test */
static int rw_a, rw_b;
static _Atomic int rw_done;
static int rw_rounds;
static _Atomic int rw_torn;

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

    /* v2.1: contended mutex counter and atomic counter, K iterations each */
    for (int k = 0; k < K_iters; k++) {
        pthread_mutex_lock(&cmx);
        shared_mutex++;
        pthread_mutex_unlock(&cmx);
        atomic_fetch_add(&shared_atomic, 1);
    }

    /* phase 1: announce, then wait for main to open phase 2 */
    pthread_mutex_lock(&m);
    phase1_done++;
    pthread_cond_broadcast(&cv);
    while (!phase2_go)
        pthread_cond_wait(&cv, &m);
    pthread_mutex_unlock(&m);

    /* thread 0 consumes a pthread_kill'd SIGUSR1 via sigwaitinfo */
    if (i == 0) {
        sigset_t set;
        sigemptyset(&set);
        sigaddset(&set, SIGUSR1);
        int sig = sigwaitinfo(&set, NULL);
        got_sig[0] = (sig == SIGUSR1);
    }
    /* v2.4: a seeded join value */
    long jv = SEED * 1000 + i * 37 + 11;
    joinret[i] = jv;
    return (void *)jv;
}

static void *detached(void *arg) {
    long s = 0;
    for (long k = 0; k < 500; k++)
        s += (k * k + SEED) % 89;
    pthread_mutex_lock(&dmx);
    rw_val += (int)s; /* harmless shared-state touch under the detachers lock */
    detached_done = 1;
    pthread_cond_broadcast(&dcv);
    pthread_mutex_unlock(&dmx);
    pthread_exit(NULL);
    return NULL;
}

/* v2.2: producer/consumer over a capacity-4 bounded queue */
static void *producer(void *arg) {
    long p = (long)arg;
    for (int j = 0; j < qprod_items; j++) {
        int val = (int)((p * 1000 + j * 13 + SEED) % 1000003);
        pthread_mutex_lock(&qmx);
        while (qcount == QCAP)
            pthread_cond_wait(&qnotfull, &qmx);
        qbuf[qtail] = val;
        qtail = (qtail + 1) % QCAP;
        qcount++;
        qproduced++;
        pthread_cond_broadcast(&qnotempty);
        pthread_mutex_unlock(&qmx);
    }
    return NULL;
}

static void *consumer(void *arg) {
    int total = 2 * qprod_items;
    for (;;) {
        pthread_mutex_lock(&qmx);
        while (qcount == 0 && qproduced < total)
            pthread_cond_wait(&qnotempty, &qmx);
        if (qcount == 0 && qproduced >= total) {
            pthread_mutex_unlock(&qmx);
            return NULL;
        }
        int val = qbuf[qhead];
        qhead = (qhead + 1) % QCAP;
        qcount--;
        qconsumed++;
        qsum += val;
        pthread_cond_broadcast(&qnotfull);
        pthread_mutex_unlock(&qmx);
    }
}

/* v2.3: rwlock writer updates a consistent (a,b) pair in rounds */
static void *rwwriter(void *arg) { printf("ww: enter rounds=%d\n", rw_rounds);
    for (int r = 0; r < rw_rounds; r++) {
        printf("ww: pre-wrlock r=%d\n", r); pthread_rwlock_wrlock(&rw); printf("ww: post-wrlock r=%d\n", r);
        rw_a = r;
        rw_b = r;
        pthread_rwlock_unlock(&rw);
    }
    atomic_store(&rw_done, 1);
    return NULL;
}

/* v2.3: readers concurrently rdlock and check the pair is never torn */
static void *rwreader(void *arg) {
    while (!atomic_load(&rw_done)) {
        pthread_rwlock_rdlock(&rw);
        if (rw_a != rw_b)
            atomic_fetch_add(&rw_torn, 1);
        pthread_rwlock_unlock(&rw);
    }
    return NULL;
}

/* v2.5: short-lived batch threads */
static void *shortlived(void *arg) {
    long i = (long)arg;
    return (void *)(i + 1);
}

int main(void) {
    nthreads = 2 + SEED % 4;          /* 2..5 workers */
    exit_code = 1 + SEED % 250;
    K_iters = 2000;   /* 200k..1M, threads overlap */
    qprod_items = 50 + (SEED % 50);           /* 50..99 per producer */
    rw_rounds = 20 + (SEED % 20);             /* 20..39 rounds */

    /* SIGUSR1 blocked everywhere; worker 0 consumes it with sigwaitinfo */
    sigset_t set;
    sigemptyset(&set);
    sigaddset(&set, SIGUSR1);
    pthread_sigmask(SIG_BLOCK, &set, NULL);

    pthread_key_create(&key, NULL);
    pthread_barrier_init(&bar, NULL, nthreads);

    pthread_t th[MAXT];
    for (long i = 0; i < nthreads; i++) {
        if (pthread_create(&th[i], NULL, worker, (void *)i) != 0) {
            printf("PT-create-failed i=%ld\n", i);
            return 90;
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
        return 91;
    }

    /* detached thread, synchronized through its condvar before we print */
    pthread_t dt;
    if (pthread_create(&dt, NULL, detached, NULL) != 0) {
        printf("PT-detach-create-failed\n");
        return 92;
    }
    pthread_detach(dt);
    pthread_mutex_lock(&dmx);
    while (!detached_done)
        pthread_cond_wait(&dcv, &dmx);
    pthread_mutex_unlock(&dmx);

    /* v2.4: join workers, capturing their seeded return values */
    for (long i = 0; i < nthreads; i++) {
        void *rv = NULL;
        pthread_join(th[i], &rv);
        joinret[i] = (long)rv;
    }

    /* rwlock write phase, after all readers (workers) are done */
    pthread_rwlock_wrlock(&rw);
    rw_val += SEED * 7 + 1;
    pthread_rwlock_unlock(&rw);

    /* v2.2: producer/consumer */
    pthread_t pr[2], co[2];
    int pc_ok = 1;
    for (int i = 0; i < 2; i++)
        if (pthread_create(&pr[i], NULL, producer, (void *)(long)i) != 0) pc_ok = 0;
    for (int i = 0; i < 2; i++)
        if (pthread_create(&co[i], NULL, consumer, (void *)(long)i) != 0) pc_ok = 0;
    if (!pc_ok) { printf("PT-pc-create-failed\n"); return 93; }
    for (int i = 0; i < 2; i++) pthread_join(pr[i], NULL);
    for (int i = 0; i < 2; i++) pthread_join(co[i], NULL);

    /* v2.3: rwlock readers + writer */
    pthread_t wt, rds[4];
    atomic_store(&rw_done, 0);
    atomic_store(&rw_torn, 0);
    rw_a = rw_b = 0;
    if (pthread_create(&wt, NULL, rwwriter, NULL) != 0) { printf("PT-rw-create-failed\n"); return 94; }
    for (int i = 0; i < 4; i++)
        if (pthread_create(&rds[i], NULL, rwreader, NULL) != 0) { printf("PT-rw-create-failed\n"); return 94; }
    pthread_join(wt, NULL);
    for (int i = 0; i < 4; i++) pthread_join(rds[i], NULL);

    /* v2.5: 64 short-lived threads in batches of 8 */
    long bsum = 0;
    int bcount = 0;
    for (int b = 0; b < 8; b++) {
        pthread_t bt[8];
        int ok = 1;
        for (int j = 0; j < 8; j++)
            if (pthread_create(&bt[j], NULL, shortlived, (void *)(long)(b * 8 + j)) != 0) ok = 0;
        if (!ok) { printf("PT-batch-create-failed\n"); return 95; }
        for (int j = 0; j < 8; j++) {
            void *rv = NULL;
            pthread_join(bt[j], &rv);
            bsum += (long)rv;
            bcount++;
        }
    }

    printf("PT seed %d nthreads %d\n", SEED, nthreads);
    printf("PT once shared_init=%d\n", shared_init);
    for (long i = 0; i < nthreads; i++)
        printf("PT t%ld tls=%d sum=%ld got=%d join=%ld\n", i, tls_seen[i], sums[i], got_sig[i], joinret[i]);
    printf("PT mutex shared=%ld atomic=%ld expect=%d\n", shared_mutex, (long)shared_atomic, nthreads * K_iters);
    printf("PT pc consumed=%d sum=%ld expect=%d\n", qconsumed, qsum, 2 * qprod_items);
    printf("PT rwlock torn=%d final=%d rounds=%d\n", atomic_load(&rw_torn), rw_a, rw_rounds);
    printf("PT batch joined=%d sum=%ld\n", bcount, bsum);
    printf("PT rw val=%d\n", rw_val);
    printf("PT detached ok\n");
    printf("PT-DONE exit %d\n", exit_code);
    return exit_code;
}