/*
 * Thread-local storage: GEN(set_thread_area), GEN(get_thread_area),
 * GEN(modify_ldt), GEN(rseq), GEN(membarrier), GEN(restart_syscall).
 *
 * The rules this file lives by, and the reason each one is here:
 *
 *  - Nothing here can block: every call is a pure state query or a
 *    descriptor write that answers immediately.
 *  - Only return values, counts and op codes are printed. In
 *    particular the descriptor structs are NEVER printed back: a
 *    get_thread_area result or a kernel-written rseq field could
 *    carry a kernel-derived value (KASLR moves kernel text between
 *    boots), and an address is exactly what fs.c forbids printing.
 *    The LDT read buffer is likewise only counted, never echoed.
 *  - State that survives across calls (which LDT slots are written,
 *    whether rseq or membarrier registration happened) has a call
 *    order fixed by the seed, so two boots under the same seed reach
 *    the same states.
 *
 * Layout facts are from the frozen reference table and the UAPI
 * headers (asm/ldt.h, linux/rseq.h, linux/membarrier.h): struct
 * user_desc is four u32s — entry_number, base_addr, limit, then a
 * bitfield word (seg_32bit:1, contents:2, read_exec_only:1,
 * limit_in_pages:1, seg_not_present:1, useable:1, lm:1); an "empty"
 * desc has read_exec_only|seg_not_present set and everything else
 * zero. modify_ldt funcs are 0 (read, returns a byte count), 1 and
 * 0x11 (write a user_desc), 2 (read an entry), and anything else is
 * ENOSYS; a write needs bytecount == 16. The membarrier commands are
 * single bits (QUERY=0, GLOBAL=1, GLOBAL_EXPEDITED=2,
 * REGISTER_GLOBAL_EXPEDITED=4, PRIVATE_EXPEDITED=8,
 * REGISTER_PRIVATE_EXPEDITED=16, SYNC_CORE=32, REGISTER_SYNC_CORE=
 * 64, RSEQ=128, REGISTER_RSEQ=256, GET_REGISTRATIONS=512). rseq
 * takes (ptr, rseq_len, flags, sig) with RSEQ_FLAG_UNREGISTER=1.
 */

#define NR_set_thread_area   205
#define NR_get_thread_area   211
#define NR_restart_syscall   219
#define NR_modify_ldt        154
#define NR_rseq              334
#define NR_membarrier        324

/* user_desc bitfield word bits, low to high */
#define UD_SEG32       (1u << 0)
#define UD_CONT_DATA   (0u << 1)
#define UD_CONT_STACK  (1u << 1)
#define UD_CONT_CODE   (2u << 1)
#define UD_CONT_CONF   (3u << 1)
#define UD_REXONLY     (1u << 3)
#define UD_LIMITPG     (1u << 4)
#define UD_NOTPRES     (1u << 5)
#define UD_USEABLE     (1u << 6)
#define UD_LM          (1u << 7)
#define UD_EMPTY       (UD_REXONLY | UD_NOTPRES)

#define LDT_ENTRIES    8192
#define LDT_SIZE       (LDT_ENTRIES * 8)   /* 65536 */

#define MB_QUERY                 0u
#define MB_GLOBAL                1u
#define MB_GLOBAL_EXPEDITED      2u
#define MB_REGISTER_GLOBAL_EXP   4u
#define MB_PRIVATE_EXPEDITED     8u
#define MB_REGISTER_PRIVATE_EXP  16u
#define MB_PRIVATE_EXP_SYNC_CORE 32u
#define MB_REGISTER_SYNC_CORE   64u
#define MB_PRIVATE_EXP_RSEQ      128u
#define MB_REGISTER_EXP_RSEQ     256u
#define MB_GET_REGISTRATIONS     512u

#define RSEQ_UNREGISTER  1u

static u32 LDTBUF[LDT_SIZE / 4];   /* modify_ldt func-0 target */
static u32 RS[32];                 /* rseq registration area, zeroed */

/* Build a user_desc in a four-u32 buffer. */
static void mkdesc(u32 *ud, u32 entry, u32 base, u32 limit, u32 bits)
{
    ud[0] = entry;
    ud[1] = base;
    ud[2] = limit;
    ud[3] = bits;
}

