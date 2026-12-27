// Optional, explicitly confirmed group enrollment. No argument originates in WebKit.
#include <gio/gio.h>
#include <grp.h>
#include <pwd.h>
#include <sys/stat.h>
#include <unistd.h>
#include <string.h>

extern void gcd_emit(const char *, int, int, int);
static gboolean waiting;
int gcd_authorizing(void) { return waiting; }
static void granted(GObject *source, GAsyncResult *response, gpointer data) {
    gboolean ok = g_subprocess_wait_check_finish(G_SUBPROCESS(source), response, NULL);
    waiting = FALSE;
    gcd_emit(ok ? "{\"kind\":\"notice\",\"error\":false,\"message\":\"Accès accordé. Sauvegardez vos "
                  "clés temporaires, puis fermez et rouvrez votre session Linux.\"}"
                : "{\"kind\":\"notice\",\"error\":true,\"message\":\"Autorisation refusée, annulée ou "
                  "service "
                  "indisponible. Vérifiez systemd utilisateur et polkit.\"}",
             -1, -1, 0);
    g_object_unref(source);
}

int gcd_request_tpm(void) {
    if (waiting)
        return 0;
    struct stat s;
    if (lstat("/dev/tpmrm0", &s) != 0 || !S_ISCHR(s.st_mode))
        return 0;
    struct passwd *pw = getpwuid(getuid());
    if (!pw || !pw->pw_name || !pw->pw_name[0] || pw->pw_name[0] == '-')
        return 0;
    g_autofree char *user = g_strdup(pw->pw_name);
    struct group *group = getgrnam("tss");
    if (!group || s.st_gid != group->gr_gid || (s.st_mode & 0060) != 0060)
        return 0;
    for (char **name = group->gr_mem; name && *name; name++) {
        if (strcmp(*name, user) == 0)
            return 2;
    }
    // The filtered desktop runs with no_new_privs. The user service manager
    // owns this separate, fixed polkit request, with no inherited application
    // descriptors, private data, shell, or user-supplied program arguments.
    if (!g_file_test("/usr/bin/pkexec", G_FILE_TEST_IS_EXECUTABLE) ||
        !g_file_test("/usr/sbin/adduser", G_FILE_TEST_IS_EXECUTABLE))
        return 0;
    GSubprocess *auth = g_subprocess_new(
        G_SUBPROCESS_FLAGS_STDOUT_SILENCE | G_SUBPROCESS_FLAGS_STDERR_SILENCE, NULL,
        "/usr/bin/systemd-run", "--user", "--quiet", "--collect", "--wait", "--expand-environment=no",
        "--", "/usr/bin/pkexec", "--disable-internal-agent", "/usr/sbin/adduser", user, "tss", NULL);
    if (!auth)
        return 0;
    waiting = TRUE;
    g_subprocess_wait_check_async(auth, NULL, granted, NULL);
    return 1;
}
