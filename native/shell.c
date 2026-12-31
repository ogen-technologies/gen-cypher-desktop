#include <gtk/gtk.h>
#include <glib-unix.h>
#include <signal.h>
#include "header.h"
#include <webkit/webkit.h>
#include <string.h>
#include <time.h>

#include "contract.h"
static GtkWindow *window;
static WebKitWebView *view;
static GMainLoop *app_loop;
static gint64 last_input;
static gboolean suspended;
static uint64_t session_deadline;
static gboolean locked = TRUE, pending_lock = FALSE, nested = FALSE;
static GMainLoop *dialog_loop;
static gboolean closing;
static int lock_cause;
int gcd_lock_cause(void) { return lock_cause; }

static gint64 elapsed_time(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_BOOTTIME, &t) != 0)
        return g_get_monotonic_time();
    return t.tv_sec * G_USEC_PER_SEC + t.tv_nsec / 1000;
}
static void reset_idle(void) { last_input = elapsed_time(); }
uint64_t gcd_last_input(void) { return last_input / G_USEC_PER_SEC; }
// Forward at most one timestamp per second, only from actual input. Opening
// or closing a modal and processing background events never extend access.
static void user_input(void) {
    uint64_t prior = gcd_last_input();
    reset_idle();
    if (!locked && gcd_last_input() > prior)
        gcd_activity(gcd_last_input());
}
void gcd_session(int paused, uint64_t deadline) {
    suspended = paused;
    session_deadline = deadline;
}
int gcd_pending_lock(void) { return pending_lock || closing; }
static void lock_now(void) {
    if (nested || dialog_loop) {
        pending_lock = TRUE;
        if (dialog_loop)
            g_main_loop_quit(dialog_loop);
        return;
    }
    gcd_session(FALSE, 0);
    reset_idle();
    gcd_request("{\"op\":\"lock\"}", NULL);
    lock_cause = 0;
    locked = TRUE;
}
static void request(const char *msg, const char **paths) {
    if (nested)
        return;
    nested = TRUE;
    gcd_request(msg, paths);
    nested = FALSE;
    if (pending_lock) {
        pending_lock = FALSE;
        lock_now();
    }
}
static gboolean close_window(GtkWindow *w, gpointer unused) {
    if (closing)
        return TRUE;
    closing = TRUE;
    lock_now();
    g_main_loop_quit(app_loop);
    return TRUE;
}
// GLib dispatches this on the GTK thread, never inside a signal handler.
static gboolean request_shutdown(gpointer unused) {
    close_window(window, NULL);
    return G_SOURCE_CONTINUE;
}
static gboolean engine_disconnected(gint fd, GIOCondition condition, gpointer source_id) {
    *(guint *)source_id = 0;
    // Regular polling is suspended in a modal loop. Cancel any native
    // prompt now so it can clear its fields and return to the fatal state.
    if (dialog_loop && !closing)
        lock_now();
    return G_SOURCE_REMOVE;
}
// Keep the idle watchdog independent of nested GTK loops opened from a Rust poll.
static gboolean idle_guard(gpointer p) {
    gint64 current = elapsed_time();
    if (session_deadline && (uint64_t)(current / G_USEC_PER_SEC) >= session_deadline) {
        lock_cause = GCD_LOCK_EXPIRED;
        lock_now();
    } else if ((!locked || dialog_loop) && current - last_input >= GCD_IDLE_SECONDS * G_USEC_PER_SEC) {
        // Never delay revocation on a file chooser, a confirmation or a
        // password dialog. A separate viewer can be closed before parking.
        if (nested || dialog_loop || current - last_input >= GCD_FULL_IDLE_SECONDS * G_USEC_PER_SEC) {
            if (!lock_cause)
                lock_cause = nested || dialog_loop ? GCD_LOCK_DIALOG : GCD_LOCK_EXPIRED;
            lock_now();
        } else {
            gcd_idle();
        }
    }
    return G_SOURCE_CONTINUE;
}
static gboolean tick(gpointer p) {
    if (nested || closing)
        return G_SOURCE_CONTINUE;
    nested = TRUE;
    gcd_tick();
    nested = FALSE;
    if (pending_lock) {
        pending_lock = FALSE;
        lock_now();
    }
    return G_SOURCE_CONTINUE;
}
static gboolean activity(GtkEventControllerLegacy *c, GdkEvent *e, gpointer data) {
    GdkEventType t = gdk_event_get_event_type(e);
    if (t == GDK_KEY_PRESS || t == GDK_BUTTON_PRESS || t == GDK_SCROLL || t == GDK_TOUCH_BEGIN)
        user_input();
    return FALSE;
}
void gcd_emit(const char *message, int lock_state, int busy, int active) {
    if (closing || pending_lock || !view)
        return;
    if (lock_state >= 0) {
        if (locked)
            reset_idle();
        locked = lock_state;
    }
    if (busy >= 0)
        gcd_header_state(locked, busy, suspended);
    if (active)
        user_input();
    GVariantDict dict;
    g_variant_dict_init(&dict, NULL);
    g_variant_dict_insert(&dict, "payload", "s", message);
    GVariant *args = g_variant_ref_sink(g_variant_dict_end(&dict));
    webkit_web_view_call_async_javascript_function(
        view, "window.genCypherDesktopReceive(JSON.parse(payload))", -1, args, NULL, NULL, NULL,
        NULL, NULL);
    g_variant_unref(args);
}
static void navigate(int tab) {
    if (closing || nested || suspended || tab < 0 || tab > 3)
        return;
    const char *scripts[] = {
        "window.genCypherDesktopNavigate?.(0)", "window.genCypherDesktopNavigate?.(1)",
        "window.genCypherDesktopNavigate?.(2)", "window.genCypherDesktopNavigate?.(3)"};
    webkit_web_view_evaluate_javascript(view, scripts[tab], -1, NULL, NULL, NULL, NULL, NULL);
    gtk_widget_grab_focus(GTK_WIDGET(view));
}
static void navigation(WebKitUserContentManager *m, JSCValue *v, gpointer unused) {
    if (!jsc_value_is_number(v))
        return;
    int index = jsc_value_to_int32(v);
    if (index >= 0 && index <= 2)
        gcd_header_tab(index);
}
static gboolean shortcut(GtkEventControllerKey *keys, guint key, guint code, GdkModifierType mod,
                         gpointer unused) {
    if (!(mod & GDK_CONTROL_MASK))
        return FALSE;
    if (gdk_keyval_to_lower(key) == GDK_KEY_l) {
        lock_now();
        return TRUE;
    }
    if (key == GDK_KEY_0 || key == GDK_KEY_KP_0) {
        webkit_web_view_set_zoom_level(view, 1.0);
        return TRUE;
    }
    gboolean plus = key == GDK_KEY_plus || key == GDK_KEY_equal || key == GDK_KEY_KP_Add;
    if (plus || key == GDK_KEY_minus || key == GDK_KEY_KP_Subtract) {
        double zoom = webkit_web_view_get_zoom_level(view) + (plus ? 0.1 : -0.1);
        webkit_web_view_set_zoom_level(view, CLAMP(zoom, 0.8, 2.0));
        return TRUE;
    }
    if (key >= GDK_KEY_1 && key <= GDK_KEY_4) {
        navigate(key - GDK_KEY_1);
        return TRUE;
    }
    if (gdk_keyval_to_lower(key) == GDK_KEY_q) {
        gtk_window_close(window);
        return TRUE;
    }
    return FALSE;
}
static gboolean dialog_shortcut(GtkEventControllerKey *keys, guint key, guint code,
                                GdkModifierType mod, gpointer data) {
    if ((mod & GDK_CONTROL_MASK) && gdk_keyval_to_lower(key) == GDK_KEY_l) {
        lock_now();
        return TRUE;
    }
    if (key == GDK_KEY_Escape && gtk_widget_has_css_class(GTK_WIDGET(data), "secure")) {
        gtk_window_close(GTK_WINDOW(data));
        return TRUE;
    }
    return FALSE;
}
void gcd_dialog_lock_shortcut(GtkWindow *dialog) {
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(dialog_shortcut), dialog);
    gtk_widget_add_controller(GTK_WIDGET(dialog), keys);
    GtkEventController *events = gtk_event_controller_legacy_new();
    gtk_event_controller_set_propagation_phase(events, GTK_PHASE_CAPTURE);
    g_signal_connect(events, "event", G_CALLBACK(activity), NULL);
    gtk_widget_add_controller(GTK_WIDGET(dialog), events);
}
extern int gcd_pattern_dialog(GtkWindow *, GMainLoop *, int, const char *, unsigned char *);
int gcd_pattern(int purpose, const char *label, unsigned char *page) {
    if (pending_lock || purpose < GCD_PATTERN_OPEN || purpose > GCD_PATTERN_RESTORE_LOCAL)
        return 0;
    dialog_loop = g_main_loop_new(NULL, FALSE);
    int accepted = gcd_pattern_dialog(window, dialog_loop, purpose, label, page);
    g_main_loop_unref(dialog_loop);
    dialog_loop = NULL;
    return pending_lock ? 0 : accepted;
}
static gboolean dispatch_message(gpointer payload) {
    if (!closing)
        request(payload, NULL);
    return G_SOURCE_REMOVE;
}
static void web_message(WebKitUserContentManager *m, JSCValue *v, gpointer unused) {
    if (!jsc_value_is_string(v) || closing || nested)
        return;
    char *s = jsc_value_to_string(v);
    // Let WebKit release its script callback before entering a native dialog.
    if (s && strlen(s) <= GCD_INTENT_MAX)
        g_idle_add_full(G_PRIORITY_DEFAULT, dispatch_message, s, g_free);
    else
        g_free(s);
}
static gboolean drop_files(GtkDropTarget *t, const GValue *value, double x, double y,
                           gpointer data) {
    GdkFileList *files = g_value_get_boxed(value);
    if (!files)
        return FALSE;
    GPtrArray *paths = g_ptr_array_new_with_free_func(g_free);
    for (GSList *i = gdk_file_list_get_files(files); i; i = i->next) {
        char *path = g_file_get_path(i->data);
        if (path)
            g_ptr_array_add(paths, path);
    }
    g_ptr_array_add(paths, NULL);
    request("{\"op\":\"add\"}", (const char **)paths->pdata);
    g_ptr_array_free(paths, TRUE);
    return TRUE;
}

