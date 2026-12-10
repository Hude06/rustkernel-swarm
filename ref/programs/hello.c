/* Milestone run-init: the smallest Linux program. Needs execve of /init, user
 * mode, the syscall instruction, write(1) to the console and exit_group.
 * TOKEN is chosen per run by the harness, so the line can't be faked. */
#include "rt.h"
void *memset(void *d, int c, size_t n) { return memset_(d, c, n); }
__attribute__((used)) void hello_main(void) {
    puts_("hello from userspace " TOKEN "\n");
    puts_("@@done\n");
    flush();
    sc1(NR_exit_group, 0);
    for (;;) {}
}
__asm__(".text\n.global _start\n_start:\n  xor %rbp, %rbp\n  and $-16, %rsp\n  call hello_main\n  hlt\n");
