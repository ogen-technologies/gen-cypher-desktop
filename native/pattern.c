// Native-only pattern entry. The points and confirmation share the same locked page.
#include "header.h"
#include "contract.h"
#include <math.h>
#include <string.h>

typedef struct {
    GtkWidget *grid, *title, *counter, *accept, *privacy, *hint, *reset;
    GMainLoop *loop;
    unsigned char *points;
    int count, cursor;
    double start_x, start_y, last_x, last_y;
    gboolean enroll, second, dragging, accepted, keyboard, masked, mismatch, exporting;
    guint mask_timer;
} Pattern;

// Hit testing and painting share logical coordinates even on a compact display.
static double scale(int w, int h) { return MIN(w, h) / 288.; }
static double center(int i) { return 36 + 72 * i; }
static void draw(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer data) {
    Pattern *p = data;
    double ratio = scale(w, h);
    if (ratio <= 0)
        return;
    cairo_translate(cr, (w - 288 * ratio) / 2., (h - 288 * ratio) / 2.);
    cairo_scale(cr, ratio, ratio);
    if (!p->masked && p->count) {
        cairo_set_source_rgba(cr, .48, .77, 1, .78);
        cairo_set_line_width(cr, 3);
        cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
        cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
        for (int i = 0; i < p->count; i++) {
            int n = p->points[i] - 1;
            cairo_line_to(cr, center(n % 4), center(n / 4));
        }
        cairo_stroke(cr);
    }
    for (int i = 0; i < 16; i++) {
        double x = center(i % 4), y = center(i / 4);
        gboolean on = !p->masked && memchr(p->points, i + 1, p->count) != NULL;
        cairo_set_source_rgba(cr, .36, .67, 1, on ? .34 : .10);
        cairo_arc(cr, x, y, 20, 0, M_PI * 2);
        cairo_fill_preserve(cr);
        cairo_set_line_width(cr, 1.5);
        cairo_set_source_rgba(cr, .48, .77, 1, on ? .86 : .18);
        cairo_stroke(cr);
        if (p->keyboard && i == p->cursor && gtk_widget_has_focus(GTK_WIDGET(area))) {
            cairo_set_source_rgb(cr, .92, .97, 1);
            cairo_set_line_width(cr, 1.8);
            cairo_arc(cr, x, y, 23, 0, M_PI * 2);
            cairo_stroke(cr);
        }
        if (on)
            cairo_set_source_rgb(cr, 123 / 255., 197 / 255., 1.);
        else
            cairo_set_source_rgb(cr, 141 / 255., 169 / 255., 204 / 255.);
        cairo_arc(cr, x, y, on ? 9 : 5.5, 0, M_PI * 2);
        cairo_fill(cr);
    }
}
static void refresh(Pattern *p) {
    char text[48];
    g_snprintf(text, sizeof text, "%d / 16 %s", p->count, p->count == 1 ? "point" : "points");
    gtk_label_set_text(GTK_LABEL(p->counter), text);
    gtk_widget_set_sensitive(p->reset, p->count > 0);
    gtk_widget_set_sensitive(p->accept, p->count >= 8);
    if (p->mismatch)
        gtk_widget_add_css_class(p->hint, "error");
    else
        gtk_widget_remove_css_class(p->hint, "error");
    gtk_label_set_text(GTK_LABEL(p->hint),
                       p->mismatch ? "Schémas différents. Confirmez à nouveau."
                       : p->masked ? "Tracé masqué. La saisie reste active."
                                   : "Masquage après 10 s sans saisie.");
    gtk_widget_queue_draw(p->grid);
}
// Visibility is independent of gesture lifetime. A pause, a click or lifting
// the pointer must not erase a valid path. Only an explicit reveal can expose
// a masked path again. The timeout never receives a copy of the points.
static void set_mask(Pattern *p, gboolean masked);
static gboolean mask_idle(gpointer data) {
    Pattern *p = data;
    p->mask_timer = 0;
    set_mask(p, TRUE);
    return G_SOURCE_REMOVE;
}
static void schedule_mask(Pattern *p) {
    g_clear_handle_id(&p->mask_timer, g_source_remove);
    if (!p->masked && p->count)
        p->mask_timer = g_timeout_add(10000, mask_idle, p);
}
static void set_mask(Pattern *p, gboolean masked) {
    p->masked = masked;
    if (masked)
        p->keyboard = FALSE;
    gtk_button_set_label(GTK_BUTTON(p->privacy), masked ? "Afficher le tracé" : "Masquer le tracé");
    schedule_mask(p);
    refresh(p);
}
static void toggle_mask(Pattern *p) {
    set_mask(p, !p->masked);
    gtk_widget_grab_focus(p->grid);
}
static void active_changed(GtkWindow *window, GParamSpec *spec, Pattern *p) {
    if (!gtk_window_is_active(window)) {
        p->dragging = FALSE;
        if (p->count)
            set_mask(p, TRUE);
    }
}
static void add_point(Pattern *p, int index) {
    if (index >= 0 && index < 16 && p->count < 16 && !memchr(p->points, index + 1, p->count)) {
        p->mismatch = FALSE;
        p->points[p->count++] = (unsigned char)(index + 1);
        // A held pointer without motion must not keep the pattern visible.
        schedule_mask(p);
        refresh(p);
    }
}
static void point_at(Pattern *p, double x, double y) {
    int w = gtk_widget_get_width(p->grid), h = gtk_widget_get_height(p->grid);
    double ratio = scale(w, h);
    if (ratio <= 0)
        return;
    x = (x - (w - 288 * ratio) / 2.) / ratio;
    y = (y - (h - 288 * ratio) / 2.) / ratio;
    for (int i = 0; i < 16; i++) {
        if (hypot(x - center(i % 4), y - center(i / 4)) <= 24) {
            add_point(p, i);
            break;
        }
    }
}
static void begin(GtkGestureDrag *event, double x, double y, Pattern *p) {
    p->keyboard = FALSE;
    p->dragging = TRUE;
    schedule_mask(p);
    p->start_x = p->last_x = x;
    p->start_y = p->last_y = y;
    gtk_widget_grab_focus(p->grid);
    point_at(p, x, y);
}
static void drag(GtkGestureDrag *event, double x, double y, Pattern *p) {
    if (!p->dragging)
        return;
    // GTK may coalesce pointer updates during fast strokes.
    double next_x = p->start_x + x, next_y = p->start_y + y;
    double dx = next_x - p->last_x, dy = next_y - p->last_y;
    int steps = (int)CLAMP(ceil(hypot(dx, dy) / 5.), 1., 128.);
    for (int i = 1; i <= steps; i++)
        point_at(p, p->last_x + dx * i / steps, p->last_y + dy * i / steps);
    p->last_x = next_x;
    p->last_y = next_y;
}
static void finish(GtkGestureDrag *event, double x, double y, Pattern *p) {
    drag(event, x, y, p);
    p->dragging = FALSE;
    schedule_mask(p);
}
static void interrupted(GtkGesture *event, GdkEventSequence *sequence, Pattern *p) {
    p->dragging = FALSE;
    schedule_mask(p);
}
static void clear(Pattern *p) {
    explicit_bzero(p->points, 17);
    p->dragging = p->mismatch = FALSE;
    p->count = 0;
    p->cursor = 0;
    schedule_mask(p);
    refresh(p);
    gtk_widget_grab_focus(p->grid);
}
static void submit(Pattern *p) {
    if (p->count < 8)
        return;
    if (p->enroll && !p->second) {
        memcpy(p->points + 32, p->points, 16);
        p->second = TRUE;
        gtk_label_set_text(GTK_LABEL(p->title), p->exporting ? "Confirmez le schéma de l’export"
                                                           : "Confirmez votre schéma");
        gtk_button_set_label(GTK_BUTTON(p->accept), p->exporting ? "Exporter" : "Enregistrer");
        clear(p);
        return;
    }
    if (p->second) {
        unsigned char diff = 0;
        for (int i = 0; i < 16; i++)
            diff |= p->points[i] ^ p->points[32 + i];
        if (diff) {
            clear(p);
            p->mismatch = TRUE;
            refresh(p);
            return;
        }
    }
    p->accepted = TRUE;
    g_main_loop_quit(p->loop);
}
static gboolean key(GtkEventControllerKey *keys, guint key, guint code, GdkModifierType mod,
                    Pattern *p) {
    if ((mod & GDK_CONTROL_MASK) && gdk_keyval_to_lower(key) == GDK_KEY_h) {
        toggle_mask(p);
        return TRUE;
    }
    if (!gtk_widget_has_focus(p->grid))
        return FALSE;
    switch (key) {
    case GDK_KEY_Left:
        if (p->cursor % 4 > 0)
            p->cursor--;
        break;
    case GDK_KEY_Right:
        if (p->cursor % 4 < 3)
            p->cursor++;
        break;
    case GDK_KEY_Up:
        if (p->cursor >= 4)
            p->cursor -= 4;
        break;
    case GDK_KEY_Down:
        if (p->cursor < 12)
            p->cursor += 4;
        break;
    case GDK_KEY_space:
        add_point(p, p->cursor);
        break;
    case GDK_KEY_BackSpace:
        if (p->count)
            p->points[--p->count] = 0;
        break;
    case GDK_KEY_Return:
    case GDK_KEY_KP_Enter:
        submit(p);
        return TRUE;
    default:
        return FALSE;
    }
    p->keyboard = TRUE;
    schedule_mask(p);
    refresh(p);
    return TRUE;
}
static gboolean close_pattern(GtkWindow *window, Pattern *p) {
    g_main_loop_quit(p->loop);
    return TRUE;
}
int gcd_pattern_dialog(GtkWindow *parent, GMainLoop *loop, int purpose, const char *label,
                       unsigned char *page) {
    gboolean exporting = purpose == GCD_PATTERN_EXPORT;
    gboolean importing = purpose == GCD_PATTERN_IMPORT;
    gboolean restoring = purpose == GCD_PATTERN_RESTORE_LOCAL;
    gboolean create = exporting || restoring || purpose == GCD_PATTERN_CREATE;
    int parent_height = gtk_widget_get_height(GTK_WIDGET(parent));
    gboolean compact = parent_height < 700;
    GtkWindow *dialog = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(dialog, exporting ? "Gen-Cypher Desktop · Schéma de sauvegarde"
                                 : importing ? "Gen-Cypher Desktop · Ouvrir la sauvegarde"
                                 : restoring ? "Gen-Cypher Desktop · Nouveau schéma local"
                                             : "Gen-Cypher Desktop · Schéma du profil");
    gtk_window_set_transient_for(dialog, parent);
    gtk_window_set_modal(dialog, TRUE);
    gtk_window_set_default_size(dialog, 406, -1);
    gtk_window_set_resizable(dialog, FALSE);
    gcd_titlebar(dialog, exporting ? "Exporter le profil"
                         : importing ? "Restaurer · 1 sur 2"
                         : restoring ? "Restaurer · 2 sur 2" : "Accès au profil");
    gcd_dialog_lock_shortcut(dialog);
    gtk_widget_add_css_class(GTK_WIDGET(dialog), "secure");
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, compact ? 7 : 12);
    gtk_widget_add_css_class(box, "dialog-body");
    gtk_widget_set_margin_top(box, compact ? 10 : 20);
    gtk_widget_set_margin_bottom(box, compact ? 12 : 22);
    gtk_widget_set_margin_start(box, 20);
    gtk_widget_set_margin_end(box, 20);
    gtk_window_set_child(dialog, box);
    Pattern p = {.points = page, .loop = loop, .enroll = create, .keyboard = TRUE};
    p.exporting = exporting;
    p.title = gtk_label_new(exporting ? "Protégez la sauvegarde"
                            : importing ? "Schéma de la sauvegarde"
                            : restoring ? "Créez le schéma local"
                            : create ? "Créez votre schéma" : "Déverrouillez le profil");
    gtk_widget_add_css_class(p.title, "title-2");
    gtk_box_append(GTK_BOX(box), p.title);
    GtkWidget *identity = gtk_label_new(label);
    gtk_widget_add_css_class(identity, "profile-code");
    gtk_widget_set_halign(identity, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(box), identity);
    GtkWidget *info = gtk_label_new(
        exporting ? "Seul ce schéma protège l’export. Choisissez un tracé distinct de 8 à 16 points, long et imprévisible."
        : importing ? "Tracez le schéma choisi lors de l’export. Vous définirez ensuite un nouveau schéma local."
        : restoring ? "Ce nouveau schéma de 8 à 16 points ouvrira le profil sur ce compte Linux."
        : "Cliquez ou glissez sur 8 à 16 points distincts.\nAu clavier, utilisez les flèches et Espace.");
    gtk_label_set_max_width_chars(GTK_LABEL(info), 42);
    gtk_widget_add_css_class(info, "explanation");
    gtk_label_set_wrap(GTK_LABEL(info), TRUE);
    gtk_label_set_justify(GTK_LABEL(info), GTK_JUSTIFY_CENTER);
    gtk_box_append(GTK_BOX(box), info);
    p.grid = gtk_drawing_area_new();
    int side = compact ? CLAMP(parent_height - 350, 200, 256) : 288;
    gtk_widget_set_size_request(p.grid, side, side);
    gtk_widget_set_halign(p.grid, GTK_ALIGN_CENTER);
    gtk_widget_add_css_class(p.grid, "pattern-grid");
    gtk_widget_set_focusable(p.grid, TRUE);
    gtk_accessible_update_property(GTK_ACCESSIBLE(p.grid), GTK_ACCESSIBLE_PROPERTY_LABEL,
                                   "Schéma 4 par 4, flèches et Espace. Retour arrière pour "
                                   "retirer un point. Ctrl H pour afficher ou masquer le tracé.", -1);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(p.grid), draw, &p, NULL);
    gtk_box_append(GTK_BOX(box), p.grid);
    GtkGesture *gesture = gtk_gesture_drag_new();
    g_signal_connect(gesture, "drag-begin", G_CALLBACK(begin), &p);
    g_signal_connect(gesture, "drag-update", G_CALLBACK(drag), &p);
    g_signal_connect(gesture, "drag-end", G_CALLBACK(finish), &p);
    g_signal_connect(gesture, "cancel", G_CALLBACK(interrupted), &p);
    gtk_widget_add_controller(p.grid, GTK_EVENT_CONTROLLER(gesture));
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(key), &p);
    gtk_widget_add_controller(GTK_WIDGET(dialog), keys);
    GtkWidget *status = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_size_request(status, 288, -1);
    gtk_widget_set_halign(status, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(box), status);
    p.counter = gtk_label_new(NULL);
    gtk_label_set_xalign(GTK_LABEL(p.counter), 0);
    gtk_widget_set_hexpand(p.counter, TRUE);
    gtk_widget_add_css_class(p.counter, "point-count");
    gtk_box_append(GTK_BOX(status), p.counter);
    p.privacy = gtk_button_new_with_label("Masquer le tracé");
    gtk_widget_set_tooltip_text(p.privacy, "Afficher ou masquer le tracé · Ctrl+H");
    gtk_widget_add_css_class(p.privacy, "privacy");
    gtk_box_append(GTK_BOX(status), p.privacy);
    p.hint = gtk_label_new(NULL);
    gtk_widget_add_css_class(p.hint, "explanation");
    gtk_box_append(GTK_BOX(box), p.hint);
    GtkWidget *actions = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    gtk_widget_set_halign(actions, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(box), actions);
    GtkWidget *cancel = gtk_button_new_with_label("Annuler");
    p.reset = gtk_button_new_with_label("Effacer");
    p.accept = gtk_button_new_with_label(create || importing ? "Continuer" : "Déverrouiller");
    gtk_widget_add_css_class(p.accept, "suggested-action");
    gtk_box_append(GTK_BOX(actions), cancel);
    gtk_box_append(GTK_BOX(actions), p.reset);
    gtk_box_append(GTK_BOX(actions), p.accept);
    g_signal_connect_swapped(p.privacy, "clicked", G_CALLBACK(toggle_mask), &p);
    g_signal_connect_swapped(p.reset, "clicked", G_CALLBACK(clear), &p);
    g_signal_connect_swapped(cancel, "clicked", G_CALLBACK(g_main_loop_quit), loop);
    g_signal_connect_swapped(p.accept, "clicked", G_CALLBACK(submit), &p);
    g_signal_connect(dialog, "close-request", G_CALLBACK(close_pattern), &p);
    g_signal_connect(dialog, "notify::is-active", G_CALLBACK(active_changed), &p);
    clear(&p);
    gtk_window_present(dialog);
    g_main_loop_run(loop);
    // Disconnect before GTK cancels gestures during teardown. No delayed
    // redraw, button activation or timer may retain the stack-bound Pattern.
    g_clear_handle_id(&p.mask_timer, g_source_remove);
    g_signal_handlers_disconnect_by_data(dialog, &p);
    g_signal_handlers_disconnect_by_data(gesture, &p);
    g_signal_handlers_disconnect_by_data(keys, &p);
    g_signal_handlers_disconnect_by_data(p.privacy, &p);
    g_signal_handlers_disconnect_by_data(p.reset, &p);
    g_signal_handlers_disconnect_by_data(p.accept, &p);
    g_signal_handlers_disconnect_by_data(cancel, loop);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(p.grid), NULL, NULL, NULL);
    gtk_window_destroy(dialog);
    explicit_bzero(page + 32, 16);
    if (!p.accepted)
        explicit_bzero(page, 17);
    gboolean accepted = p.accepted;
    explicit_bzero(&p, sizeof p);
    return accepted;
}
