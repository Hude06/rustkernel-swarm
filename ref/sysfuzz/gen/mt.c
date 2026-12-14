/* Mounts and quotas: mount, umount2, pivot_root, chroot, open_tree, move_mount, fsopen,
 * fsconfig, fsmount, fspick, mount_setattr, statmount, listmount, swapon, swapoff,
 * quotactl, quotactl_fd (165, 166, 155, 161, 428, 429, 430, 431, 432, 433, 442, 457,
 * 458, 167, 168, 179, 443).
 *
 * Most calls use paths or fds that fail deterministically (ENOENT/EINVAL).  fsopen opens
 * a tmpfs config fd; fsconfig/fsmount/fspick exercise it.  chroot moves to /fixture and
 * back within the generator so later cases of the same generator see a fixed root.
 * swapon/swapoff have no swap device (ENOENT).  The fixture tree (/fixture, /scratch,
 * /tmp) is not otherwise modified. */
#define MT_MS_RDONLY 1
#define MT_MOVE_MOUNT_FROM 1
#define MT_MOVE_MOUNT_TO 2
#define MT_OPEN_CLOEXEC 0x80000
#define MT_FSPICK_CLOEXEC 0x80000

/* x86-64 numbers (ref/syscall_64.tbl). */
#define MT_NR_mount 165
#define MT_NR_umount2 166
#define MT_NR_pivot_root 155
#define MT_NR_chroot 161
#define MT_NR_open_tree 428
#define MT_NR_move_mount 429
#define MT_NR_fsopen 430
#define MT_NR_fsconfig 431
#define MT_NR_fsmount 432
#define MT_NR_fspick 433
#define MT_NR_mount_setattr 442
#define MT_NR_statmount 457
#define MT_NR_listmount 458
#define MT_NR_swapon 167
#define MT_NR_swapoff 168
#define MT_NR_quotactl 179
#define MT_NR_quotactl_fd 443

GEN(mount) {
    show("mount missing", sc5(MT_NR_mount, "/no/src", "/no/tgt", "tmpfs", 0, 0));
    show("mount bad type", sc5(MT_NR_mount, "tmpfs", "/no/tgt", "nosuchfs", 0, 0));
    show("mount null", sc5(MT_NR_mount, 0, 0, 0, 0, 0));
}

GEN(umount2) {
    show("umount missing", sc2(MT_NR_umount2, "/no/tgt", 0));
    show("umount bad flag", sc2(MT_NR_umount2, "/no/tgt", 0x100));
}

GEN(pivot_root) {
    show("pivot_root", sc2(MT_NR_pivot_root, "/no/new", "/no/old"));
    show("pivot_root same", sc2(MT_NR_pivot_root, "/", "/"));
}

GEN(chroot) {
    show("chroot fixture", sc1(MT_NR_chroot, "/fixture"));
    show("chroot back", sc1(MT_NR_chroot, "/"));
    show("chroot missing", sc1(MT_NR_chroot, "/no/such"));
}

GEN(open_tree) {
    show("open_tree missing", sc3(MT_NR_open_tree, -100, "/no/tree", 0));
    show("open_tree cwd", sc3(MT_NR_open_tree, -100, "", MT_OPEN_CLOEXEC));
    show("open_tree bad df", sc3(MT_NR_open_tree, 77, "/fixture", 0));
}

GEN(move_mount) {
    show("move_mount", sc5(MT_NR_move_mount, -100, "/no/src", -100, "/no/dst", MT_MOVE_MOUNT_FROM | MT_MOVE_MOUNT_TO));
    show("move_mount bad", sc5(MT_NR_move_mount, 77, "/fixture", 77, "/fixture", 0));
}

GEN(fsopen) {
    i64 fd = sc2(MT_NR_fsopen, "tmpfs", 0);
    puts_("fsopen = "); putd(fd); putc_('\n');
    if (fd >= 0) sc1(NR_close, fd);
    show("fsopen bad", sc2(MT_NR_fsopen, "nosuchfs", 0));
}

GEN(fsconfig) {
    i64 fd = sc2(MT_NR_fsopen, "tmpfs", 0);
    if (fd >= 0) {
        show("fsconfig", sc5(MT_NR_fsconfig, fd, 0, "source", (i64)0, 0));
        show("fsconfig bad", sc5(MT_NR_fsconfig, 77, 0, "source", (i64)0, 0));
        sc1(NR_close, fd);
    }
}

GEN(fsmount) {
    i64 fd = sc2(MT_NR_fsopen, "tmpfs", 0);
    if (fd >= 0) {
        i64 m = sc3(MT_NR_fsmount, fd, 0, 0);
        puts_("fsmount = "); putd(m); putc_('\n');
        if (m >= 0) sc1(NR_close, m);
        sc1(NR_close, fd);
    }
    show("fsmount bad", sc3(MT_NR_fsmount, 77, 0, 0));
}

GEN(fspick) {
    show("fspick missing", sc3(MT_NR_fspick, -100, "/no/pick", 0));
    show("fspick cwd", sc3(MT_NR_fspick, -100, "", MT_FSPICK_CLOEXEC));
    show("fspick bad df", sc3(MT_NR_fspick, 77, "/fixture", 0));
}

GEN(mount_setattr) {
    static u8 attr[64];
    memset_(attr, 0, sizeof attr);
    show("mount_setattr", sc5(MT_NR_mount_setattr, -100, "/no/mnt", 0, (i64)attr, 0));
    show("mount_setattr bad", sc5(MT_NR_mount_setattr, 77, "/fixture", 0, (i64)attr, 0));
}

GEN(statmount) {
    static u8 buf[256];
    memset_(buf, 0, sizeof buf);
    show("statmount", sc4(MT_NR_statmount, -100, "/no/mnt", (i64)buf, 0));
    show("statmount bad", sc4(MT_NR_statmount, 77, "/fixture", (i64)buf, 0));
}

GEN(listmount) {
    static u8 buf[256];
    memset_(buf, 0, sizeof buf);
    show("listmount", sc4(MT_NR_listmount, 0, (i64)buf, 256, 0));
    show("listmount bad", sc4(MT_NR_listmount, 999999, (i64)buf, 256, 0));
}

GEN(swapon) {
    show("swapon", sc2(MT_NR_swapon, "/no/swap", 0));
    show("swapon bad", sc2(MT_NR_swapon, 0, 0));
}

GEN(swapoff) {
    show("swapoff", sc1(MT_NR_swapoff, "/no/swap"));
    show("swapoff bad", sc1(MT_NR_swapoff, 0));
}

GEN(quotactl) {
    show("quotactl", sc4(MT_NR_quotactl, 0, "/no/mnt", 0, 0));
    show("quotactl bad", sc4(MT_NR_quotactl, 99, "/fixture", 0, 0));
}

GEN(quotactl_fd) {
    show("quotactl_fd", sc3(MT_NR_quotactl_fd, 77, 0, 0));
    show("quotactl_fd bad", sc3(MT_NR_quotactl_fd, -1, 0, 0));
}