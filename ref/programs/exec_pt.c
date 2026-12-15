/* Milestone preempt-timer: /init forks, the child execs `/bin/ptprog` (a static
 * glibc program built by the harness from a seeded C source: CPU-bound children
 * through pipes, sleep-ordering through poll, and a spinner the parent must
 * out-survive), the parent waits and prints @@done. */
#include "rt.h"
enum { NR_fork = 57, NR_execve = 59, NR_wait4 = 61 };
void *memset(void *d, int c, size_t n) { return memset_(d, c, n); }
__attribute__((used)) void exec_pt_main(void) {
    puts_("@@prog\n");
    flush();
    i64 pid = sc0(NR_fork);
    if (pid == 0) {
        static const char *const argv[] = {"ptprog", 0};
        static const char *const envp[] = {"PATH=/bin", "HOME=/", "LC_ALL=C", 0};
        sc3(NR_execve, "/bin/ptprog", argv, envp);
        puts_("@@exec-failed\n");
        flush();
        sc1(NR_exit_group, 127);
    }
    int status = 0;
    if (pid > 0) sc4(NR_wait4, pid, &status, 0, 0);
    else { puts_("@@fork-failed "); putret(pid); putc_('\n'); }
    puts_("@@status "); putd(status); putc_('\n');
    puts_("@@done\n");
    flush();
    sc1(NR_exit_group, 0);
    for (;;) {}
}
__asm__(".text\n.global _start\n_start:\n  xor %rbp, %rbp\n  and $-16, %rsp\n  call exec_pt_main\n  hlt\n");