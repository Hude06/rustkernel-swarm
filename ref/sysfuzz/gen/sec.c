/* Capabilities, seccomp, BPF, Landlock, LSM, keys and namespaces: capget, capset,
 * seccomp, bpf, landlock_create_ruleset, landlock_add_rule, landlock_restrict_self,
 * lsm_get_self_attr, lsm_set_self_attr, lsm_list_modules, add_key, request_key, keyctl,
 * unshare, setns, kcmp, ptrace, perf_event_open (125, 126, 317, 321, 444, 445, 446,
 * 459, 460, 461, 248, 249, 250, 272, 308, 312, 101, 298).
 *
 * capget/capset round-trip a zeroed cap header.  seccomp uses SECCOMP_GET_ACTION_AVAIL.
 * bpf uses BPF_MAP_GET_NEXT_ID.  Landlock creates a ruleset and adds a rule.  LSM
 * queries self attrs and lists modules.  add_key/request_key/keyctl use a "user" key.
 * unshare/setns/kcmp/ptrace/perf_event_open are exercised with arguments that fail or
 * succeed deterministically.  The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define SC_SECCOMP_GET_ACTION_AVAIL 1
#define SC_BPF_MAP_GET_NEXT_ID 11
#define SC_LANDLOCK_RULE_PATH_BENEATH 1
#define SC_KEYCTL_READ 2
#define SC_PTRACE_TRACEME 0
#define SC_PERF_TYPE_HW 0

/* x86-64 numbers (ref/syscall_64.tbl). */
#define SC_NR_capget 125
#define SC_NR_capset 126
#define SC_NR_seccomp 317
#define SC_NR_bpf 321
#define SC_NR_landlock_create_ruleset 444
#define SC_NR_landlock_add_rule 445
#define SC_NR_landlock_restrict_self 446
#define SC_NR_lsm_get_self_attr 459
#define SC_NR_lsm_set_self_attr 460
#define SC_NR_lsm_list_modules 461
#define SC_NR_add_key 248
#define SC_NR_request_key 249
#define SC_NR_keyctl 250
#define SC_NR_unshare 272
#define SC_NR_setns 308
#define SC_NR_kcmp 312
#define SC_NR_ptrace 101
#define SC_NR_perf_event_open 298

GEN(capget) {
    static u8 hdr[16], data[32];
    memset_(hdr, 0, sizeof hdr);
    memset_(data, 0, sizeof data);
    show("capget", sc2(SC_NR_capget, hdr, data));
    show("capset", sc2(SC_NR_capset, hdr, data));
    show("capget bad", sc2(SC_NR_capget, (void *)77, data));
}

GEN(capset) {
    static u8 hdr[16], data[32];
    memset_(hdr, 0, sizeof hdr);
    memset_(data, 0, sizeof data);
    show("capset", sc2(SC_NR_capset, hdr, data));
    show("capset bad", sc2(SC_NR_capset, hdr, (void *)77));
}

GEN(seccomp) {
    show("seccomp avail", sc3(SC_NR_seccomp, SC_SECCOMP_GET_ACTION_AVAIL, 0, 0));
    show("seccomp bad op", sc3(SC_NR_seccomp, 99, 0, 0));
}

GEN(bpf) {
    static u32 id;
    show("bpf next id", sc3(SC_NR_bpf, SC_BPF_MAP_GET_NEXT_ID, (i64)&id, 0));
    show("bpf bad cmd", sc3(SC_NR_bpf, 99, (i64)&id, 0));
}

GEN(landlock_create_ruleset) {
    i64 fd = sc3(SC_NR_landlock_create_ruleset, 0, 0, 0);
    puts_("landlock = "); putd(fd); putc_('\n');
    if (fd >= 0) {
        show("add_rule", sc4(SC_NR_landlock_add_rule, fd, SC_LANDLOCK_RULE_PATH_BENEATH, 0, 0));
        show("restrict", sc2(SC_NR_landlock_restrict_self, fd, 0));
        sc1(NR_close, fd);
    }
    show("landlock bad", sc3(SC_NR_landlock_create_ruleset, 0, 0, 0x100));
}