typedef struct {
    GtkWidget *first, *second, *error, *code_entry, *submit;
    const char *code;
    int ok;
    unsigned char *buf;
} Prompt;
static void cancel_dialog(GtkWidget *widget, gpointer p) { g_main_loop_quit(dialog_loop); }
static void backup_first(GtkWidget *widget, gpointer data) {
    ((Prompt *)data)->ok = 2;
    g_main_loop_quit(dialog_loop);
}
static gboolean dialog_close(GtkWindow *w, gpointer p) {
    cancel_dialog(NULL, NULL);
    return TRUE;
}
static void invalid_entry(Prompt *p, GtkWidget *entry, const char *message) {
    gtk_label_set_text(GTK_LABEL(p->error), message);
    gtk_widget_set_visible(p->error, TRUE);
    gtk_widget_grab_focus(entry);
}
static void clear_error(GtkEditable *entry, GtkWidget *error) {
    gtk_widget_set_visible(error, FALSE);
}
static void next_field(GtkPasswordEntry *entry, GtkWidget *next) {
    gtk_widget_grab_focus(next);
}
// This is an explicit confirmation of the public ID, never a password.
static gboolean matches_code(const Prompt *p) {
    const char *typed = gtk_editable_get_text(GTK_EDITABLE(p->code_entry));
    const char *expected = p->code;
    if (strlen(typed) > GCD_PASSWORD_MAX)
        return FALSE;
    for (; *typed; ++typed) {
        if (*typed == ' ')
            continue;
        if (!*expected || g_ascii_toupper(*typed) != *expected++)
            return FALSE;
    }
    return !*expected;
}
static void check_code(GtkEditable *entry, gpointer data) {
    Prompt *p = data;
    gtk_widget_set_sensitive(p->submit, matches_code(p));
}
static void confirm(GtkWidget *w, gpointer data) {
    Prompt *p = data;
    if (p->code_entry) {
        if (!matches_code(p) || gcd_pending_lock())
            return;
        const char *input = gtk_editable_get_text(GTK_EDITABLE(p->code_entry));
        memcpy(p->buf, input, strlen(input));
    }
    if (p->first) {
        const char *s = gtk_editable_get_text(GTK_EDITABLE(p->first));
        size_t n = strlen(s);
        if (n == 0 || n > GCD_PASSWORD_MAX || g_utf8_strlen(s, -1) < 12) {
            invalid_entry(p, p->first, "12 caractères minimum et 1 024 octets maximum.");
            return;
        }
        if (p->second && strcmp(s, gtk_editable_get_text(GTK_EDITABLE(p->second))) != 0) {
            invalid_entry(p, p->second, "Les deux mots de passe doivent être identiques.");
            return;
        }
        memcpy(p->buf, s, n);
    }
    p->ok = 1;
    g_main_loop_quit(dialog_loop);
}
static GtkWidget *phrase(GtkWidget *box, const char *label) {
    GtkWidget *field = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    GtkWidget *caption = gtk_label_new(label);
    gtk_widget_add_css_class(caption, "field-label");
    gtk_label_set_xalign(GTK_LABEL(caption), 0);
    gtk_box_append(GTK_BOX(field), caption);
    GtkWidget *p = gtk_password_entry_new();
    gtk_accessible_update_property(GTK_ACCESSIBLE(p), GTK_ACCESSIBLE_PROPERTY_LABEL, label, -1);
    gtk_box_append(GTK_BOX(field), p);
    gtk_box_append(GTK_BOX(box), field);
    return p;
}
static GtkWidget *wrapped(const char *text, const char *style) {
    GtkWidget *label = gtk_label_new(text);
    gtk_label_set_wrap(GTK_LABEL(label), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(label), PANGO_WRAP_WORD_CHAR);
    gtk_label_set_max_width_chars(GTK_LABEL(label), 56);
    gtk_label_set_xalign(GTK_LABEL(label), 0);
    gtk_widget_add_css_class(label, style);
    return label;
}
// Keep the warning and the decision outside the scrolling region. Rust supplies
// the complete plain text. File and key names never become markup.
static void prompt_details(GtkBox *column, int kind, const char *detail, int height) {
    gboolean replace = kind == GCD_PROMPT_REPLACE;
    gboolean removal = kind == GCD_PROMPT_REMOVE_PROFILES;
    gboolean ring = kind == GCD_PROMPT_REMOVE_RING;
    gboolean scrollable = replace || removal || ring || kind == GCD_PROMPT_DELETE ||
                          kind == GCD_PROMPT_DELETE_COVERED;
    const char *separator = strstr(detail, "\n\n");
    if (separator) {
        g_autofree char *context = g_strndup(detail, separator - detail);
        gtk_box_append(column, wrapped(context, (replace || removal || ring) ? "caution" : "identity"));
        detail = separator + 2;
    }
    GtkWidget *description = wrapped(detail, replace ? "replacement-list" : "explanation");
    if (!scrollable) {
        gtk_box_append(column, description);
        return;
    }
    GtkWidget *scroll = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scroll), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    gtk_scrolled_window_set_max_content_height(GTK_SCROLLED_WINDOW(scroll),
                                               CLAMP(height - (ring ? 450 : 360), ring ? 78 : 116, 296));
    gtk_scrolled_window_set_propagate_natural_height(GTK_SCROLLED_WINDOW(scroll), TRUE);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scroll), description);
    gtk_accessible_update_property(GTK_ACCESSIBLE(scroll), GTK_ACCESSIBLE_PROPERTY_LABEL,
                                   removal ? "Codes des profils à supprimer"
                                           : replace ? "Fichiers et clés obligatoires" : "Conséquences", -1);
    gtk_box_append(column, scroll);
}
int gcd_prompt(const char *title, const char *detail, int kind, unsigned char *buf, const char *code) {
    gboolean ring = kind == GCD_PROMPT_REMOVE_RING;
    if (ring != (code != NULL) || (ring && strlen(code) != 12 && strlen(code) != 32))
        return 0;
    gboolean delete_key = kind == GCD_PROMPT_DELETE || kind == GCD_PROMPT_DELETE_COVERED;
    gboolean replace = delete_key || kind == GCD_PROMPT_REPLACE || ring;
    gboolean update = kind == GCD_PROMPT_UPDATE_BUNDLE;
    gboolean password = kind == GCD_PROMPT_UNLOCK || kind == GCD_PROMPT_NEW || update;
    GtkWindow *dialog = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(dialog, title);
    gtk_window_set_transient_for(dialog, window);
    gtk_window_set_modal(dialog, TRUE);
    int parent_height = gtk_widget_get_height(GTK_WIDGET(window));
    gboolean compact = parent_height < 620;
    int available = MAX(340, gtk_widget_get_width(GTK_WIDGET(window)) - 40);
    gtk_window_set_default_size(dialog, MIN(replace ? 580 : 460, available), -1);
    gtk_window_set_resizable(dialog, FALSE);
    gcd_titlebar(dialog, "Gen-Cypher Desktop");
    gcd_dialog_lock_shortcut(dialog);
    gtk_widget_add_css_class(GTK_WIDGET(dialog), "secure");
    GtkWidget *column = gtk_box_new(GTK_ORIENTATION_VERTICAL, compact ? 10 : 16);
    gtk_widget_add_css_class(column, "dialog-body");
    gtk_widget_set_margin_top(column, compact ? 14 : 22);
    gtk_widget_set_margin_bottom(column, compact ? 14 : 22);
    gtk_widget_set_margin_start(column, 24);
    gtk_widget_set_margin_end(column, 24);
    gtk_window_set_child(dialog, column);
    gtk_box_append(GTK_BOX(column), wrapped(title, "title-2"));
    prompt_details(GTK_BOX(column), kind, detail, parent_height);
    Prompt p = {.buf = buf, .code = code};
    if (ring) {
        GString *grouped = g_string_new(NULL);
        for (size_t i = 0; code[i]; i++) {
            if (i && i % 4 == 0)
                g_string_append_c(grouped, ' ');
            g_string_append_c(grouped, code[i]);
        }
        GtkWidget *field = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
        gtk_box_append(GTK_BOX(field), wrapped("Recopiez le code public du trousseau", "field-label"));
        GtkWidget *identity = wrapped(grouped->str, "profile-code");
        gtk_widget_add_css_class(identity, "monospace");
        gtk_box_append(GTK_BOX(field), identity);
        g_string_free(grouped, TRUE);
        p.code_entry = gtk_entry_new();
        gtk_entry_set_input_hints(GTK_ENTRY(p.code_entry), GTK_INPUT_HINT_NO_SPELLCHECK);
        gtk_entry_set_placeholder_text(GTK_ENTRY(p.code_entry), "Code public, avec ou sans espaces");
        gtk_accessible_update_property(GTK_ACCESSIBLE(p.code_entry), GTK_ACCESSIBLE_PROPERTY_LABEL,
                                       "Recopiez le code public du trousseau", -1);
        gtk_box_append(GTK_BOX(field), p.code_entry);
        gtk_box_append(GTK_BOX(column), field);
    }
    if (password)
        p.first = phrase(column, update ? "Mot de passe actuel de la sauvegarde"
                                         : kind == GCD_PROMPT_NEW ? "Mot de passe · 12 caractères minimum"
                                                        : "Mot de passe");
    if (kind == GCD_PROMPT_NEW) {
        p.second = phrase(column, "Confirmer le mot de passe");
        g_signal_connect_object(p.first, "activate", G_CALLBACK(next_field), p.second, 0);
    }
    if (password) {
        g_object_set(p.second ? p.second : p.first, "activates-default", TRUE, NULL);
        p.error = wrapped(NULL, "error");
        gtk_widget_set_visible(p.error, FALSE);
        gtk_box_append(GTK_BOX(column), p.error);
        g_signal_connect_object(p.first, "changed", G_CALLBACK(clear_error), p.error, 0);
        if (p.second)
            g_signal_connect_object(p.second, "changed", G_CALLBACK(clear_error), p.error, 0);
    }
    gboolean stack = kind == GCD_PROMPT_DELETE && available < 530;
    GtkWidget *row = gtk_box_new(stack ? GTK_ORIENTATION_VERTICAL : GTK_ORIENTATION_HORIZONTAL, 10);
    if (!stack)
        gtk_widget_set_halign(row, GTK_ALIGN_END);
    gtk_box_append(GTK_BOX(column), row);
    GtkWidget *back = gtk_button_new_with_label("Annuler");
    const char *text = update ? "Mettre à jour"
                       : ring ? "Supprimer le trousseau"
                       : kind == GCD_PROMPT_REMOVE_PROFILES ? "Supprimer"
                       : delete_key ? "Supprimer la clé"
                       : replace                 ? "Remplacer"
                       : password                ? "Continuer"
                                                 : "Confirmer";
    GtkWidget *ok = gtk_button_new_with_label(text);
    gtk_widget_add_css_class(ok, password ? "suggested-action" : "destructive-action");
    gtk_box_append(GTK_BOX(row), back);
    gtk_box_append(GTK_BOX(row), ok);
    GtkWidget *primary = password ? ok : back;
    if (kind == GCD_PROMPT_DELETE) {
        primary = gtk_button_new_with_label("Sauvegarder d’abord");
        gtk_widget_add_css_class(primary, "suggested-action");
        gtk_box_append(GTK_BOX(row), primary);
        g_signal_connect(primary, "clicked", G_CALLBACK(backup_first), &p);
    }
    if (ring) {
        p.submit = ok;
        gtk_widget_set_sensitive(ok, FALSE);
        g_signal_connect(p.code_entry, "changed", G_CALLBACK(check_code), &p);
    }
    gtk_window_set_default_widget(dialog, primary);
    gtk_window_set_focus(dialog, ring ? p.code_entry : password ? p.first : primary);
    g_signal_connect(ok, "clicked", G_CALLBACK(confirm), &p);
    g_signal_connect(back, "clicked", G_CALLBACK(cancel_dialog), NULL);
    g_signal_connect(dialog, "close-request", G_CALLBACK(dialog_close), NULL);
    dialog_loop = g_main_loop_new(NULL, FALSE);
    gtk_window_present(dialog);
    g_main_loop_run(dialog_loop);
    if (p.first)
        gtk_editable_set_text(GTK_EDITABLE(p.first), "");
    if (p.second)
        gtk_editable_set_text(GTK_EDITABLE(p.second), "");
    gtk_window_destroy(dialog);
    g_main_loop_unref(dialog_loop);
    dialog_loop = NULL;
    return pending_lock ? 0 : p.ok;
}

