#define _GNU_SOURCE
#include <linux/landlock.h>
#include <fcntl.h>
#include <sys/syscall.h>
#include <sys/socket.h>
#include <linux/netlink.h>
#include <unistd.h>
#include <errno.h>
#include <seccomp.h>

// The viewer can read fonts, libraries and system codecs. No home or
// application data paths, no writable directory or executable is granted.
static int restrict_viewer(void) {
    if (syscall(SYS_landlock_create_ruleset, NULL, 0, LANDLOCK_CREATE_RULESET_VERSION) < 8)
        return -1;
    struct landlock_ruleset_attr rules = {.handled_access_fs = (LANDLOCK_ACCESS_FS_TRUNCATE << 1) - 1};
    int fd = syscall(SYS_landlock_create_ruleset, &rules, sizeof rules, 0);
    if (fd < 0)
        return -1;
    const char *paths[] = {"/usr", "/etc", "/dev/urandom", "/dev/null", NULL};
    int result = -1;
    for (int i = 0; paths[i]; i++) {
        struct landlock_path_beneath_attr a = {
            .allowed_access = LANDLOCK_ACCESS_FS_READ_FILE | (i < 2 ? LANDLOCK_ACCESS_FS_READ_DIR : 0),
            .parent_fd = open(paths[i], O_PATH | O_CLOEXEC)};
        if (a.parent_fd < 0)
            goto end;
        int ret = syscall(SYS_landlock_add_rule, fd, LANDLOCK_RULE_PATH_BENEATH, &a, 0);
        close(a.parent_fd);
        if (ret < 0)
            goto end;
    }
    // GTK may already have helper threads. Apply the same restrictions
    // before processing any bytes supplied by the engine (Linux 7.0).
#ifndef LANDLOCK_RESTRICT_SELF_TSYNC
#define LANDLOCK_RESTRICT_SELF_TSYNC (1U << 3)
#endif
    result = syscall(SYS_landlock_restrict_self, fd, LANDLOCK_RESTRICT_SELF_TSYNC);
end:
    close(fd);
    return result;
}
// Set before the UI starts. All GTK and WebKit descendants inherit this filter.
static int add_network_rules(scmp_filter_ctx ctx, int desktop) {
    unsigned deny = SCMP_ACT_ERRNO(EPERM);
    if (desktop) {
        // WebKit's bubblewrap needs NETLINK_ROUTE for its own loopback setup.
        if (seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1, SCMP_A0(SCMP_CMP_LT, AF_UNIX)) < 0 ||
            seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1, SCMP_A0(SCMP_CMP_GT, AF_NETLINK)) < 0 ||
            seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 2, SCMP_A0(SCMP_CMP_EQ, AF_NETLINK),
                             SCMP_A2(SCMP_CMP_NE, NETLINK_ROUTE)) < 0)
            return -1;
        for (int domain = AF_UNIX + 1; domain < AF_NETLINK; domain++) {
            if (seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1, SCMP_A0(SCMP_CMP_EQ, domain)) < 0)
                return -1;
        }
    } else if (seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1, SCMP_A0(SCMP_CMP_NE, AF_UNIX)) < 0) {
        return -1;
    }
    if (seccomp_rule_add(ctx, deny, SCMP_SYS(socketpair), 1, SCMP_A0(SCMP_CMP_NE, AF_UNIX)) < 0)
        return -1;
    const int blocked[] = {SCMP_SYS(io_uring_setup), SCMP_SYS(io_uring_enter),
                           SCMP_SYS(io_uring_register), SCMP_SYS(pidfd_getfd)};
    for (unsigned i = 0; i < sizeof blocked / sizeof *blocked; i++)
        if (seccomp_rule_add(ctx, deny, blocked[i], 0) < 0)
            return -1;
    return 0;
}

enum role { DESKTOP, ENGINE, VIEWER };
static int install(enum role role) {
    if (role == VIEWER && restrict_viewer() != 0)
        return -1;
    scmp_filter_ctx ctx = seccomp_init(SCMP_ACT_ALLOW);
    if (!ctx)
        return -1;
    int result = -1;
    unsigned deny = SCMP_ACT_ERRNO(EPERM);
    if (add_network_rules(ctx, role == DESKTOP) != 0 ||
        seccomp_attr_set(ctx, SCMP_FLTATR_CTL_TSYNC, 1) < 0)
        goto done;
    if (role != DESKTOP) {
        const int blocked[] = {
            SCMP_SYS(ptrace), SCMP_SYS(process_vm_readv), SCMP_SYS(process_vm_writev), SCMP_SYS(mount),
            SCMP_SYS(bpf),    SCMP_SYS(kexec_load),       SCMP_SYS(open_by_handle_at)};
        for (unsigned i = 0; i < sizeof blocked / sizeof *blocked; i++)
            if (seccomp_rule_add(ctx, deny, blocked[i], 0) < 0)
                goto done;
    }
    if (role == VIEWER && (seccomp_rule_add(ctx, deny, SCMP_SYS(execve), 0) < 0 ||
                           seccomp_rule_add(ctx, deny, SCMP_SYS(execveat), 0) < 0))
        goto done;
    result = seccomp_load(ctx);
done:
    seccomp_release(ctx);
    return result;
}
int gcd_restrict_desktop(void) { return install(DESKTOP); }
int gcd_restrict_engine(void) { return install(ENGINE); }
int gcd_restrict_viewer(void) { return install(VIEWER); }