GEN(set_thread_area)
{
    u32 ud[4];
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u32 entry = (u32)PICK(r, 0, 1, 2, 3, 4, 7, 0xffffffffu, 8192, 8193);
        u32 base = (u32)PICK(r, 0, 0x1000, 0x7fff0000, 0xffffffff);
        u32 limit = (u32)PICK(r, 0, 1, 0xfffff, 0xffffffff);
        u32 bits = (u32)PICK(r, UD_EMPTY, UD_SEG32 | UD_CONT_DATA | UD_USEABLE | UD_LIMITPG,
                             UD_SEG32 | UD_CONT_CODE | UD_USEABLE | UD_LIMITPG,
                             UD_SEG32 | UD_CONT_STACK | UD_USEABLE | UD_LIMITPG,
                             UD_SEG32 | UD_CONT_CONF,            /* conforming code */
                             UD_SEG32 | UD_CONT_CODE,            /* code, not present? no: */
                             UD_CONT_DATA,                       /* no seg32, no useable */
                             UD_EMPTY | UD_LM);
        int bad = chance(r, 10);
        mkdesc(ud, entry, base, limit, bits);
        puts_("set_thread_area(entry=");
        if (entry == 0xffffffffu) puts_("-1"); else putu(entry);
        puts_(" bits="); putx(bits);
        show(")", bad ? sc1(NR_set_thread_area, (u64)(size_t)BADPTR)
                      : sc1(NR_set_thread_area, (u64)(size_t)ud));
    }
    show("set_thread_area(-1, empty)", ({ mkdesc(ud, 0xffffffffu, 0, 0, UD_EMPTY);
        sc1(NR_set_thread_area, (u64)(size_t)ud); }));
    show("set_thread_area(NULL)", sc1(NR_set_thread_area, 0));
}

GEN(get_thread_area)
{
    u32 ud[4];
    int n = 2 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u32 entry = (u32)PICK(r, 0, 1, 2, 3, 4, 7, 0xffffffffu, 100, 8192);
        int bad = chance(r, 10);
        mkdesc(ud, entry, 0, 0, 0);
        puts_("get_thread_area(entry=");
        if (entry == 0xffffffffu) puts_("-1"); else putu(entry);
        show(")", bad ? sc1(NR_get_thread_area, (u64)(size_t)BADPTR)
                      : sc1(NR_get_thread_area, (u64)(size_t)ud));
        /* the struct is deliberately not printed: kernel-filled fields
         * could carry a boot-varying value */
    }
    show("get_thread_area(NULL)", sc1(NR_get_thread_area, 0));
}

GEN(modify_ldt)
{
    u32 ud[4];
    int n = 3 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u32 func = (u32)PICK(r, 0, 1, 2, 0x11, 3, 4, 0x12, 99);
        int bad = chance(r, 10);
        u64 ptr;
        u64 bc;
        if (func == 0) {
            ptr = bad ? (u64)(size_t)BADPTR : (u64)(size_t)LDTBUF;
            bc = (u64)PICK(r, 16, 64, 256, 4096, 65536, 0);
        } else {
            u32 entry = (u32)PICK(r, 0, 1, 2, 3, 0xffffffffu, 8192);
            u32 bits = (u32)PICK(r, UD_EMPTY,
                                 UD_SEG32 | UD_CONT_DATA | UD_USEABLE | UD_LIMITPG,
                                 UD_SEG32 | UD_CONT_CODE | UD_USEABLE | UD_LIMITPG,
                                 UD_SEG32 | UD_CONT_CONF, UD_CONT_DATA);
            mkdesc(ud, entry,
                   (u32)PICK(r, 0, 0x1000, 0x7fff0000),
                   (u32)PICK(r, 0, 1, 0xfffff), bits);
            ptr = bad ? (u64)(size_t)BADPTR : (u64)(size_t)ud;
            /* funcs 1/0x11 write a descriptor (16 bytes required; probe wrong
             * sizes). funcs 2/3/0x12 READ into ptr, which is ud[4] = 16 bytes,
             * so bc must never exceed 16 or the kernel overflows the stack. */
            bc = (func == 1 || func == 0x11)
                ? (u64)PICK(r, 16, 16, 16, 8, 32)
                : (u64)PICK(r, 16, 0, 16);
        }
        if (!bad && func == 0 && chance(r, 90))
            ptr = (u64)(size_t)0;                   /* EINVAL: ptr is 0 */
        puts_("modify_ldt(func="); putx(func);
        puts_(bad ? ", BAD" : (func == 0 ? ", read" : ", desc"));
        puts_(" bc="); putu(bc);
        show(")", sc3(NR_modify_ldt, (u64)func, ptr, bc));
    }
    /* fixed tail: write a known desc to slot 1, read the LDT back,
     * read slot 1's entry, then the removed funcs */
    mkdesc(ud, 1, 0x1000, 0xfffff, UD_SEG32 | UD_CONT_DATA | UD_USEABLE | UD_LIMITPG);
    show("ldt write(1,data)", sc3(NR_modify_ldt, 1, (u64)(size_t)ud, 16));
    show("ldt read(16)", sc3(NR_modify_ldt, 0, (u64)(size_t)LDTBUF, 16));
    mkdesc(ud, 1, 0, 0, 0);
    show("ldt read_entry(1)", sc3(NR_modify_ldt, 2, (u64)(size_t)ud, 16));
    mkdesc(ud, 1, 0, 0, UD_EMPTY);
    show("ldt clear(1)", sc3(NR_modify_ldt, 1, (u64)(size_t)ud, 16));
    show("ldt func3", sc3(NR_modify_ldt, 3, (u64)(size_t)ud, 16));
    show("ldt func99", sc3(NR_modify_ldt, 99, (u64)(size_t)ud, 16));
}

