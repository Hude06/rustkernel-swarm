/* sysfuzz: runs as /init. For each case compiled in (cases.h, written by the
 * harness from the board's seed) it calls one generator and prints what the
 * kernel answered, between markers the harness splits on:
 *
 *   @@case <name> <generator> <seed>
 *   ...lines from the generator...
 *   @@end <name>
 *   ...
 *   @@done
 *
 * The same binary and cases run on Linux 6.12 (the reference) and on
 * rustkernel; the board compares each case's lines byte for byte. */
#include "rt.h"

#define GEN(name) static void gen_##name(rng_t *r)
#include "gens.inc"     /* #include "gen/<file>.c" for every generator file */

struct gen_entry { const char *name; gen_fn fn; };
static const struct gen_entry GENS[] = {
#include "registry.inc" /* {"name", gen_name}, ... */
};

struct case_entry { const char *name; const char *gen; u64 seed; };
static const struct case_entry CASES[] = {
#include "cases.inc"    /* {"c000", "openat", 123}, ... */
};

static int streq(const char *a, const char *b) { while (*a && *a == *b) { a++; b++; } return *a == *b; }

void *memset(void *d, int c, size_t n) { return memset_(d, c, n); }
void *memcpy(void *d, const void *s, size_t n) { u8 *p = d; const u8 *q = s; while (n--) *p++ = *q++; return d; }
void *memmove(void *d, const void *s, size_t n) {
    u8 *p = d; const u8 *q = s;
    if (p < q) while (n--) *p++ = *q++; else { p += n; q += n; while (n--) *--p = *--q; }
    return d;
}
int memcmp(const void *a, const void *b, size_t n) {
    const u8 *p = a, *q = b;
    for (; n; n--, p++, q++) if (*p != *q) return *p - *q;
    return 0;
}

__attribute__((used)) void sysfuzz_main(void) {
    putc_('\n');  /* end whatever line the firmware left open */
    for (size_t i = 0; i < sizeof CASES / sizeof CASES[0]; i++) {
        const struct case_entry *c = &CASES[i];
        puts_("@@case "); puts_(c->name); puts_(" "); puts_(c->gen); puts_(" "); putu(c->seed); putc_('\n');
        gen_fn fn = 0;
        for (size_t g = 0; g < sizeof GENS / sizeof GENS[0]; g++)
            if (streq(GENS[g].name, c->gen)) fn = GENS[g].fn;
        if (fn) {
            rng_t r = {c->seed};
            fn(&r);
        } else {
            puts_("no generator\n");
        }
        flush();
        puts_("@@end "); puts_(c->name); putc_('\n');
    }
    puts_("@@done\n");
    flush();
    sc1(NR_exit_group, 0);
    for (;;) {}
}

__asm__(
    ".text\n"
    ".global _start\n"
    "_start:\n"
    "  xor %rbp, %rbp\n"
    "  and $-16, %rsp\n"
    "  call sysfuzz_main\n"
    "  hlt\n");
