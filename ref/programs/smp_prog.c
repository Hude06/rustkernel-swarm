/* Milestone smp (task check-smp): a seeded glibc-static -pthread program run
 * on -smp 4. The affinity syscalls report the real CPU count, and the core of
 * the check is real parallelism: a spin ping-pong across every pair of CPUs,
 * a four-CPU rendezvous, an atomic/mutex contention counter, and sched_getcpu
 * after pinning. A single-CPU kernel cannot finish the ping-pong inside the
 * harness timeout (every hand-off would need a full timeslice) and reports the
 * wrong sched_getcpu, so the check fails loudly until the kernel is SMP.
 *
 * Output determinism: every value a thread or child produces is stored in a
 * main-thread array indexed by its number; main prints everything after
 * joining/waiting. Phases are ordered by barrier/wait, never by print order.
 * No pids, addresses, times or floats.
 *
 * Built by scripts/checks/rk.py with: cc -static -pthread -O1 -DSEED=<seed>.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

#ifndef SEED
#define SEED 0
#endif

#define MAXT 4
#define NCPUS 4

static int exit_code;
static unsigned long sums[MAXT];
static int churn_counts[MAXT];
static pthread_barrier_t bar;
static pthread_mutex_t cmx = PTHREAD_MUTEX_INITIALIZER;
static long shared_counter;
static int detached_done;
static pthread_mutex_t dmx = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t dcv = PTHREAD_COND_INITIALIZER;

/* D: spin ping-pong token, shared by a pair of pinned threads. */
static _Atomic int pp_token;
static _Atomic int pp_go;
static pthread_barrier_t pp_bar;

/* E: rendezvous arrival counter. */
static _Atomic int rv_arrival;
static _Atomic int rv_done;

/* F: contention counters. */
static _Atomic long f_atomic;
static long f_mutex;
static pthread_mutex_t fmx = PTHREAD_MUTEX_INITIALIZER;

/* G: sched_getcpu results. */
static int g_cpu[MAXT];

static int pp_rounds;
static long f_n;

/* The 6 pairs of the 4 CPUs. */
static const int pp_pairs[6][2] = {{0, 1}, {0, 2}, {0, 3}, {1, 2}, {1, 3}, {2, 3}};

/* A seeded LCG stream, identical per call site. */
static unsigned long lcg(unsigned long *s) {
    *s = *s * 1664525ul + 1013904223ul;
    return *s;
}

static void pin(int cpu) {
    cpu_set_t cs;
    CPU_ZERO(&cs);
    CPU_SET(cpu, &cs);
    sched_setaffinity(0, sizeof cs, &cs);
}

/* --- old D: barrier-synchronized worker (sums + mmap churn) --- */
static void *worker(void *arg) {
    long i = (long)arg;
    unsigned long s = 12345ul + SEED * 7919ul + (unsigned long)i * 104729ul;
    long acc = 0;
    for (int k = 0; k < 2000; k++) {
        acc += (long)(lcg(&s) & 0xff);
    }
    sums[i] = (unsigned long)acc;
    int rounds = 0;
    for (int r = 0; r < 3; r++) {
        size_t n = 4096 * (1 + (int)(lcg(&s) % 4));
        char *p = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (p == MAP_FAILED) {
            churn_counts[i] = -1;
            break;
        }
        memset(p, (int)(lcg(&s) & 0xff), n);
        munmap(p, n);
        rounds++;
    }
    churn_counts[i] = rounds;
    pthread_barrier_wait(&bar);
    return NULL;
}

static void *detached(void *arg) {
    (void)arg;
    for (int k = 0; k < 5000; k++) {
        pthread_mutex_lock(&cmx);
        shared_counter++;
        pthread_mutex_unlock(&cmx);
    }
    pthread_mutex_lock(&dmx);
    detached_done = 1;
    pthread_cond_broadcast(&dcv);
    pthread_mutex_unlock(&dmx);
    return NULL;
}

/* --- new D: spin ping-pong between two pinned CPUs, no syscalls/yields --- */
static void *pp_thread(void *arg) {
    long idx = (long)arg;          /* pair*2 + side */
    int pair = (int)(idx / 2);
    int side = (int)(idx % 2);
    pin(pp_pairs[pair][side]);
    pthread_barrier_wait(&pp_bar);
    while (!atomic_load_explicit(&pp_go, memory_order_acquire)) {
    }
    int rounds = pp_rounds;
    for (int r = 0; r < rounds; r++) {
        if (side == 0) {
            while (atomic_load_explicit(&pp_token, memory_order_acquire) != -1) {
            }
            atomic_store_explicit(&pp_token, r, memory_order_release);
        } else {
            while (atomic_load_explicit(&pp_token, memory_order_acquire) != r) {
            }
            atomic_store_explicit(&pp_token, -1, memory_order_release);
        }
    }
    return NULL;
}

