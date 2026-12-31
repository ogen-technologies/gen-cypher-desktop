// Local factors only. Attributes and labels contain opaque identifiers, never file names.
#include <libsecret/secret.h>
#include <string.h>

static const SecretSchema schema = {
    .name = "com.ogen.GenCypherDesktop.LocalFactor",
    .flags = SECRET_SCHEMA_NONE,
    .attributes = {{"object", SECRET_SCHEMA_ATTRIBUTE_STRING}, {NULL, 0}}};
// Only look up or retire existing factors under the previous application ID.
static const SecretSchema legacy_schema = {
    .name = "com.ogen.Krypted.LocalFactor",
    .flags = SECRET_SCHEMA_NONE,
    .attributes = {{"object", SECRET_SCHEMA_ATTRIBUTE_STRING}, {NULL, 0}}};
static GMutex mutex;
static GCancellable *active;

void gcd_cancel_secret(void) {
    g_mutex_lock(&mutex);
    GCancellable *request = active ? g_object_ref(active) : NULL;
    g_mutex_unlock(&mutex);
    if (request) {
        g_cancellable_cancel(request);
        g_object_unref(request);
    }
}

// One engine worker makes requests serially. A lock request may cancel the current dialog.
int gcd_factor(const char *id, const char *new_value, char out[65]) {
    int ok = 0;
    GError *error = NULL;
    GCancellable *cancel = g_cancellable_new();
    g_mutex_lock(&mutex);
    active = cancel;
    g_mutex_unlock(&mutex);
    SecretCollection *collection = NULL;
    SecretService *service = secret_service_get_sync(SECRET_SERVICE_OPEN_SESSION, cancel, &error);
    if (!service)
        goto done;
    collection = secret_collection_for_alias_sync(service, SECRET_COLLECTION_DEFAULT,
                                                  SECRET_COLLECTION_NONE, cancel, &error);
    if (!collection)
        goto done;
    const char *path = g_dbus_proxy_get_object_path(G_DBUS_PROXY(collection));
    if (!path || g_str_has_suffix(path, "/session"))
        goto done;
    if (!out) {
        // The exact "profile-" or "ring-" object may predate the rename.
        // Always scope both operations to the same provider-specific ID.
        gboolean current = secret_password_clear_sync(&schema, cancel, &error, "object", id, NULL);
        if (!error) {
            gboolean legacy =
                secret_password_clear_sync(&legacy_schema, cancel, &error, "object", id, NULL);
            ok = !error && (current || legacy);
        }
        goto done;
    }
    char *value = secret_password_lookup_nonpageable_sync(&schema, cancel, &error, "object", id, NULL);
    if (!value && !error)
        value =
            secret_password_lookup_nonpageable_sync(&legacy_schema, cancel, &error, "object", id, NULL);
    if (new_value && !value && !error) {
        // Never rotate or recreate a factor at unlock time. Verify enrollment by reading it back.
        if (!secret_password_store_sync(&schema, path, "Gen-Cypher Desktop · protection locale",
                                        new_value, cancel, &error, "object", id, NULL))
            goto done;
        value = secret_password_lookup_nonpageable_sync(&schema, cancel, &error, "object", id, NULL);
    } else if (new_value) {
        if (value)
            secret_password_free(value);
        goto done;
    }
    if (value) {
        if (!error && strlen(value) == 64 && (!new_value || !strcmp(new_value, value))) {
            memcpy(out, value, 64);
            ok = 1;
        }
        secret_password_free(value);
    }
done:
    g_mutex_lock(&mutex);
    active = NULL;
    g_mutex_unlock(&mutex);
    g_object_unref(cancel);
    g_clear_object(&collection);
    g_clear_object(&service);
    g_clear_error(&error);
    return ok;
}
