/* Probe FUTEX_WAIT_BITSET / WAIT semantics against a zeroed word. */
#include "rt.h"
void *memset(void *d, int c, size_t n) { return memset_(d, c, n); }

#define FUTEX_WAIT 0
#define FUTEX_WAIT_BITSET 9
#define FUTEX_PRIVATE_FLAG 128
#define FUTEX_CLOCK_REALTIME 256
#define FUTEX_BITSET_MATCH_ANY 0xffffffffu

static unsigned w[4];

__attribute__((used)) void probe_main(void) {
    memset_(w, 0, sizeof w);
    i64 r;
    r = sc6(202, (i64)(size_t)&w[0], FUTEX_WAIT_BITSET, 0xdeadbeef, 0, 0, 0);
    puts_("WB val3=0       -> "); putd(r); putc_('\n');
    r = sc6(202, (i64)(size_t)&w[0], FUTEX_WAIT_BITSET, 0xdeadbeef, 0, 0, 1);
    puts_("WB val3=1       -> "); putd(r); putc_('\n');
    r = sc6(202, (i64)(size_t)&w[0], FUTEX_WAIT_BITSET, 0xdeadbeef, 0, 0, (i64)FUTEX_BITSET_MATCH_ANY);
    puts_("WB matchany     -> "); putd(r); putc_('\n');
    r = sc6(202, (i64)(size_t)&w[0], FUTEX_WAIT, 0xdeadbeef, 0, 0, 0);
    puts_("WAIT 0xdeadbeef -> "); putd(r); putc_('\n');
    r = sc6(202, (i64)(size_t)&w[0], FUTEX_WAIT | FUTEX_CLOCK_REALTIME, 0xdeadbeef, 0, 0, 0);
    puts_("WAIT|RT no-to   -> "); putd(r); putc_('\n');
    r = sc6(202, (i64)(size_t)&w[0], FUTEX_WAIT_BITSET | FUTEX_PRIVATE_FLAG, 0xdeadbeef, 0, 0, 0);
    puts_("WB|PRIV val3=0  -> "); putd(r); putc_('\n');
    puts_("@@done\n");
    flush();
    sc1(NR_exit_group, 0);
    for (;;) {}
}
__asm__(".text\n.global _start\n_start:\n  xor %rbp, %rbp\n  and $-16, %rsp\n  call probe_main\n  hlt\n");