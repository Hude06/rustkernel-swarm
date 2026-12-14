/* Syscalls Linux 6.12 does not implement: create_module, get_kernel_syms, query_module,
 * nfsservctl, getpmsg, putpmsg, afs_syscall, tuxcall, security, vserver, uselib,
 * lookup_dcookie, epoll_ctl_old, epoll_wait_old, _sysctl (174, 177, 178, 180, 181, 182,
 * 183, 184, 185, 236, 134, 212, 214, 215, 156).
 *
 * Each returns ENOSYS on Linux 6.12; the generator prints the errno so rustkernel must
 * return ENOSYS too.  The fixture tree (/fixture, /scratch, /tmp) is not touched. */
#define NI_NR_create_module 174
#define NI_NR_get_kernel_syms 177
#define NI_NR_query_module 178
#define NI_NR_nfsservctl 180
#define NI_NR_getpmsg 181
#define NI_NR_putpmsg 182
#define NI_NR_afs_syscall 183
#define NI_NR_tuxcall 184
#define NI_NR_security 185
#define NI_NR_vserver 236
#define NI_NR_uselib 134
#define NI_NR_lookup_dcookie 212
#define NI_NR_epoll_ctl_old 214
#define NI_NR_epoll_wait_old 215
#define NI_NR_sysctl 156

GEN(create_module) { show("create_module", sc3(NI_NR_create_module, 0, 0, 0)); }
GEN(get_kernel_syms) { show("get_kernel_syms", sc1(NI_NR_get_kernel_syms, 0)); }
GEN(query_module) { show("query_module", sc5(NI_NR_query_module, 0, 0, 0, 0, 0)); }
GEN(nfsservctl) { show("nfsservctl", sc3(NI_NR_nfsservctl, 0, 0, 0)); }
GEN(getpmsg) { show("getpmsg", sc5(NI_NR_getpmsg, 0, 0, 0, 0, 0)); }
GEN(putpmsg) { show("putpmsg", sc5(NI_NR_putpmsg, 0, 0, 0, 0, 0)); }
GEN(afs_syscall) { show("afs_syscall", sc3(NI_NR_afs_syscall, 0, 0, 0)); }
GEN(tuxcall) { show("tuxcall", sc3(NI_NR_tuxcall, 0, 0, 0)); }
GEN(security) { show("security", sc5(NI_NR_security, 0, 0, 0, 0, 0)); }
GEN(vserver) { show("vserver", sc3(NI_NR_vserver, 0, 0, 0)); }
GEN(uselib) { show("uselib", sc1(NI_NR_uselib, 0)); }
GEN(lookup_dcookie) { show("lookup_dcookie", sc3(NI_NR_lookup_dcookie, 0, 0, 0)); }
GEN(epoll_ctl_old) { show("epoll_ctl_old", sc4(NI_NR_epoll_ctl_old, 0, 0, 0, 0)); }
GEN(epoll_wait_old) { show("epoll_wait_old", sc5(NI_NR_epoll_wait_old, 0, 0, 0, 0, 0)); }
GEN(_sysctl) { show("_sysctl", sc3(NI_NR_sysctl, 0, 0, 0)); }