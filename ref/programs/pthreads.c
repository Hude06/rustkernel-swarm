/* Milestone pthreads (task check-pthreads): a seeded glibc-static -pthread
 * program. Exercises clone-based threads (pthread_create/join), TLS
 * (__thread + pthread_key), pthread_once, a barrier rendezvous, mutex +
 * condvar phase ordering, a rwlock write phase, pthread_kill consumed by
 * sigwaitinfo, and a detached thread synchronized through a condvar.
 *
 * Output determinism: every value a thread produces is stored in a
 * main-thread array indexed by thread number; main prints everything in
 * thread-creation order after joining. Phases are ordered by condvar/barrier
 * waits, never by print order. No pids, addresses, times or floats.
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

#ifndef SEED
#define SEED 0
#endif

#define MAXT 8

static int nthreads;
static int exit_code;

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
static int rw_val;
static int detached_done;
static pthread_mutex_t dmx = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t dcv = PTHREAD_COND_INITIALIZER;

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
    return NULL;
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

int main(void) {
    nthreads = 2 + SEED % 4;          /* 2..5 workers */
    exit_code = 1 + SEED % 250;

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

    for (long i = 0; i < nthreads; i++)
        pthread_join(th[i], NULL);

    /* rwlock write phase, after all readers (workers) are done */
    pthread_rwlock_wrlock(&rw);
    rw_val += SEED * 7 + 1;
    pthread_rwlock_unlock(&rw);

    printf("PT seed %d nthreads %d\n", SEED, nthreads);
    printf("PT once shared_init=%d\n", shared_init);
    for (long i = 0; i < nthreads; i++)
        printf("PT t%ld tls=%d sum=%ld got=%d\n", i, tls_seen[i], sums[i], got_sig[i]);
    printf("PT rw val=%d\n", rw_val);
    printf("PT detached ok\n");
    printf("PT-DONE exit %d\n", exit_code);
    return exit_code;
}