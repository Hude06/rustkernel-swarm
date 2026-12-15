/* Resource limits, credential resolution and module/kexec entry points:
 * getrlimit, setrlimit, prlimit64, getrusage, getresuid, getresgid,
 * setresuid, setresgid, setfsuid, setfsgid, init_module, delete_module,
 * finit_module, kexec_load, kexec_file_load
 * (97, 160, 302, 98, 118, 120, 117, 119, 122, 123, 175, 176, 313, 246, 320).
 *
 * The VM runs as root with the init rlimits, so getrlimit/getresuid/... are
 * deterministic. getrusage's timespecs differ between runs, so only its
 * return value is printed. The module/kexec calls are made with arguments
 * that fail before anything is loaded (NULL image, unknown name, bad fd,
 * zero segments), so their errno is deterministic and nothing is executed. */
#define RL_RLIMIT_CPU 0
#define RL_RLIMIT_FSIZE 1
#define RL_RLIMIT_STACK 3
#define RL_RLIMIT_NOFILE 7
#define RL_RLIMIT_NPROC 6
#define RL_RLIMIT_INFINITY 0xffffffffffffffffull

#define RL_NR_getrlimit 97
#define RL_NR_getrusage 98
#define RL_NR_setresuid 117
#define RL_NR_getresuid 118
#define RL_NR_setresgid 119
#define RL_NR_getresgid 120
#define RL_NR_setfsuid 122
#define RL_NR_setfsgid 123
#define RL_NR_setrlimit 160
#define RL_NR_init_module 175
#define RL_NR_delete_module 176
#define RL_NR_kexec_load 246
#define RL_NR_prlimit64 302
#define RL_NR_finit_module 313
#define RL_NR_kexec_file_load 320

struct rl_rlimit { u64 cur; u64 max; };

static void rl_show_limit(const char *tag, i64 r, const struct rl_rlimit *l) {
    show(tag, r);
    if (r == 0) {
        puts_("  cur=");
        putu(l->cur == RL_RLIMIT_INFINITY ? (u64)-1 : l->cur);
        puts_(" max=");
        putu(l->max == RL_RLIMIT_INFINITY ? (u64)-1 : l->max);
        putc_('\n');
    }
}

GEN(getrlimit) {
    /* The (cur, max) pair of the default limits is host-dependent (RLIMIT_NPROC in
     * particular), so only the return value is printed; setrlimit below reads back
     * values the case itself set, which are deterministic. */
    static struct rl_rlimit l;
    int n = 1 + (int)below(r, 4);
    for (int i = 0; i < n; i++) {
        u64 res = chance(r, 30) ? below(r, 16)
                                : (u64[]){ RL_RLIMIT_CPU, RL_RLIMIT_FSIZE, RL_RLIMIT_NPROC,
                                           RL_RLIMIT_STACK, RL_RLIMIT_NOFILE }[below(r, 5)];
        memset_(&l, 0, sizeof l);
        show("getrlimit", sc2(RL_NR_getrlimit, res, (i64)&l));
    }
    show("getrlimit bad res", sc2(RL_NR_getrlimit, 99, (i64)&l));
    show("getrlimit bad ptr", sc2(RL_NR_getrlimit, RL_RLIMIT_NOFILE, (i64)77));
}

GEN(setrlimit) {
    static struct rl_rlimit l;
    memset_(&l, 0, sizeof l);
    show("setrlimit zero", sc2(RL_NR_setrlimit, RL_RLIMIT_NOFILE, (i64)&l));
    l.cur = 64; l.max = 128;
    show("setrlimit 64/128", sc2(RL_NR_setrlimit, RL_RLIMIT_NOFILE, (i64)&l));
    rl_show_limit("getrlimit after", sc2(RL_NR_getrlimit, RL_RLIMIT_NOFILE, (i64)&l), &l);
    l.cur = RL_RLIMIT_INFINITY; l.max = RL_RLIMIT_INFINITY;
    show("setrlimit infinity", sc2(RL_NR_setrlimit, RL_RLIMIT_NOFILE, (i64)&l));
    rl_show_limit("getrlimit inf", sc2(RL_NR_getrlimit, RL_RLIMIT_NOFILE, (i64)&l), &l);
    l.cur = 10; l.max = 5; /* cur > max */
    show("setrlimit cur>max", sc2(RL_NR_setrlimit, RL_RLIMIT_NOFILE, (i64)&l));
    show("setrlimit bad res", sc2(RL_NR_setrlimit, 99, (i64)&l));
    show("setrlimit bad ptr", sc2(RL_NR_setrlimit, RL_RLIMIT_NOFILE, (i64)77));
}

