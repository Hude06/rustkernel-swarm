/* Milestone smp (task check-smp): a seeded glibc-static -pthread program run
 * on -smp 4. Exercises the affinity syscalls (the kernel's CPU count shows up
 * in sched_getaffinity's mask), pthread contention over a barrier, a fork
 * child doing mmap/munmap churn while the parent does the same (TLB
 * shootdown via IPIs on a real SMP kernel), and a detached thread racing the
 * main thread on a shared counter.
 *
 * Output determinism: every value a thread or child produces is stored in a
 * main-thread array indexed by its number; main prints everything after
 * joining/waiting. Phases are ordered by barrier/wait, never by print order.
 * No pids, addresses, times or floats.
 *
 * Built by scripts/checks/rk.py with: cc -static -pthread -O1 -DSEED=<seed>.
 * On a kernel without SMP the affinity masks differ from Linux's (one CPU),
 * so the check fails loudly.
 */
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <signal.h>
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

static int exit_code;
static unsigned long sums[MAXT];
static int churn_counts[MAXT];
static pthread_barrier_t bar;
static pthread_mutex_t cmx = PTHREAD_MUTEX_INITIALIZER;
static long shared_counter;
static int detached_done;
static pthread_mutex_t dmx = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t dcv = PTHREAD_COND_INITIALIZER;

/* A seeded LCG stream, identical per call site. */
static unsigned long lcg(unsigned long *s) {
    *s = *s * 1664525ul + 1013904223ul;
    return *s;
}

static void *worker(void *arg) {
    long i = (long)arg;
    unsigned long s = 12345ul + SEED * 7919ul + (unsigned long)i * 104729ul;
    long acc = 0;
    for (int k = 0; k < 2000; k++) {
        acc += (long)(lcg(&s) & 0xff);
    }
    sums[i] = (unsigned long)acc;
    /* churn: mmap/write/munmap a seeded size, count rounds */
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

int main(void) {
    signal(SIGPIPE, SIG_IGN);
    unsigned long s = 987654321ul + SEED;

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

    /* --- D: barrier-synchronized workers + a detached racer --- */
    pthread_barrier_init(&bar, NULL, MAXT + 1);
    pthread_t th[MAXT];
    for (long i = 0; i < MAXT; i++) {
        if (pthread_create(&th[i], NULL, worker, (void *)i) != 0) {
            printf("D create-failed %ld\n", i);
            exit_code = 90 + (int)i;
            goto join;
        }
    }
    {
        pthread_t dt;
        if (pthread_create(&dt, NULL, detached, NULL) != 0) {
            printf("D detached-failed\n");
            exit_code = 95;
        } else {
            pthread_detach(dt);
        }
    }
    /* main does the same churn while workers run */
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
join:
    for (long i = 0; i < MAXT; i++) {
        pthread_join(th[i], NULL);
    }
    pthread_mutex_lock(&dmx);
    while (!detached_done) pthread_cond_wait(&dcv, &dmx);
    pthread_mutex_unlock(&dmx);
    for (long i = 0; i < MAXT; i++) {
        printf("D sums[%ld]=%lu churn=%d\n", i, sums[i], churn_counts[i]);
    }
    printf("D main-churn=%d counter=%ld\n", churn_counts[MAXT], shared_counter);

    /* --- E: fork child mmap churn, parent waits --- */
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
    printf("E child status=%d\n", st);

    printf("S-DONE\n");
    return exit_code;
}