/* --- new E: four-CPU rendezvous then seeded work + checksum --- */
static void *rv_thread(void *arg) {
    long i = (long)arg;
    pin((int)i);
    atomic_fetch_add_explicit(&rv_arrival, 1, memory_order_seq_cst);
    /* spin until all four arrive, with a generous bound */
    long bound = 60000000L;
    while (atomic_load_explicit(&rv_arrival, memory_order_seq_cst) < NCPUS && bound-- > 0) {
    }
    unsigned long s = 777ul + SEED * 131ul + (unsigned long)i * 911ul;
    unsigned long acc = 0;
    for (int k = 0; k < 50000; k++) {
        acc += (lcg(&s) & 0xffff);
    }
    sums[i] = acc;
    atomic_store_explicit(&rv_done, 1, memory_order_release);
    return NULL;
}

/* --- new F: atomic + mutex contention on pinned CPUs --- */
static void *f_thread(void *arg) {
    long i = (long)arg;
    pin((int)i);
    long n = f_n;
    for (long k = 0; k < n; k++) {
        atomic_fetch_add_explicit(&f_atomic, 1, memory_order_seq_cst);
    }
    for (long k = 0; k < n; k++) {
        pthread_mutex_lock(&fmx);
        f_mutex++;
        pthread_mutex_unlock(&fmx);
    }
    return NULL;
}

/* --- new G: sched_getcpu after pinning --- */
static void *g_thread(void *arg) {
    long i = (long)arg;
    pin((int)i);
    g_cpu[i] = sched_getcpu();
    return NULL;
}

