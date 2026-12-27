#include <gtk/gtk.h>
#include "header.h"
#include <webkit/webkit.h>
#include <string.h>
#include <time.h>

#include "contract.h"
static GtkWindow *window;
static WebKitWebView *view;
static GMainLoop *app_loop;
static gint64 last_input;
static gboolean locked = TRUE, pending_lock = FALSE, nested = FALSE;
static GMainLoop *dialog_loop;
static gboolean closing;

static gint64 elapsed_time(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_BOOTTIME, &t) != 0)
        return g_get_monotonic_time();
    return t.tv_sec * G_USEC_PER_SEC + t.tv_nsec / 1000;
}
static void reset_idle(void) { last_input = elapsed_time(); }
int gcd_pending_lock(void) { return pending_lock || closing; }
static void lock_now(void) {
    if (nested || dialog_loop) {
        pending_lock = TRUE;
        if (dialog_loop)
            g_main_loop_quit(dialog_loop);
        return;
    }
    reset_idle();
    gcd_request("{\"op\":\"lock\"}", NULL);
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
    closing = TRUE;
    lock_now();
    g_main_loop_quit(app_loop);
    return TRUE;
}
// Keep the idle watchdog independent of nested GTK loops opened from a Rust poll.
static gboolean idle_guard(gpointer p) {
    if ((!locked || dialog_loop) && elapsed_time() - last_input > GCD_IDLE_SECONDS * G_USEC_PER_SEC)
        lock_now();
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
        reset_idle();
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
        gcd_header_state(locked, busy);
    if (active)
        reset_idle();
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
    if (closing || nested || tab < 0 || tab > 3)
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
    return FALSE;
}
void gcd_dialog_lock_shortcut(GtkWindow *dialog) {
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(dialog_shortcut), NULL);
    gtk_widget_add_controller(GTK_WIDGET(dialog), keys);
    GtkEventController *events = gtk_event_controller_legacy_new();
    gtk_event_controller_set_propagation_phase(events, GTK_PHASE_CAPTURE);
    g_signal_connect(events, "event", G_CALLBACK(activity), NULL);
    gtk_widget_add_controller(GTK_WIDGET(dialog), events);
}
extern int gcd_pattern_dialog(GtkWindow *, GMainLoop *, int, const char *, unsigned char *);
int gcd_pattern(int create, const char *label, unsigned char *page) {
    dialog_loop = g_main_loop_new(NULL, FALSE);
    reset_idle();
    int accepted = gcd_pattern_dialog(window, dialog_loop, create, label, page);
    g_main_loop_unref(dialog_loop);
    dialog_loop = NULL;
    reset_idle();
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
    GtkWidget *first, *second, *error;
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
static void confirm(GtkWidget *w, gpointer data) {
    Prompt *p = data;
    if (p->first) {
        const char *s = gtk_editable_get_text(GTK_EDITABLE(p->first));
        size_t n = strlen(s);
        if (n == 0 || n > GCD_PASSWORD_MAX || g_utf8_strlen(s, -1) < 12) {
            gtk_label_set_text(
                GTK_LABEL(p->error),
                "Saisissez une phrase de 12 caractères minimum (1 024 octets maximum).");
            return;
        }
        if (p->second && strcmp(s, gtk_editable_get_text(GTK_EDITABLE(p->second))) != 0) {
            gtk_label_set_text(GTK_LABEL(p->error), "Les mots de passe diffèrent.");
            return;
        }
        memcpy(p->buf, s, n);
    }
    p->ok = 1;
    g_main_loop_quit(dialog_loop);
}
static GtkWidget *phrase(GtkWidget *box, const char *label) {
    GtkWidget *p = gtk_password_entry_new();
    g_object_set(p, "placeholder-text", label, "activates-default", TRUE, NULL);
    gtk_box_append(GTK_BOX(box), p);
    return p;
}
int gcd_prompt(const char *title, const char *detail, int kind, unsigned char *buf) {
    gboolean replace = kind == GCD_PROMPT_DELETE || kind == GCD_PROMPT_REPLACE;
    gboolean password = kind == GCD_PROMPT_UNLOCK || kind == GCD_PROMPT_NEW;
    GtkWindow *dialog = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(dialog, title);
    gtk_window_set_transient_for(dialog, window);
    gtk_window_set_modal(dialog, TRUE);
    gtk_window_set_default_size(dialog, replace ? 580 : 460, -1);
    gtk_window_set_resizable(dialog, FALSE);
    gcd_titlebar(dialog, "Gen-Cypher Desktop");
    gcd_dialog_lock_shortcut(dialog);
    gtk_widget_add_css_class(GTK_WIDGET(dialog), "secure");
    GtkWidget *column = gtk_box_new(GTK_ORIENTATION_VERTICAL, 14);
    gtk_widget_set_margin_top(column, 22);
    gtk_widget_set_margin_bottom(column, 22);
    gtk_widget_set_margin_start(column, 24);
    gtk_widget_set_margin_end(column, 24);
    gtk_window_set_child(dialog, column);
    GtkWidget *heading = gtk_label_new(title);
    gtk_widget_add_css_class(heading, "title-2");
    gtk_label_set_xalign(GTK_LABEL(heading), 0);
    gtk_box_append(GTK_BOX(column), heading);
    GtkWidget *description = gtk_label_new(detail);
    gtk_label_set_wrap(GTK_LABEL(description), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(description), PANGO_WRAP_WORD_CHAR);
    gtk_label_set_max_width_chars(GTK_LABEL(description), 48);
    gtk_label_set_xalign(GTK_LABEL(description), 0);
    if (replace) {
        GtkWidget *scroll = gtk_scrolled_window_new();
        gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scroll), GTK_POLICY_NEVER,
                                       GTK_POLICY_AUTOMATIC);
        gtk_scrolled_window_set_max_content_height(GTK_SCROLLED_WINDOW(scroll), 290);
        gtk_scrolled_window_set_propagate_natural_height(GTK_SCROLLED_WINDOW(scroll), TRUE);
        gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scroll), description);
        gtk_box_append(GTK_BOX(column), scroll);
    } else {
        gtk_box_append(GTK_BOX(column), description);
    }
    Prompt p = {.buf = buf};
    if (password)
        p.first = phrase(column, "Mot de passe");
    if (kind == GCD_PROMPT_NEW)
        p.second = phrase(column, "Confirmer le mot de passe");
    if (password) {
        p.error = gtk_label_new(NULL);
        gtk_label_set_wrap(GTK_LABEL(p.error), TRUE);
        gtk_widget_add_css_class(p.error, "error");
        gtk_box_append(GTK_BOX(column), p.error);
    }
    GtkWidget *row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    gtk_widget_set_halign(row, GTK_ALIGN_END);
    gtk_box_append(GTK_BOX(column), row);
    GtkWidget *back = gtk_button_new_with_label("Annuler");
    const char *text = kind == GCD_PROMPT_DELETE ? "Supprimer la clé"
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
    gtk_window_set_default_widget(dialog, primary);
    gtk_window_set_focus(dialog, password ? p.first : primary);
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
    reset_idle();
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
        [GCD_PICK_SAVE_PROFILE] = {"Sauvegarder le profil", "Enregistrer",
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
    gcd_dialog_lock_shortcut(GTK_WINDOW(dialog));
    gtk_dialog_set_default_response(GTK_DIALOG(dialog), GTK_RESPONSE_ACCEPT);
    if (kind == GCD_PICK_ADD)
        gtk_file_chooser_set_select_multiple(GTK_FILE_CHOOSER(dialog), TRUE);
    if (kind == GCD_PICK_EXPORT || kind == GCD_PICK_SAVE_PROFILE)
        gtk_file_chooser_set_current_name(GTK_FILE_CHOOSER(dialog), filename);
    GPtrArray *paths = g_ptr_array_new_with_free_func(g_free);
    dialog_loop = g_main_loop_new(NULL, FALSE);
    g_signal_connect(dialog, "response", G_CALLBACK(picked), paths);
    gtk_window_present(GTK_WINDOW(dialog));
    g_main_loop_run(dialog_loop);
    gtk_window_destroy(GTK_WINDOW(dialog));
    g_main_loop_unref(dialog_loop);
    dialog_loop = NULL;
    reset_idle();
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
int gcd_run(const char *html) {
    if (!gtk_init_check())
        return 1;
    g_set_application_name("Gen-Cypher Desktop");
    g_object_set(gtk_settings_get_default(), "gtk-recent-files-enabled", FALSE,
                 "gtk-application-prefer-dark-theme", TRUE, NULL);
    GtkCssProvider *css = gtk_css_provider_new();
    gtk_css_provider_load_from_string(
        css, ".secure{background:#101b2c;color:#edf4ff;}.secure "
             "label.title-2{font-size:19px;font-weight:600;}.secure "
             "button{border-radius:24px;padding:8px 18px;}.secure entry,.secure "
             "passwordentry{border-radius:13px;padding:8px;}.secure label.error{color:#ffb1a3;}");
    gtk_style_context_add_provider_for_display(gdk_display_get_default(), GTK_STYLE_PROVIDER(css),
                                               GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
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
    g_timeout_add(250, idle_guard, NULL);
    g_timeout_add(50, tick, NULL);
    webkit_web_view_load_html(view, html, NULL);
    app_loop = g_main_loop_new(NULL, FALSE);
    gtk_window_present(window);
    g_main_loop_run(app_loop);
    gtk_window_destroy(window);
    g_main_loop_unref(app_loop);
    return 0;
}

// A failed desktop filter must not start WebKit or the key engine.
void gcd_network_error(void) {
    if (!gtk_init_check())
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
