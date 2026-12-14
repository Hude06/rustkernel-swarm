/* System V IPC: shmget, shmat, shmctl, shmdt, semget, semop, semctl, semtimedop,
 * msgget, msgsnd, msgrcv, msgctl (29, 30, 31, 67, 64, 65, 66, 220, 68, 69, 70, 71).
 *
 * Each generator creates an object with a fixed key, exercises it and removes it with
 * IPC_RMID, so repeated runs see the same state.  shmat's returned address is not
 * printed.  semop/semtimedop use a zeroed sembuf and a zero timeout.  msgsnd/msgrcv
 * round-trip a one-byte message.  The fixture tree (/fixture, /scratch, /tmp) is not
 * touched. */
#define IP_CREAT 0x200
#define IP_RMID 0
#define IP_SETVAL 2
#define IP_GETVAL 12
#define IP_PID 0
#define IP_SHM_RDONLY 0x1000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define IP_NR_shmget 29
#define IP_NR_shmat 30
#define IP_NR_shmctl 31
#define IP_NR_shmdt 67
#define IP_NR_semget 64
#define IP_NR_semop 65
#define IP_NR_semctl 66
#define IP_NR_semtimedop 220
#define IP_NR_msgget 68
#define IP_NR_msgsnd 69
#define IP_NR_msgrcv 70
#define IP_NR_msgctl 71

struct ip_sembuf { unsigned short num; short op; short flags; };
struct ip_msg { long mtype; char mtext[8]; };

GEN(shmget) {
    i64 id = sc3(IP_NR_shmget, 0x1234, 4096, IP_CREAT | 0600);
    puts_("shmget = "); putd(id); putc_('\n');
    if (id >= 0) {
        i64 a = sc3(IP_NR_shmat, id, 0, 0);
        puts_("shmat ok = "); putd(a != 0 && (i64)a > -4095); putc_('\n');
        if ((i64)a > -4095) sc1(IP_NR_shmdt, a);
        show("shmctl RMID", sc3(IP_NR_shmctl, id, IP_RMID, 0));
    }
    show("shmget again", sc3(IP_NR_shmget, 0x1234, 4096, IP_CREAT | 0600));
    show("shmget bad", sc3(IP_NR_shmget, 0x1234, 0, IP_CREAT | 0600));
}

GEN(shmat) {
    i64 id = sc3(IP_NR_shmget, 0x2345, 4096, IP_CREAT | 0600);
    if (id >= 0) {
        i64 a = sc3(IP_NR_shmat, id, 0, IP_SHM_RDONLY);
        puts_("shmat ok = "); putd((i64)a > -4095); putc_('\n');
        if ((i64)a > -4095) sc1(IP_NR_shmdt, a);
        show("shmat bad id", sc3(IP_NR_shmat, 999999, 0, 0));
        sc3(IP_NR_shmctl, id, IP_RMID, 0);
    }
}

GEN(shmctl) {
    i64 id = sc3(IP_NR_shmget, 0x3456, 4096, IP_CREAT | 0600);
    if (id >= 0) {
        show("shmctl STAT", sc3(IP_NR_shmctl, id, 11, 0));
        show("shmctl RMID", sc3(IP_NR_shmctl, id, IP_RMID, 0));
        show("shmctl again", sc3(IP_NR_shmctl, id, IP_RMID, 0));
    }
    show("shmctl bad", sc3(IP_NR_shmctl, 999999, IP_RMID, 0));
}

GEN(shmdt) {
    i64 id = sc3(IP_NR_shmget, 0x4567, 4096, IP_CREAT | 0600);
    if (id >= 0) {
        i64 a = sc3(IP_NR_shmat, id, 0, 0);
        if ((i64)a > -4095) show("shmdt", sc1(IP_NR_shmdt, a));
        show("shmdt bad", sc1(IP_NR_shmdt, (void *)77));
        sc3(IP_NR_shmctl, id, IP_RMID, 0);
    }
}

GEN(semget) {
    i64 id = sc3(IP_NR_semget, 0x5678, 1, IP_CREAT | 0600);
    puts_("semget = "); putd(id); putc_('\n');
    if (id >= 0) {
        static struct ip_sembuf sb[1];
        memset_(sb, 0, sizeof sb);
        show("semop", sc3(IP_NR_semop, id, sb, 1));
        show("semctl GETVAL", sc4(IP_NR_semctl, id, IP_GETVAL, 0, 0));
        sc4(IP_NR_semctl, id, IP_RMID, 0, 0);
    }
    show("semget bad", sc3(IP_NR_semget, 0x5678, 0, IP_CREAT | 0600));
}

