// Optional, explicitly confirmed group enrollment. No argument originates in WebKit.
#include <gio/gio.h>
#include <grp.h>
#include <pwd.h>
#include <sys/stat.h>
#include <unistd.h>

#include "contract.h"
static gboolean waiting;
int gcd_authorizing(void) { return waiting; }
// Called only after the actual read/write open failed. The account database
// and this process's inherited groups can disagree until the next login.
// Shared with the permission-denied branch in src/device.rs.
enum Access { UNSUPPORTED = 0, ENROLLABLE = 1, LOGIN_REQUIRED = 2, GROUP_ACTIVE = 3 };
static enum Access access_for_user(char **account) {
    struct stat s;
    if (lstat("/dev/tpmrm0", &s) != 0 || !S_ISCHR(s.st_mode) || (s.st_mode & 0060) != 0060)
        return UNSUPPORTED;
    g_autofree char *buffer = g_malloc(65536);
    struct group group, *gr = NULL;
    if (getgrnam_r("tss", &group, buffer, 65536, &gr) || !gr || s.st_gid != group.gr_gid)
        return UNSUPPORTED;
    const gid_t gid = s.st_gid;
    if (getegid() == gid)
        return GROUP_ACTIVE;
    int count = getgroups(0, NULL);
    if (count < 0)
        return UNSUPPORTED;
    count = MAX(16, count);
    g_autofree gid_t *groups = g_new(gid_t, count);
    int actual = getgroups(count, groups);
    if (actual < 0)
        return UNSUPPORTED;
    for (int i = 0; i < actual; i++) {
        if (groups[i] == gid)
            return GROUP_ACTIVE;
    }
    struct passwd user, *pw = NULL;
    if (getpwuid_r(getuid(), &user, buffer, 65536, &pw) || !pw || !pw->pw_name || !pw->pw_name[0] ||
        pw->pw_name[0] == '-')
        return UNSUPPORTED;
    actual = getgrouplist(pw->pw_name, pw->pw_gid, groups, &count);
    if (actual < 0) {
        if (count <= 0 || count > 65536)
            return UNSUPPORTED;
        groups = g_renew(gid_t, groups, count);
        actual = getgrouplist(pw->pw_name, pw->pw_gid, groups, &count);
        if (actual < 0)
            return UNSUPPORTED;
    }
    for (int i = 0; i < actual; i++) {
        if (groups[i] == gid)
            return LOGIN_REQUIRED;
    }
    if (!g_file_test("/usr/bin/systemd-run", G_FILE_TEST_IS_EXECUTABLE) ||
        !g_file_test("/usr/bin/pkexec", G_FILE_TEST_IS_EXECUTABLE) ||
        !g_file_test("/usr/sbin/adduser", G_FILE_TEST_IS_EXECUTABLE))
        return UNSUPPORTED;
    if (account)
        *account = g_strdup(pw->pw_name);
    return ENROLLABLE;
}

int gcd_tpm_permissions(void) { return access_for_user(NULL); }

static void granted(GObject *source, GAsyncResult *response, gpointer data) {
    gboolean ok = g_subprocess_wait_check_finish(G_SUBPROCESS(source), response, NULL);
    waiting = FALSE;
    // A successful group change never implies the running engine can open the TPM.
    gcd_emit(ok ? "{\"kind\":\"tpmRequest\",\"step\":\"refresh\"}"
                : "{\"kind\":\"tpmRequest\",\"step\":\"failed\"}",
             -1, -1, 0);
    g_object_unref(source);
}

int gcd_request_tpm(void) {
    if (waiting)
        return 0;
    g_autofree char *user = NULL;
    if (access_for_user(&user) != ENROLLABLE)
        return 2;
    // The filtered desktop runs with no_new_privs. The user service manager
    // owns this separate, fixed polkit request, with no inherited application
    // descriptors, private data, shell, or user-supplied program arguments.
    GSubprocess *auth = g_subprocess_new(
        G_SUBPROCESS_FLAGS_STDOUT_SILENCE | G_SUBPROCESS_FLAGS_STDERR_SILENCE, NULL,
        "/usr/bin/systemd-run", "--user", "--quiet", "--collect", "--wait", "--expand-environment=no",
        "--", "/usr/bin/pkexec", "--disable-internal-agent", "/usr/sbin/adduser", user, "tss", NULL);
    if (!auth)
        return 0;
    waiting = TRUE;
    gcd_emit("{\"kind\":\"tpmRequest\",\"step\":\"pending\"}", -1, -1, 0);
    g_subprocess_wait_check_async(auth, NULL, granted, NULL);
    return 1;
}
