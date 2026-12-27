// Native-only pattern entry. The points and confirmation share the same locked page.
#include "header.h"
#include <math.h>
#include <string.h>

typedef struct {
    GtkWidget *grid, *title, *counter, *accept;
    GMainLoop *loop;
    unsigned char *points;
    int count, cursor;
    double start_x, start_y, last_x, last_y;
    gboolean enroll, second, dragging, accepted, keyboard;
} Pattern;

static double center(int i) { return 36 + 72 * i; }
static void draw(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer data) {
    Pattern *p = data;
    cairo_translate(cr, (w - 288) / 2., (h - 288) / 2.);
    gboolean trace = p->dragging || p->enroll;
    if (trace && p->count) {
        cairo_set_source_rgba(cr, .38, .72, 1, .6);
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
        gboolean on = trace && memchr(p->points, i + 1, p->count) != NULL;
        cairo_set_source_rgba(cr, .36, .67, 1, on ? .32 : .09);
        cairo_arc(cr, x, y, 20, 0, M_PI * 2);
        cairo_fill(cr);
        if (p->keyboard && i == p->cursor && gtk_widget_has_focus(GTK_WIDGET(area))) {
            cairo_set_source_rgb(cr, .92, .97, 1);
            cairo_set_line_width(cr, 1.8);
            cairo_arc(cr, x, y, 23, 0, M_PI * 2);
            cairo_stroke(cr);
        }
        cairo_set_source_rgb(cr, on ? .46 : .49, on ? .82 : .61, on ? 1 : .75);
        cairo_arc(cr, x, y, on ? 9 : 5.5, 0, M_PI * 2);
        cairo_fill(cr);
    }
}
static void refresh(Pattern *p) {
    char text[96];
    g_snprintf(text, sizeof text, "%d / 16 points   ·   8 minimum", p->count);
    gtk_label_set_text(GTK_LABEL(p->counter), text);
    gtk_widget_set_sensitive(p->accept, p->count >= 8);
    gtk_widget_queue_draw(p->grid);
}
static void add_point(Pattern *p, int index) {
    if (index >= 0 && index < 16 && p->count < 16 && !memchr(p->points, index + 1, p->count)) {
        p->points[p->count++] = (unsigned char)(index + 1);
        refresh(p);
    }
}
static void point_at(Pattern *p, double x, double y) {
    x -= (gtk_widget_get_width(p->grid) - 288) / 2.;
    y -= (gtk_widget_get_height(p->grid) - 288) / 2.;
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
    p->start_x = p->last_x = x;
    p->start_y = p->last_y = y;
    gtk_widget_grab_focus(p->grid);
    point_at(p, x, y);
}
static void drag(GtkGestureDrag *event, double x, double y, Pattern *p) {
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
    gtk_widget_queue_draw(p->grid);
}
static void clear(Pattern *p) {
    explicit_bzero(p->points, 17);
    p->count = 0;
    p->cursor = 0;
    refresh(p);
    gtk_widget_grab_focus(p->grid);
}
static void submit(Pattern *p) {
    if (p->count < 8)
        return;
    if (p->enroll && !p->second) {
        memcpy(p->points + 32, p->points, 16);
        p->second = TRUE;
        gtk_label_set_text(GTK_LABEL(p->title), "Confirmez votre schéma");
        gtk_button_set_label(GTK_BUTTON(p->accept), "Enregistrer");
        clear(p);
        return;
    }
    if (p->second) {
        unsigned char diff = 0;
        for (int i = 0; i < 16; i++)
            diff |= p->points[i] ^ p->points[32 + i];
        if (diff) {
            clear(p);
            gtk_label_set_text(GTK_LABEL(p->counter), "Schémas différents. Réessayez la confirmation.");
            return;
        }
    }
    p->accepted = TRUE;
    g_main_loop_quit(p->loop);
}
static gboolean key(GtkEventControllerKey *keys, guint key, guint code, GdkModifierType mod,
                    Pattern *p) {
    if (key == GDK_KEY_Escape) {
        g_main_loop_quit(p->loop);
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
    refresh(p);
    return TRUE;
}
static gboolean close_pattern(GtkWindow *window, Pattern *p) {
    g_main_loop_quit(p->loop);
    return TRUE;
}
int gcd_pattern_dialog(GtkWindow *parent, GMainLoop *loop, int create, const char *label,
                       unsigned char *page) {
    GtkWindow *dialog = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(dialog, "Gen-Cypher Desktop · Schéma du profil");
    gtk_window_set_transient_for(dialog, parent);
    gtk_window_set_modal(dialog, TRUE);
    gtk_window_set_resizable(dialog, FALSE);
    gcd_titlebar(dialog, "Bibliothèque");
    gcd_dialog_lock_shortcut(dialog);
    gtk_widget_add_css_class(GTK_WIDGET(dialog), "secure");
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 12);
    gtk_widget_set_margin_top(box, 20);
    gtk_widget_set_margin_bottom(box, 22);
    gtk_widget_set_margin_start(box, 26);
    gtk_widget_set_margin_end(box, 26);
    gtk_window_set_child(dialog, box);
    Pattern p = {.points = page, .loop = loop, .enroll = create};
    p.title = gtk_label_new(create ? "Créez votre schéma" : "Déverrouillez le profil");
    gtk_widget_add_css_class(p.title, "title-2");
    gtk_box_append(GTK_BOX(box), p.title);
    GtkWidget *identity = gtk_label_new(label);
    gtk_widget_add_css_class(identity, "dim-label");
    gtk_box_append(GTK_BOX(box), identity);
    GtkWidget *info = gtk_label_new(
        "Reliez ou cliquez sur 8 à 16 points distincts.\nAu clavier, utilisez les flèches et Espace.");
    gtk_label_set_justify(GTK_LABEL(info), GTK_JUSTIFY_CENTER);
    gtk_box_append(GTK_BOX(box), info);
    p.grid = gtk_drawing_area_new();
    gtk_widget_set_size_request(p.grid, 288, 288);
    gtk_widget_set_halign(p.grid, GTK_ALIGN_CENTER);
    gtk_widget_set_focusable(p.grid, TRUE);
    gtk_accessible_update_property(GTK_ACCESSIBLE(p.grid), GTK_ACCESSIBLE_PROPERTY_LABEL,
                                   "Schéma 4 par 4, flèches et espace", -1);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(p.grid), draw, &p, NULL);
    gtk_box_append(GTK_BOX(box), p.grid);
    GtkGesture *gesture = gtk_gesture_drag_new();
    g_signal_connect(gesture, "drag-begin", G_CALLBACK(begin), &p);
    g_signal_connect(gesture, "drag-update", G_CALLBACK(drag), &p);
    g_signal_connect(gesture, "drag-end", G_CALLBACK(finish), &p);
    gtk_widget_add_controller(p.grid, GTK_EVENT_CONTROLLER(gesture));
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(key), &p);
    gtk_widget_add_controller(GTK_WIDGET(dialog), keys);
    p.counter = gtk_label_new(NULL);
    gtk_box_append(GTK_BOX(box), p.counter);
    GtkWidget *actions = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    gtk_widget_set_halign(actions, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(box), actions);
    GtkWidget *cancel = gtk_button_new_with_label("Annuler"),
              *reset = gtk_button_new_with_label("Effacer");
    p.accept = gtk_button_new_with_label(create ? "Continuer" : "Déverrouiller");
    gtk_widget_add_css_class(p.accept, "suggested-action");
    gtk_box_append(GTK_BOX(actions), cancel);
    gtk_box_append(GTK_BOX(actions), reset);
    gtk_box_append(GTK_BOX(actions), p.accept);
    g_signal_connect_swapped(reset, "clicked", G_CALLBACK(clear), &p);
    g_signal_connect_swapped(cancel, "clicked", G_CALLBACK(g_main_loop_quit), loop);
    g_signal_connect_swapped(p.accept, "clicked", G_CALLBACK(submit), &p);
    g_signal_connect(dialog, "close-request", G_CALLBACK(close_pattern), &p);
    clear(&p);
    gtk_window_present(dialog);
    g_main_loop_run(loop);
    gtk_window_destroy(dialog);
    explicit_bzero(page + 32, 16);
    if (!p.accepted)
        explicit_bzero(page, 17);
    gboolean accepted = p.accepted;
    explicit_bzero(&p, sizeof p);
    return accepted;
}