int main(void) {
    signal(SIGPIPE, SIG_IGN);
    unsigned long s = 987654321ul + SEED;
    pp_rounds = 200000 + (int)(s % 300001ul);   /* 200k..500k */
    f_n = 1000000L + (s % 500000ul);            /* >= 1M */

    /* --- A: the CPU mask the kernel reports --- */
    cpu_set_t mask;
    memset(&mask, 0, sizeof mask);
    int n = sched_getaffinity(0, sizeof mask, &mask);
    printf("A getaff n=%d mask=", n);
    for (int i = 0; i < 8; i++) printf("%02x", ((unsigned char *)&mask)[i]);
    printf("\n");

    /* --- B/C: pin to cpu 1, then to cpus 1+2, reading back each time --- */
    cpu_set_t cs;
    CPU_ZERO(&cs);
    CPU_SET(1, &cs);
    int r1 = sched_setaffinity(0, sizeof cs, &cs);
    CPU_ZERO(&cs);
    n = sched_getaffinity(0, sizeof mask, &mask);
    printf("B set1 r=%d mask=", r1);
    for (int i = 0; i < 8; i++) printf("%02x", ((unsigned char *)&mask)[i]);
    printf("\n");
    CPU_ZERO(&cs);
    CPU_SET(1, &cs);
    CPU_SET(2, &cs);
    int r2 = sched_setaffinity(0, sizeof cs, &cs);
    CPU_ZERO(&cs);
    n = sched_getaffinity(0, sizeof mask, &mask);
    printf("C set12 r=%d mask=", r2);
    for (int i = 0; i < 8; i++) printf("%02x", ((unsigned char *)&mask)[i]);
    printf("\n");
    /* back to all cpus for the workload */
    memset(&mask, 0xff, sizeof mask);
    sched_setaffinity(0, sizeof mask, &mask);

    /* --- D0: barrier-synchronized workers + a detached racer --- */
    pthread_barrier_init(&bar, NULL, MAXT + 1);
    pthread_t th[MAXT];
    for (long i = 0; i < MAXT; i++) {
        if (pthread_create(&th[i], NULL, worker, (void *)i) != 0) {
            printf("D0 create-failed %ld\n", i);
            exit_code = 90 + (int)i;
            goto join0;
        }
    }
    {
        pthread_t dt;
        if (pthread_create(&dt, NULL, detached, NULL) != 0) {
            printf("D0 detached-failed\n");
            exit_code = 95;
        } else {
            pthread_detach(dt);
        }
    }
    {
        int rounds = 0;
        for (int r = 0; r < 3; r++) {
            size_t nn = 4096 * (1 + (int)(lcg(&s) % 4));
            char *p = mmap(NULL, nn, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (p == MAP_FAILED) {
                churn_counts[MAXT] = -1;
                break;
            }
            memset(p, (int)(lcg(&s) & 0xff), nn);
            munmap(p, nn);
            rounds++;
        }
        churn_counts[MAXT] = rounds;
    }
    pthread_barrier_wait(&bar);
join0:
    for (long i = 0; i < MAXT; i++) {
        pthread_join(th[i], NULL);
    }
    pthread_mutex_lock(&dmx);
    while (!detached_done) pthread_cond_wait(&dcv, &dmx);
    pthread_mutex_unlock(&dmx);
    for (long i = 0; i < MAXT; i++) {
        printf("D0 sums[%ld]=%lu churn=%d\n", i, sums[i], churn_counts[i]);
    }
    printf("D0 main-churn=%d counter=%ld\n", churn_counts[MAXT], shared_counter);

    /* --- D: spin ping-pong across all 6 pairs of the 4 CPUs --- */
    pthread_barrier_init(&pp_bar, NULL, 2);
    for (int pair = 0; pair < 6; pair++) {
        atomic_store(&pp_token, -1);
        atomic_store(&pp_go, 0);
        pthread_t pp[2];
        pthread_create(&pp[0], NULL, pp_thread, (void *)(long)(pair * 2 + 0));
        pthread_create(&pp[1], NULL, pp_thread, (void *)(long)(pair * 2 + 1));
        atomic_store_explicit(&pp_go, 1, memory_order_release);
        pthread_join(pp[0], NULL);
        pthread_join(pp[1], NULL);
        printf("D pair=%d,%d rounds=%d\n", pp_pairs[pair][0], pp_pairs[pair][1], pp_rounds);
    }

    /* --- E: four-CPU rendezvous --- */
    atomic_store(&rv_arrival, 0);
    atomic_store(&rv_done, 0);
    pthread_t rv[NCPUS];
    for (int i = 0; i < NCPUS; i++) {
        pthread_create(&rv[i], NULL, rv_thread, (void *)(long)i);
    }
    for (int i = 0; i < NCPUS; i++) {
        pthread_join(rv[i], NULL);
    }
    printf("E %s\n", atomic_load(&rv_arrival) >= NCPUS ? "rendezvous ok" : "timeout");
    for (int i = 0; i < NCPUS; i++) {
        printf("E cs[%d]=%lu\n", i, sums[i]);
    }

    /* --- F: atomic + mutex contention --- */
    atomic_store(&f_atomic, 0);
    f_mutex = 0;
    pthread_t ft[NCPUS];
    for (int i = 0; i < NCPUS; i++) {
        pthread_create(&ft[i], NULL, f_thread, (void *)(long)i);
    }
    for (int i = 0; i < NCPUS; i++) {
        pthread_join(ft[i], NULL);
    }
    printf("F atomic=%ld mutex=%ld n=%ld\n",
           (long)atomic_load(&f_atomic), f_mutex, f_n);

    /* --- G: sched_getcpu after pinning --- */
    pthread_t gt[NCPUS];
    for (int i = 0; i < NCPUS; i++) {
        pthread_create(&gt[i], NULL, g_thread, (void *)(long)i);
    }
    for (int i = 0; i < NCPUS; i++) {
        pthread_join(gt[i], NULL);
    }
    for (int i = 0; i < NCPUS; i++) {
        printf("G cpu[%d]=%d\n", i, g_cpu[i]);
    }

    /* --- H: fork child mmap churn, parent waits --- */
    pid_t pid = fork();
    if (pid == 0) {
        unsigned long cs2 = 555ul + SEED;
        int rounds = 0;
        int bad = 0;
        for (int r = 0; r < 4; r++) {
            size_t nn = 4096 * (1 + (int)(lcg(&cs2) % 8));
            char *p = mmap(NULL, nn, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (p == MAP_FAILED) {
                bad = 1;
                break;
            }
            memset(p, (int)(lcg(&cs2) & 0xff), nn);
            munmap(p, nn);
            rounds++;
        }
        _exit(bad ? 1 : (int)(lcg(&cs2) % 200));
    }
    int st = 0;
    if (pid > 0) waitpid(pid, &st, 0);
    printf("H child status=%d\n", st);

    printf("S-DONE\n");
    return exit_code;
}