GEN(prlimit64) {
    static struct rl_rlimit in, out;
    memset_(&in, 0, sizeof in); memset_(&out, 0, sizeof out);
    show("prlimit64 query", sc4(RL_NR_prlimit64, 0, RL_RLIMIT_NOFILE, 0, (i64)&out));
    in.cur = 256; in.max = 512;
    show("prlimit64 set", sc4(RL_NR_prlimit64, 0, RL_RLIMIT_NOFILE, (i64)&in, (i64)&out));
    /* out holds the old limit (host-dependent); print only whether it was copied. */
    puts_("  out="); putu(out.cur != 0 || out.max != 0); putc_('\n');
    show("prlimit64 bad pid", sc4(RL_NR_prlimit64, 999999, RL_RLIMIT_NOFILE, 0, (i64)&out));
    show("prlimit64 bad res", sc4(RL_NR_prlimit64, 0, 99, 0, (i64)&out));
}

GEN(getrusage) {
    static u8 ru[160]; /* struct rusage; times are not printed */
    memset_(ru, 0, sizeof ru);
    show("getrusage self", sc2(RL_NR_getrusage, 0, (i64)ru));
    show("getrusage children", sc2(RL_NR_getrusage, 1, (i64)ru));
    show("getrusage bad", sc2(RL_NR_getrusage, 9, (i64)ru));
    show("getrusage bad ptr", sc2(RL_NR_getrusage, 0, (i64)77));
}

GEN(getresuid) {
    static u32 ruid, euid, suid;
    ruid = euid = suid = 0;
    show("getresuid", sc3(RL_NR_getresuid, (i64)&ruid, (i64)&euid, (i64)&suid));
    puts_("  r="); putu(ruid); puts_(" e="); putu(euid); puts_(" s="); putu(suid); putc_('\n');
    show("getresuid bad", sc3(RL_NR_getresuid, (i64)77, (i64)&euid, (i64)&suid));
}

GEN(getresgid) {
    static u32 rgid, egid, sgid;
    rgid = egid = sgid = 0;
    show("getresgid", sc3(RL_NR_getresgid, (i64)&rgid, (i64)&egid, (i64)&sgid));
    puts_("  r="); putu(rgid); puts_(" e="); putu(egid); puts_(" s="); putu(sgid); putc_('\n');
    show("getresgid bad", sc3(RL_NR_getresgid, (i64)77, (i64)&egid, (i64)&sgid));
}



GEN(setfsuid) {
    show("setfsuid 0", sc1(RL_NR_setfsuid, 0));
    show("setfsuid 0 again", sc1(RL_NR_setfsuid, 0));
    show("setfsuid bad", sc1(RL_NR_setfsuid, (u64)-1));
}

GEN(setfsgid) {
    show("setfsgid 0", sc1(RL_NR_setfsgid, 0));
    show("setfsgid 0 again", sc1(RL_NR_setfsgid, 0));
    show("setfsgid bad", sc1(RL_NR_setfsgid, (u64)-1));
}

GEN(init_module) {
    static u8 img[64];
    memset_(img, 0, sizeof img);
    show("init_module null", sc2(RL_NR_init_module, 0, 0));
    show("init_module empty", sc2(RL_NR_init_module, (i64)img, 0));
    show("init_module bad flags", sc3(RL_NR_init_module, (i64)img, 64, 99));
}

GEN(delete_module) {
    show("delete_module missing", sc2(RL_NR_delete_module, (i64)"no_such_mod", 0));
    show("delete_module bad flags", sc2(RL_NR_delete_module, (i64)"no_such_mod", 99));
    show("delete_module empty", sc2(RL_NR_delete_module, (i64)"", 0));
}

GEN(finit_module) {
    show("finit_module badfd", sc3(RL_NR_finit_module, 77, (i64)"", 0));
    show("finit_module badfd2", sc3(RL_NR_finit_module, -1, (i64)"", 0));
}

GEN(kexec_load) {
    show("kexec_load zero", sc4(RL_NR_kexec_load, 0, 0, 0, 0));
    show("kexec_load bad flags", sc4(RL_NR_kexec_load, 0x100000, 0, 0, 99));
}

GEN(kexec_file_load) {
    show("kexec_file_load badfd", sc5(RL_NR_kexec_file_load, 77, 77, 0, 0, 0));
    show("kexec_file_load badfd2", sc5(RL_NR_kexec_file_load, -1, -1, 0, 0, 0));
}