GEN(semop) {
    i64 id = sc3(IP_NR_semget, 0x6789, 1, IP_CREAT | 0600);
    if (id >= 0) {
        static struct ip_sembuf sb[1];
        memset_(sb, 0, sizeof sb);
        show("semop", sc3(IP_NR_semop, id, sb, 1));
        show("semop bad", sc3(IP_NR_semop, 999999, sb, 1));
        sc4(IP_NR_semctl, id, IP_RMID, 0, 0);
    }
}

GEN(semctl) {
    i64 id = sc3(IP_NR_semget, 0x7890, 1, IP_CREAT | 0600);
    if (id >= 0) {
        show("semctl GETVAL", sc4(IP_NR_semctl, id, IP_GETVAL, 0, 0));
        show("semctl SETVAL", sc5(IP_NR_semctl, id, IP_SETVAL, 0, 1, 0));
        show("semctl GETVAL2", sc4(IP_NR_semctl, id, IP_GETVAL, 0, 0));
        sc4(IP_NR_semctl, id, IP_RMID, 0, 0);
    }
    show("semctl bad", sc4(IP_NR_semctl, 999999, IP_GETVAL, 0, 0));
}

GEN(semtimedop) {
    i64 id = sc3(IP_NR_semget, 0x8901, 1, IP_CREAT | 0600);
    if (id >= 0) {
        static struct ip_sembuf sb[1];
        static u64 ts[2];
        memset_(sb, 0, sizeof sb);
        memset_(ts, 0, 16);
        show("semtimedop", sc4(IP_NR_semtimedop, id, sb, 1, ts));
        show("semtimedop bad", sc4(IP_NR_semtimedop, 999999, sb, 1, ts));
        sc4(IP_NR_semctl, id, IP_RMID, 0, 0);
    }
}

GEN(msgget) {
    i64 id = sc2(IP_NR_msgget, 0x9012, IP_CREAT | 0600);
    puts_("msgget = "); putd(id); putc_('\n');
    if (id >= 0) sc3(IP_NR_msgctl, id, IP_RMID, 0);
    show("msgget again", sc2(IP_NR_msgget, 0x9012, IP_CREAT | 0600));
    show("msgget bad", sc2(IP_NR_msgget, 0x9012, 0));
}

GEN(msgsnd) {
    i64 id = sc2(IP_NR_msgget, 0xa013, IP_CREAT | 0600);
    if (id >= 0) {
        static struct ip_msg m;
        m.mtype = 1;
        m.mtext[0] = 'h';
        show("msgsnd", sc4(IP_NR_msgsnd, id, &m, 1, 0));
        sc3(IP_NR_msgctl, id, IP_RMID, 0);
    }
    show("msgsnd bad", sc4(IP_NR_msgsnd, 999999, (struct ip_msg *)0, 1, 0));
}

GEN(msgrcv) {
    i64 id = sc2(IP_NR_msgget, 0xb014, IP_CREAT | 0600);
    if (id >= 0) {
        static struct ip_msg m;
        m.mtype = 1;
        m.mtext[0] = 'a';
        sc4(IP_NR_msgsnd, id, &m, 1, 0);
        static struct ip_msg rb;
        show("msgrcv", sc5(IP_NR_msgrcv, id, &rb, 1, 0, 0));
        puts_("  type="); putd(rb.mtype); putc_('\n');
        sc3(IP_NR_msgctl, id, IP_RMID, 0);
    }
    show("msgrcv bad", sc5(IP_NR_msgrcv, 999999, (struct ip_msg *)0, 1, 0, 0));
}

GEN(msgctl) {
    i64 id = sc2(IP_NR_msgget, 0xc015, IP_CREAT | 0600);
    if (id >= 0) {
        show("msgctl STAT", sc3(IP_NR_msgctl, id, 1, 0));
        show("msgctl RMID", sc3(IP_NR_msgctl, id, IP_RMID, 0));
        show("msgctl again", sc3(IP_NR_msgctl, id, IP_RMID, 0));
    }
    show("msgctl bad", sc3(IP_NR_msgctl, 999999, IP_RMID, 0));
}