GEN(landlock_add_rule) {
    i64 fd = sc3(SC_NR_landlock_create_ruleset, 0, 0, 0);
    if (fd >= 0) {
        show("add_rule", sc4(SC_NR_landlock_add_rule, fd, SC_LANDLOCK_RULE_PATH_BENEATH, 0, 0));
        sc1(NR_close, fd);
    }
    show("add_rule bad", sc4(SC_NR_landlock_add_rule, 77, SC_LANDLOCK_RULE_PATH_BENEATH, 0, 0));
}

GEN(landlock_restrict_self) {
    i64 fd = sc3(SC_NR_landlock_create_ruleset, 0, 0, 0);
    if (fd >= 0) {
        show("restrict", sc2(SC_NR_landlock_restrict_self, fd, 0));
        sc1(NR_close, fd);
    }
    show("restrict bad", sc2(SC_NR_landlock_restrict_self, 77, 0));
}

GEN(lsm_get_self_attr) {
    static u8 attr[64];
    memset_(attr, 0, sizeof attr);
    show("lsm_get", sc3(SC_NR_lsm_get_self_attr, 0, (i64)attr, 0));
    show("lsm_get bad", sc3(SC_NR_lsm_get_self_attr, 99, (i64)attr, 0));
}

GEN(lsm_set_self_attr) {
    static u8 attr[64];
    memset_(attr, 0, sizeof attr);
    show("lsm_set", sc3(SC_NR_lsm_set_self_attr, 0, (i64)attr, 0));
    show("lsm_set bad", sc3(SC_NR_lsm_set_self_attr, 99, (i64)attr, 0));
}

GEN(lsm_list_modules) {
    static u64 ids;
    static u64 size;
    show("lsm_list", sc3(SC_NR_lsm_list_modules, (i64)&ids, (i64)&size, 0));
    show("lsm_list bad", sc3(SC_NR_lsm_list_modules, (i64)&ids, (i64)&size, 0x100));
}

GEN(add_key) {
    i64 k = sc5(SC_NR_add_key, "user", "d1", "val", 3, -2);
    puts_("add_key ok = "); putd(k >= 0); putc_('\n');
    if (k >= 0) sc2(SC_NR_keyctl, 9, k); /* KEYCTL_UNLINK */
    show("add_key bad", sc5(SC_NR_add_key, "nosuch", "d", "v", 1, -2));
}

GEN(request_key) {
    i64 k = sc4(SC_NR_request_key, "user", "d2", 0, -2);
    puts_("request_key = "); putd(k); putc_('\n');
    if (k >= 0) sc2(SC_NR_keyctl, 9, k);
    show("request_key bad", sc4(SC_NR_request_key, "nosuch", "d", 0, -2));
}

GEN(keyctl) {
    show("keyctl", sc5(SC_NR_keyctl, SC_KEYCTL_READ, 0, 0, 0, 0));
    show("keyctl bad", sc5(SC_NR_keyctl, 99, 0, 0, 0, 0));
}

GEN(unshare) {
    show("unshare", sc1(SC_NR_unshare, 0));
    show("unshare bad", sc1(SC_NR_unshare, 0x100));
}

GEN(setns) {
    show("setns", sc2(SC_NR_setns, 77, 0));
    show("setns bad", sc2(SC_NR_setns, -1, 0));
}

GEN(kcmp) {
    i64 pid = sc0(NR_getpid);
    show("kcmp", sc5(SC_NR_kcmp, pid, pid, 0, 0, 0));
    show("kcmp bad", sc5(SC_NR_kcmp, 999999, pid, 0, 0, 0));
}

GEN(ptrace) {
    show("ptrace", sc4(SC_NR_ptrace, SC_PTRACE_TRACEME, 0, 0, 0));
    show("ptrace bad", sc4(SC_NR_ptrace, 99, 0, 0, 0));
}

GEN(perf_event_open) {
    static u8 attr[128];
    memset_(attr, 0, sizeof attr);
    *(u32 *)attr = 128; /* size */
    i64 fd = sc5(SC_NR_perf_event_open, attr, 0, -1, -1, 0);
    puts_("perf = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("perf bad", sc5(SC_NR_perf_event_open, attr, 999999, -1, -1, 0));
}