// Use GTK4's in-process chooser to keep modal lifetime and cancellation in
// the same GTK loop, even when the desktop portal is inaccessible.
G_GNUC_BEGIN_IGNORE_DEPRECATIONS
static void picked(GtkDialog *dialog, gint response, gpointer data) {
    if (response == GTK_RESPONSE_ACCEPT && !pending_lock) {
        GPtrArray *paths = data;
        GListModel *files = gtk_file_chooser_get_files(GTK_FILE_CHOOSER(dialog));
        if (files) {
            for (guint i = 0; i < g_list_model_get_n_items(files); i++) {
                GFile *f = g_list_model_get_item(files, i);
                char *s = g_file_get_path(f);
                if (s)
                    g_ptr_array_add(paths, s);
                g_object_unref(f);
            }
            g_object_unref(files);
        }
    }
    g_main_loop_quit(dialog_loop);
}
static void backup_filters(GtkFileChooser *chooser, gboolean profile) {
    g_autoptr(GtkFileFilter) backup = gtk_file_filter_new();
    gtk_file_filter_set_name(backup, profile ? "Profils (.kprofile)"
                                             : "Clés et trousseaux (.kkey, .kring)");
    if (profile)
        gtk_file_filter_add_suffix(backup, "kprofile");
    else {
        gtk_file_filter_add_suffix(backup, "kkey");
        gtk_file_filter_add_suffix(backup, "kring");
    }
    gtk_file_chooser_add_filter(chooser, backup);
    gtk_file_chooser_set_filter(chooser, backup);
    g_autoptr(GtkFileFilter) all = gtk_file_filter_new();
    gtk_file_filter_set_name(all, "Tous les fichiers");
    gtk_file_filter_add_pattern(all, "*");
    gtk_file_chooser_add_filter(chooser, all);
}
static void present_chooser(GtkDialog *dialog) {
    // GTK can place these buttons in a header bar or below the file list.
    GtkWidget *accept = gtk_dialog_get_widget_for_response(dialog, GTK_RESPONSE_ACCEPT);
    GtkWidget *cancel = gtk_dialog_get_widget_for_response(dialog, GTK_RESPONSE_CANCEL);
    gtk_widget_add_css_class(accept, "chooser-action");
    gtk_widget_add_css_class(accept, "suggested-action");
    gtk_widget_add_css_class(cancel, "chooser-action");
    GtkWindow *chooser = GTK_WINDOW(dialog);
    gtk_window_present(chooser);
    // The chooser restores its own geometry when first shown. Constrain that
    // initial request, before painting, without restricting manual resizing.
    int width, height;
    gtk_window_get_default_size(chooser, &width, &height);
    int max_width = CLAMP(gtk_widget_get_width(GTK_WIDGET(window)) - 72, 580, 954);
    int max_height = CLAMP(gtk_widget_get_height(GTK_WIDGET(window)) - 86, 360, 668);
    gtk_window_set_default_size(chooser, CLAMP(width, MIN(max_width, 760), max_width),
                                CLAMP(height, MIN(max_height, 460), max_height));
}
char **gcd_pick(int kind, const char *filename) {
    static const struct {
        const char *title, *accept;
        GtkFileChooserAction action;
    } choices[] = {
        [GCD_PICK_ADD] = {"Ajouter des fichiers", "Ajouter", GTK_FILE_CHOOSER_ACTION_OPEN},
        [GCD_PICK_IMPORT] = {"Importer des clés", "Importer", GTK_FILE_CHOOSER_ACTION_OPEN},
        [GCD_PICK_COPY] = {"Dossier des copies chiffrées", "Créer les copies",
                           GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER},
        [GCD_PICK_EXPORT] = {"Exporter les clés", "Exporter", GTK_FILE_CHOOSER_ACTION_SAVE},
        [GCD_PICK_LINK] = {"Relier le fichier", "Relier", GTK_FILE_CHOOSER_ACTION_OPEN},
        [GCD_PICK_SAVE_PROFILE] = {"Exporter le profil", "Continuer",
                                   GTK_FILE_CHOOSER_ACTION_SAVE},
        [GCD_PICK_OPEN_PROFILE] = {"Restaurer le profil", "Restaurer",
                                   GTK_FILE_CHOOSER_ACTION_OPEN},
        [GCD_PICK_TEST] = {"Tester ma sauvegarde", "Tester", GTK_FILE_CHOOSER_ACTION_OPEN},
        [GCD_PICK_RESTORE] = {"Dossier des fichiers déchiffrés", "Restaurer en clair",
                              GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER},
    };
    if (kind < 0 || (gsize)kind >= G_N_ELEMENTS(choices) || !choices[kind].title || pending_lock)
        return NULL;
    GtkWidget *dialog = gtk_file_chooser_dialog_new(
        choices[kind].title, window, choices[kind].action, "Annuler", GTK_RESPONSE_CANCEL,
        choices[kind].accept, GTK_RESPONSE_ACCEPT, NULL);
    gtk_window_set_modal(GTK_WINDOW(dialog), TRUE);
    gtk_widget_add_css_class(dialog, "gcd-chooser");
    gcd_dialog_lock_shortcut(GTK_WINDOW(dialog));
    gtk_dialog_set_default_response(GTK_DIALOG(dialog), GTK_RESPONSE_ACCEPT);
    if (kind == GCD_PICK_ADD)
        gtk_file_chooser_set_select_multiple(GTK_FILE_CHOOSER(dialog), TRUE);
    if (kind == GCD_PICK_TEST || kind == GCD_PICK_IMPORT || kind == GCD_PICK_OPEN_PROFILE)
        backup_filters(GTK_FILE_CHOOSER(dialog), kind == GCD_PICK_OPEN_PROFILE);
    if (kind == GCD_PICK_EXPORT || kind == GCD_PICK_SAVE_PROFILE)
        gtk_file_chooser_set_current_name(GTK_FILE_CHOOSER(dialog), filename);
    GPtrArray *paths = g_ptr_array_new_with_free_func(g_free);
    dialog_loop = g_main_loop_new(NULL, FALSE);
    // Escape and the title-bar close button request cancellation. Keep the
    // chooser alive until the nested loop returns and destroy it exactly once.
    g_signal_connect(dialog, "close-request", G_CALLBACK(dialog_close), NULL);
    g_signal_connect(dialog, "response", G_CALLBACK(picked), paths);
    present_chooser(GTK_DIALOG(dialog));
    g_main_loop_run(dialog_loop);
    gtk_window_destroy(GTK_WINDOW(dialog));
    g_main_loop_unref(dialog_loop);
    dialog_loop = NULL;
    if (pending_lock) {
        g_ptr_array_free(paths, TRUE);
        return NULL;
    }
    g_ptr_array_add(paths, NULL);
    return (char **)g_ptr_array_free(paths, FALSE);
}
G_GNUC_END_IGNORE_DEPRECATIONS
static void desktop_event(GDBusConnection *bus, const char *sender, const char *path,
                          const char *iface, const char *event, GVariant *args, gpointer p) {
    if (!g_strcmp0(event, "PropertiesChanged")) {
        GVariant *changes = g_variant_get_child_value(args, 1);
        GVariant *active = g_variant_lookup_value(changes, "ActiveSession", NULL);
        g_variant_unref(changes);
        if (!active)
            return;
        g_variant_unref(active);
    }
    if (g_variant_is_of_type(args, G_VARIANT_TYPE("(b)"))) {
        gboolean state;
        g_variant_get(args, "(b)", &state);
        if (!state)
            return;
    }
    lock_cause = GCD_LOCK_DESKTOP;
    lock_now();
}
static void subscribe(GDBusConnection *bus, const char *sender, const char *iface,
                      const char *event) {
    if (bus)
        g_dbus_connection_signal_subscribe(bus, sender, iface, event, NULL, NULL,
                                           G_DBUS_SIGNAL_FLAGS_NONE, desktop_event, NULL, NULL);
}
static gboolean policy(WebKitWebView *w, WebKitPolicyDecision *decision,
                       WebKitPolicyDecisionType type, gpointer p) {
    if (type == WEBKIT_POLICY_DECISION_TYPE_RESPONSE)
        return FALSE;
    const char *uri = webkit_uri_request_get_uri(webkit_navigation_action_get_request(
        webkit_navigation_policy_decision_get_navigation_action(
            WEBKIT_NAVIGATION_POLICY_DECISION(decision))));
    if (type == WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION && !g_strcmp0(uri, "about:blank"))
        return FALSE;
    webkit_policy_decision_ignore(decision);
    return TRUE;
}
static gboolean stop_menu(void) { return TRUE; }
static gboolean deny_permission(WebKitWebView *v, WebKitPermissionRequest *r, gpointer p) {
    webkit_permission_request_deny(r);
    return TRUE;
}
static void web_stopped(WebKitWebView *v, WebKitWebProcessTerminationReason reason, gpointer p) {
    close_window(window, NULL);
}
static void dialog_style(void) {
    g_autoptr(GtkCssProvider) css = gtk_css_provider_new();
    gtk_css_provider_load_from_string(
        css,
        "window.secure { background:#142033; color:#f0f5ff; border-radius:18px; }"
        "window.secure .gcd-frame { border-radius:18px 18px 0 0; }"
        ".dialog-body label.title-2 { font-size:19px; font-weight:700; }"
        ".dialog-body .explanation { color:#b5c7df; line-height:1.45; }"
        ".dialog-body .field-label,.dialog-body .point-count { color:#d5e3f6; font-weight:600; }"
        ".dialog-body .identity,.dialog-body .profile-code,.dialog-body .replacement-list {"
        "background:#0d1929; color:#b8ddff; border:1px solid #2e4560; border-radius:12px;"
        "padding:10px 13px; line-height:1.5; }"
        ".dialog-body .profile-code { background:#242544; color:#d3c8ff; border-color:#433e67;"
        "border-radius:16px; padding:4px 12px; font-size:13px; font-weight:600; }"
        ".dialog-body .replacement-list { color:#e4f0ff; }"
        ".dialog-body .caution { color:#ffdbad; background:#322a26; border:1px solid #74513b;"
        "border-radius:12px; padding:10px 13px; line-height:1.45; }"
        ".dialog-body .pattern-grid { background:#0b1626; border-radius:20px;"
        "box-shadow:inset 0 0 0 1px #2c405b; }"
        ".dialog-body button,.gcd-chooser button.chooser-action {"
        "background:#1e2d43; color:#e5efff; border:1px solid #354860;"
        "box-shadow:none; text-shadow:none; border-radius:24px; min-height:40px;"
        "padding:0 16px; font-weight:600; }"
        ".dialog-body button:hover,.gcd-chooser button.chooser-action:hover { background:#293d57; }"
        ".dialog-body button.privacy { color:#9ad5ff; font-size:13px; min-height:34px;"
        "padding:0 12px; }"
        ".dialog-body button.suggested-action,.gcd-chooser button.suggested-action {"
        "background:#7bc5ff; color:#081c30; border-color:transparent; text-shadow:none; }"
        ".dialog-body button.suggested-action:hover,.gcd-chooser button.suggested-action:hover {"
        "background:#a1dbff; }"
        ".dialog-body button.destructive-action { background:#ac334d; color:#fff;"
        "border-color:#cf5874; }"
        ".dialog-body button.destructive-action:hover { background:#be3d58; }"
        ".dialog-body button:disabled,.gcd-chooser button.suggested-action:disabled {"
        "background:#1b2b40; color:#869cb8; border-color:#2b3c53; }"
        ".dialog-body button:focus-visible,.gcd-chooser button.chooser-action:focus-visible {"
        "outline:2px solid #9edbff; outline-offset:2px; }"
        ".dialog-body entry.password { background:#0b1626; color:#f0f5ff;"
        "border:1px solid #354d69; border-radius:12px; padding:8px 12px; min-height:28px; }"
        ".dialog-body entry.password:focus-within { outline:2px solid #85ccff; outline-offset:1px; }"
        ".dialog-body label.error { color:#ffb5a2; }"
        "window.gcd-chooser,.gcd-chooser filechooser,.gcd-chooser headerbar {"
        "background:#142033; color:#edf4ff; }"
        ".gcd-chooser filechooser .view,.gcd-chooser filechooser listview,.gcd-chooser entry {"
        "background:#0b1626; color:#edf4ff; }"
        ".gcd-chooser filechooser .sidebar,.gcd-chooser filechooser .navigation-sidebar {"
        "background:#101e32; color:#d5e3f6; }"
        ".gcd-chooser filechooser row:hover { background:#1b324d; }"
        ".gcd-chooser filechooser row:selected,.gcd-chooser filechooser treeview.view:selected {"
        "background:#23496c; color:#edf4ff; }"
        ".gcd-chooser filechooser header button,.gcd-chooser filechooser pathbar button {"
        "background:#1e2d43; color:#d5e3f6; border-color:#354860; text-shadow:none; }"
        ".gcd-chooser filechooser header button:hover,.gcd-chooser filechooser pathbar button:hover,"
        ".gcd-chooser filechooser pathbar button:checked { background:#293d57; }"
        ".gcd-chooser button.chooser-action { min-height:36px; margin:2px 4px; }"
        ".gcd-chooser headerbar button { border-radius:20px; }");
    gtk_style_context_add_provider_for_display(gdk_display_get_default(), GTK_STYLE_PROVIDER(css),
                                               GTK_STYLE_PROVIDER_PRIORITY_APPLICATION + 2);
}
int gcd_run(const char *html, int engine_fd) {
    if (!gcd_init_gtk())
        return 1;
    g_object_set(gtk_settings_get_default(), "gtk-recent-files-enabled", FALSE,
                 "gtk-application-prefer-dark-theme", TRUE, NULL);
    dialog_style();
    window = GTK_WINDOW(gtk_window_new());
    gcd_frame_style();
    gcd_main_header(window, navigate, lock_now);
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(shortcut), NULL);
    gtk_widget_add_controller(GTK_WIDGET(window), keys);
    gtk_window_set_default_size(window, 1160, 780);
    gtk_window_set_title(window, "Gen-Cypher Desktop");
    WebKitNetworkSession *session = webkit_network_session_new_ephemeral();
    view = WEBKIT_WEB_VIEW(g_object_new(WEBKIT_TYPE_WEB_VIEW, "network-session", session, NULL));
    g_object_unref(session);
    WebKitSettings *settings = webkit_web_view_get_settings(view);
    g_object_set(settings, "enable-developer-extras", FALSE, "enable-html5-local-storage", FALSE,
                 "enable-html5-database", FALSE, "allow-file-access-from-file-urls", FALSE,
                 "enable-media-stream", FALSE, "enable-webgl", FALSE, "enable-webrtc", FALSE, NULL);
    WebKitUserContentManager *mgr = webkit_web_view_get_user_content_manager(view);
    g_signal_connect(mgr, "script-message-received::navigation", G_CALLBACK(navigation), NULL);
    if (!webkit_user_content_manager_register_script_message_handler(mgr, "navigation", NULL))
        return 1;
    g_signal_connect(mgr, "script-message-received::genCypherDesktop", G_CALLBACK(web_message),
                     NULL);
    if (!webkit_user_content_manager_register_script_message_handler(mgr, "genCypherDesktop", NULL))
        return 1;
    g_signal_connect(view, "decide-policy", G_CALLBACK(policy), NULL);
    g_signal_connect(view, "permission-request", G_CALLBACK(deny_permission), NULL);
    g_signal_connect(view, "context-menu", G_CALLBACK(stop_menu), NULL);
    g_signal_connect(view, "web-process-terminated", G_CALLBACK(web_stopped), NULL);
    g_signal_connect(window, "close-request", G_CALLBACK(close_window), NULL);
    GtkDropTarget *drop = gtk_drop_target_new(GDK_TYPE_FILE_LIST, GDK_ACTION_COPY);
    gtk_event_controller_set_propagation_phase(GTK_EVENT_CONTROLLER(drop), GTK_PHASE_CAPTURE);
    g_signal_connect(drop, "drop", G_CALLBACK(drop_files), NULL);
    gtk_widget_add_controller(GTK_WIDGET(window), GTK_EVENT_CONTROLLER(drop));
    GtkEventController *events = gtk_event_controller_legacy_new();
    gtk_event_controller_set_propagation_phase(events, GTK_PHASE_CAPTURE);
    g_signal_connect(events, "event", G_CALLBACK(activity), NULL);
    gtk_widget_add_controller(GTK_WIDGET(window), events);
    GDBusConnection *system = g_bus_get_sync(G_BUS_TYPE_SYSTEM, NULL, NULL);
    GDBusConnection *user = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    subscribe(system, "org.freedesktop.login1", "org.freedesktop.login1.Manager",
              "PrepareForSleep");
    subscribe(system, "org.freedesktop.login1", "org.freedesktop.login1.Manager",
              "PrepareForShutdown");
    subscribe(system, "org.freedesktop.login1", "org.freedesktop.login1.Session", "Lock");
    if (system)
        g_dbus_connection_signal_subscribe(system, "org.freedesktop.login1",
                                           "org.freedesktop.DBus.Properties", "PropertiesChanged",
                                           NULL, "org.freedesktop.login1.Seat",
                                           G_DBUS_SIGNAL_FLAGS_NONE, desktop_event, NULL, NULL);
    subscribe(user, "org.gnome.ScreenSaver", "org.gnome.ScreenSaver", "ActiveChanged");
    subscribe(user, "org.freedesktop.ScreenSaver", "org.freedesktop.ScreenSaver", "ActiveChanged");
    gtk_window_set_child(window, GTK_WIDGET(view));
    GdkRGBA bg = {0.04, 0.065, 0.10, 1};
    webkit_web_view_set_background_color(view, &bg);
    reset_idle();
    guint guard = g_timeout_add(250, idle_guard, NULL);
    guint poll = g_timeout_add(50, tick, NULL);
    webkit_web_view_load_html(view, html, NULL);
    app_loop = g_main_loop_new(NULL, FALSE);
    guint hangup = g_unix_fd_add_full(G_PRIORITY_HIGH, engine_fd, G_IO_HUP | G_IO_ERR | G_IO_NVAL,
                                      engine_disconnected, &hangup, NULL);
    const int signals[] = {SIGTERM, SIGINT, SIGHUP};
    guint sources[G_N_ELEMENTS(signals)];
    for (guint i = 0; i < G_N_ELEMENTS(signals); i++)
        sources[i] = g_unix_signal_add_full(G_PRIORITY_HIGH, signals[i], request_shutdown, NULL, NULL);
    gtk_window_present(window);
    g_main_loop_run(app_loop);
    for (guint i = 0; i < G_N_ELEMENTS(signals); i++)
        g_source_remove(sources[i]);
    g_clear_handle_id(&hangup, g_source_remove);
    g_source_remove(guard);
    g_source_remove(poll);
    gtk_window_destroy(window);
    g_main_loop_unref(app_loop);
    return 0;
}