GEN(rseq)
{
    int n = 3 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u32 len = (u32)PICK(r, 0, 8, 16, 24, 28, 32, 36, 64, 128);
        u32 flags = (u32)PICK(r, 0, 0, 0, 1, 2, 3, 4, 7, 0x100);
        u32 sig = (u32)PICK(r, 0, 10, 13, 999, 0x7fffffff);
        int bad = chance(r, 10);
        /* zero the area so each case starts from a known state shape */
        memset_(RS, 0, sizeof RS);
        puts_("rseq(len="); putu(len);
        puts_(" fl="); putx(flags);
        puts_(" sig="); putu(sig);
        show(")", bad ? sc4(NR_rseq, (u64)(size_t)BADPTR, len, flags, sig)
                      : sc4(NR_rseq, (u64)(size_t)RS, len, flags, sig));
    }
    /* fixed tail: a plausible register, re-register, unregister,
     * unregister again — whatever the reference answers, it answers
     * the same every boot */
    memset_(RS, 0, sizeof RS);
    show("rseq register(32,0,10)", sc4(NR_rseq, (u64)(size_t)RS, 32, 0, 10));
    show("rseq register again", sc4(NR_rseq, (u64)(size_t)RS, 32, 0, 10));
    show("rseq unregister", sc4(NR_rseq, (u64)(size_t)RS, 32, RSEQ_UNREGISTER, 10));
    show("rseq unregister again", sc4(NR_rseq, (u64)(size_t)RS, 32, RSEQ_UNREGISTER, 10));
    show("rseq(BAD)", sc4(NR_rseq, (u64)(size_t)BADPTR, 32, 0, 10));
    show("rseq(len 0)", sc4(NR_rseq, (u64)(size_t)RS, 0, 0, 10));
}

GEN(membarrier)
{
    int n = 3 + (int)below(r, 5);
    for (int i = 0; i < n; i++) {
        u32 cmd = (u32)PICK(r, MB_QUERY, MB_GLOBAL, MB_GLOBAL_EXPEDITED,
                            MB_REGISTER_GLOBAL_EXP, MB_PRIVATE_EXPEDITED,
                            MB_REGISTER_PRIVATE_EXP, MB_PRIVATE_EXP_SYNC_CORE,
                            MB_REGISTER_SYNC_CORE, MB_PRIVATE_EXP_RSEQ,
                            MB_REGISTER_EXP_RSEQ, MB_GET_REGISTRATIONS,
                            3, 5, 7, 10, 99);
        u32 flags = (u32)PICK(r, 0, 0, 0, 0, 1, 2);
        puts_("membarrier(cmd="); putx(cmd);
        puts_(" fl="); putx(flags);
        show(")", sc2(NR_membarrier, (u64)cmd, (u64)flags));
    }
    /* fixed tail: query, then the registration ladder in a fixed
     * order, so the registration-dependent answers that follow are
     * the same every boot */
    show("mb query", sc2(NR_membarrier, MB_QUERY, 0));
    show("mb global", sc2(NR_membarrier, MB_GLOBAL, 0));
    show("mb global expedited", sc2(NR_membarrier, MB_GLOBAL_EXPEDITED, 0));
    show("mb register global expedited", sc2(NR_membarrier, MB_REGISTER_GLOBAL_EXP, 0));
    show("mb private expedited (pre-reg)", sc2(NR_membarrier, MB_PRIVATE_EXPEDITED, 0));
    show("mb register private expedited", sc2(NR_membarrier, MB_REGISTER_PRIVATE_EXP, 0));
    show("mb private expedited", sc2(NR_membarrier, MB_PRIVATE_EXPEDITED, 0));
    show("mb sync core (pre-reg)", sc2(NR_membarrier, MB_PRIVATE_EXP_SYNC_CORE, 0));
    show("mb register sync core", sc2(NR_membarrier, MB_REGISTER_SYNC_CORE, 0));
    show("mb sync core", sc2(NR_membarrier, MB_PRIVATE_EXP_SYNC_CORE, 0));
    show("mb rseq (pre-reg)", sc2(NR_membarrier, MB_PRIVATE_EXP_RSEQ, 0));
    show("mb register rseq", sc2(NR_membarrier, MB_REGISTER_EXP_RSEQ, 0));
    show("mb rseq", sc2(NR_membarrier, MB_PRIVATE_EXP_RSEQ, 0));
    show("mb get registrations", sc2(NR_membarrier, MB_GET_REGISTRATIONS, 0));
    show("mb bad cmd", sc2(NR_membarrier, 99, 0));
    show("mb flags", sc2(NR_membarrier, MB_GLOBAL, 1));
}

GEN(restart_syscall)
{
    int n = 1 + (int)below(r, 3);
    for (int i = 0; i < n; i++)
        show("restart_syscall", sc0(NR_restart_syscall));
}