// A failed desktop filter must not start WebKit or the key engine.
void gcd_network_error(void) {
    if (!gcd_init_gtk())
        return;
    GMainLoop *loop = g_main_loop_new(NULL, FALSE);
    GtkWindow *dialog = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(dialog, "Gen-Cypher Desktop · Isolation indisponible");
    gtk_window_set_resizable(dialog, FALSE);
    gcd_frame_style();
    gcd_titlebar(dialog, "Gen-Cypher Desktop");
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 18);
    gtk_widget_set_margin_top(box, 28);
    gtk_widget_set_margin_bottom(box, 28);
    gtk_widget_set_margin_start(box, 28);
    gtk_widget_set_margin_end(box, 28);
    GtkWidget *title = gtk_label_new(NULL);
    gtk_label_set_markup(
        GTK_LABEL(title),
        "<span foreground='#ff8c91' size='large'><b>✕   Isolation indisponible</b></span>");
    gtk_box_append(GTK_BOX(box), title);
    gtk_box_append(GTK_BOX(box),
                   gtk_label_new("Le filtre réseau Linux n’a pas pu être installé ou vérifié.\nLe "
                                 "moteur et les trousseaux restent fermés."));
    GtkWidget *close = gtk_button_new_with_label("Fermer");
    gtk_widget_set_halign(close, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(box), close);
    gtk_window_set_child(dialog, box);
    g_signal_connect_swapped(close, "clicked", G_CALLBACK(g_main_loop_quit), loop);
    g_signal_connect_swapped(dialog, "hide", G_CALLBACK(g_main_loop_quit), loop);
    gtk_window_set_hide_on_close(dialog, TRUE);
    gtk_window_present(dialog);
    g_main_loop_run(loop);
    gtk_window_destroy(dialog);
    g_main_loop_unref(loop);
}
