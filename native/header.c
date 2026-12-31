#include "header.h"
#include <math.h>
#include <string.h>

// These processes use a GTK main loop without a GtkApplication. GDK derives
// the Wayland app_id and the X11 WM_CLASS instance from the program name.
// Set it before opening the display, even for the separate viewer process.
#define GCD_APP_ID "com.ogen.GenCypherDesktop"

gboolean gcd_init_gtk(void) {
    g_set_prgname(GCD_APP_ID);
    if (!gtk_init_check())
        return FALSE;
    g_set_application_name("Gen-Cypher Desktop");
    gtk_window_set_default_icon_name(GCD_APP_ID);
    return TRUE;
}

extern const char *gcd_logo(void);
// Only the first three controls represent pages. Profiles opens a modal.
enum { PAGE_COUNT = 3, PROFILES_ACTION = PAGE_COUNT, NAV_COUNT };
static GtkWidget *tabs[NAV_COUNT], *labels[NAV_COUNT], *brand, *lock_button, *lock_symbol;
static GtkWidget *network_button, *network_dot, *network_label, *network_title, *network_detail;
static void (*select_tab)(int);
static void (*lock_session)(void);
static gboolean is_locked = TRUE;

// Keep the binary compatible with GTK 4.12 when built with newer headers.
#if GTK_CHECK_VERSION(4, 22, 0)
#pragma weak gtk_svg_new_from_bytes
#endif
static GdkPaintable *load_logo(void) {
    const char *svg = gcd_logo();
    g_autoptr(GBytes) bytes = g_bytes_new_static(svg, strlen(svg));
#if GTK_CHECK_VERSION(4, 22, 0)
    if (gtk_svg_new_from_bytes)
        return GDK_PAINTABLE(gtk_svg_new_from_bytes(bytes));
#endif
    return GDK_PAINTABLE(gdk_texture_new_from_bytes(bytes, NULL));
}

void gcd_frame_style(void) {
    // Load once, before the viewer disallows starting external image decoders.
    GdkDisplay *display = gdk_display_get_default();
    g_object_set_data_full(G_OBJECT(display), "gcd-logo", load_logo(), g_object_unref);
    GtkCssProvider *css = gtk_css_provider_new();
    gtk_css_provider_load_from_string(
        css,
        "window.gen-cypher-desktop { background:#0b1422; color:#edf4ff; }"
        ".gen-cypher-desktop .gcd-frame { background:linear-gradient(to right,#101e32,#0a121f 60%);"
        "color:#deecff; box-shadow:none; border:none; border-bottom:1px solid #203044;"
        "min-height:48px; padding:0 12px 0 18px; }"
        ".gen-cypher-desktop .gcd-frame.desktop { min-height:68px; padding-left:28px; }"
        ".gcd-frame .product{font-weight:700; font-size:21px;letter-spacing:-0.8px;color:#eff6ff;}"
        ".gcd-frame .indicator{font-size:14px; font-weight:700;}"
        ".gcd-frame .caption-status {font-size:13px;font-weight:500;}"
        ".gcd-frame .checking{color:#aabed9;}.gcd-frame .isolated{color:#7ee6ba;}"
        ".gcd-frame .partial{color:#ffbf69;}.gcd-frame .unavailable{color:#ff8c91;}"
        "popover.network-card > contents{background:#122035;border:1px solid #2e465f;"
        "border-radius:18px;padding:8px;}"
        "popover.network-card > arrow{background:#122035;border-color:#2e465f;}"
        ".network-card .network-heading{font-size:17px;font-weight:700;}"
        ".network-card .network-body{font-size:13px;color:#d0def0;line-height:1.55;}"
        ".gen-cypher-desktop .gcd-frame menubutton.network > button {padding:0 6px;}"
        ".gcd-frame .caption{color:#aec0da;font-size:13px;}"
        ".gcd-frame separator{background:#27384e; margin:9px 8px;}"
        ".gen-cypher-desktop .gcd-frame button{border:1px solid transparent; border-radius:17px;"
        "background:none; box-shadow:none; min-width:32px; min-height:32px; padding:0;"
        "color:#adbfd7; text-shadow:none; transition:background 120ms;}"
        ".gen-cypher-desktop .gcd-frame button.tab{font-size:14px; font-weight:500;min-height:39px;"
        "padding:0 15px; border-radius:24px;}"
        ".gen-cypher-desktop .gcd-frame button:hover{background:#ffffff10;color:#ffffff;}"
        ".gen-cypher-desktop .gcd-frame button:focus-visible{outline:2px solid "
        "#82caff;outline-offset:1px;}"
        ".gen-cypher-desktop .gcd-frame button.profiles{background:#282741;"
        "border-color:#464469;color:#d4cbff;}"
        ".gen-cypher-desktop .gcd-frame button.profiles:hover{background:#393654;color:#eeeaff;}"
        ".gen-cypher-desktop .gcd-frame button.selected{background:#172d47; "
        "border-color:#28496a;color:#8dccff;}"
        ".gen-cypher-desktop .gcd-frame button.close:hover{background:#a9354c;color:white;}"
        ".gen-cypher-desktop .gcd-frame button.session{background:#14263c;color:#a6d8ff;}"
        ".gen-cypher-desktop .gcd-frame button.session.paused{background:#362d29;color:#ffcd8b;}"
        ".gen-cypher-desktop .gcd-frame button.tab:disabled{opacity:0.55;}"
        ".gen-cypher-desktop .gcd-frame.compact{padding:0 6px; min-height:56px;}"
        ".gen-cypher-desktop .gcd-frame.compact button.tab{padding:0 3px;}");
    gtk_style_context_add_provider_for_display(display, GTK_STYLE_PROVIDER(css),
                                               GTK_STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    g_object_unref(css);
}

typedef enum { MINIMIZE, MAXIMIZE, RESTORE, CLOSE, FILES, KEY, SHIELD, PROFILE, LOCK, UNLOCK } Glyph;
static void paint(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer data) {
    GdkRGBA color;
    gtk_widget_get_color(GTK_WIDGET(area), &color);
    gdk_cairo_set_source_rgba(cr, &color);
    cairo_translate(cr, (w - 18) / 2., (h - 18) / 2.);
    cairo_set_line_width(cr, 1.45);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    switch (GPOINTER_TO_INT(data)) {
    case MINIMIZE:
        cairo_move_to(cr, 4, 9);
        cairo_line_to(cr, 14, 9);
        break;
    case MAXIMIZE:
        cairo_rectangle(cr, 4, 4, 10, 10);
        break;
    case RESTORE:
        cairo_rectangle(cr, 3, 6, 9, 9);
        cairo_move_to(cr, 6, 6);
        cairo_line_to(cr, 6, 3);
        cairo_line_to(cr, 15, 3);
        cairo_line_to(cr, 15, 12);
        cairo_line_to(cr, 12, 12);
        break;
    case CLOSE:
        cairo_move_to(cr, 4, 4);
        cairo_line_to(cr, 14, 14);
        cairo_move_to(cr, 14, 4);
        cairo_line_to(cr, 4, 14);
        break;
    case FILES:
        cairo_move_to(cr, 6, 1.5);
        cairo_line_to(cr, 12, 1.5);
        cairo_line_to(cr, 15.5, 5);
        cairo_line_to(cr, 15.5, 14);
        cairo_line_to(cr, 6, 14);
        cairo_close_path(cr);
        cairo_move_to(cr, 11.5, 2);
        cairo_line_to(cr, 11.5, 5.5);
        cairo_line_to(cr, 15, 5.5);
        cairo_move_to(cr, 2.5, 5);
        cairo_line_to(cr, 2.5, 16.5);
        cairo_line_to(cr, 11, 16.5);
        break;
    case KEY:
        cairo_arc(cr, 11.5, 6.5, 5, 2.8, 8.2);
        cairo_line_to(cr, 7, 14);
        cairo_line_to(cr, 5, 14);
        cairo_line_to(cr, 5, 16);
        cairo_line_to(cr, 1.5, 16);
        cairo_line_to(cr, 1.5, 13);
        cairo_close_path(cr);
        cairo_new_sub_path(cr);
        cairo_arc(cr, 12.5, 5.5, .75, 0, 2 * M_PI);
        break;
    case PROFILE:
        cairo_move_to(cr, 4, 13);
        cairo_line_to(cr, 9, 5);
        cairo_line_to(cr, 14, 13);
        cairo_close_path(cr);
        cairo_stroke(cr);
        cairo_arc(cr, 4, 13, 2.4, 0, 2 * M_PI);
        cairo_new_sub_path(cr);
        cairo_arc(cr, 9, 5, 2.4, 0, 2 * M_PI);
        cairo_new_sub_path(cr);
        cairo_arc(cr, 14, 13, 2.4, 0, 2 * M_PI);
        cairo_fill(cr);
        break;
    case SHIELD:
        cairo_move_to(cr, 9, 1.5);
        cairo_line_to(cr, 15.5, 4);
        cairo_curve_to(cr, 16, 11, 14, 14, 9, 16.5);
        cairo_curve_to(cr, 4, 14, 2, 11, 2.5, 4);
        cairo_close_path(cr);
        cairo_move_to(cr, 6, 8);
        cairo_line_to(cr, 8, 10);
        cairo_line_to(cr, 12, 6);
        break;
    case LOCK:
    case UNLOCK:
        cairo_rectangle(cr, 3, 8, 12, 8);
        cairo_move_to(cr, 5.5, 8);
        cairo_arc(cr, 9, 5, 3.5, M_PI, 2 * M_PI);
        if (GPOINTER_TO_INT(data) == LOCK)
            cairo_line_to(cr, 12.5, 8);
        cairo_move_to(cr, 9, 11.5);
        cairo_line_to(cr, 9, 12.7);
        break;
    }
    cairo_stroke(cr);
}
static GtkWidget *glyph(Glyph symbol) {
    GtkWidget *area = gtk_drawing_area_new();
    gtk_widget_set_size_request(area, 18, 18);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(area), paint, GINT_TO_POINTER(symbol), NULL);
    return area;
}
static void describe(GtkWidget *widget, const char *label) {
    gtk_widget_set_tooltip_text(widget, label);
    gtk_accessible_update_property(GTK_ACCESSIBLE(widget), GTK_ACCESSIBLE_PROPERTY_LABEL, label, -1);
}
static GtkWidget *control(GtkBox *parent, const char *label, Glyph symbol, GCallback action,
                          gpointer data) {
    GtkWidget *button = gtk_button_new();
    gtk_button_set_child(GTK_BUTTON(button), glyph(symbol));
    describe(button, label);
    gtk_widget_set_valign(button, GTK_ALIGN_CENTER);
    g_signal_connect_swapped(button, "clicked", action, data);
    gtk_box_append(parent, button);
    return button;
}
static void maximize(GtkWindow *owner) {
    if (gtk_window_is_maximized(owner))
        gtk_window_unmaximize(owner);
    else
        gtk_window_maximize(owner);
}
static void sync_size(GtkWindow *owner, GParamSpec *spec, GtkWidget *button) {
    gboolean max = gtk_window_is_maximized(owner);
    describe(button, max ? "Restaurer la fenêtre" : "Agrandir");
    gtk_button_set_child(GTK_BUTTON(button), glyph(max ? RESTORE : MAXIMIZE));
}
static void use_embedded_icon(GtkWindow *owner, GdkPaintable *mark) {
    GtkNative *native = GTK_NATIVE(owner);
    GskRenderer *renderer = gtk_native_get_renderer(native);
    if (!renderer)
        return;
    GtkSnapshot *snapshot = gtk_snapshot_new();
    gdk_paintable_snapshot(mark, snapshot, 128, 128);
    g_autoptr(GskRenderNode) node = gtk_snapshot_free_to_node(snapshot);
    if (!node)
        return;
    g_autoptr(GdkTexture) icon = gsk_renderer_render_texture(renderer, node, NULL);
    if (!icon)
        return;
    GList icons = {.data = icon};
    gdk_toplevel_set_icon_list(GDK_TOPLEVEL(gtk_native_get_surface(native)), &icons);
}
static GtkWidget *logo(GtkWindow *owner, int size) {
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(owner));
    GdkPaintable *mark = g_object_get_data(G_OBJECT(display), "gcd-logo");
    GtkWidget *image = mark ? gtk_image_new_from_paintable(mark)
                            : gtk_image_new_from_icon_name(GCD_APP_ID);
    gtk_image_set_pixel_size(GTK_IMAGE(image), size);
    // The standalone launcher does not install a desktop icon.
    if (mark && !gtk_icon_theme_has_icon(gtk_icon_theme_get_for_display(display), GCD_APP_ID))
        g_signal_connect_object(owner, "realize", G_CALLBACK(use_embedded_icon), mark, G_CONNECT_AFTER);
    return image;
}
static void choose(gpointer data) { select_tab(GPOINTER_TO_INT(data)); }
static void session_action(void) {
    if (is_locked)
        select_tab(1);
    else
        lock_session();
}
void gcd_header_state(gboolean locked, gboolean busy, gboolean suspended) {
    is_locked = locked && !suspended;
    for (int i = 0; i < NAV_COUNT; i++)
        gtk_widget_set_sensitive(tabs[i], !busy && !suspended);
    gtk_widget_set_sensitive(lock_button, !is_locked || !busy);
    if (suspended)
        gtk_widget_add_css_class(lock_button, "paused");
    else
        gtk_widget_remove_css_class(lock_button, "paused");
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(lock_symbol), paint,
                                   GINT_TO_POINTER(locked ? LOCK : UNLOCK), NULL);
    describe(lock_button, suspended ? "Tout verrouiller (Ctrl + L)"
                                    : locked ? "Ouvrir les trousseaux" : "Verrouiller (Ctrl + L)");
}
void gcd_header_tab(int index) {
    for (int i = 0; i < PAGE_COUNT; i++) {
        if (i == index)
            gtk_widget_add_css_class(tabs[i], "selected");
        else
            gtk_widget_remove_css_class(tabs[i], "selected");
        gtk_accessible_update_state(
            GTK_ACCESSIBLE(tabs[i]), GTK_ACCESSIBLE_STATE_PRESSED,
            i == index ? GTK_ACCESSIBLE_TRISTATE_TRUE : GTK_ACCESSIBLE_TRISTATE_FALSE, -1);
    }
}
// Driven only by the native shell. The page has no setter for this control.
void gcd_header_network(int level, const char *label, const char *detail) {
    const char *colors[] = {"checking", "isolated", "partial", "unavailable"};
    const char *marks[] = {"○", "●", "▲", "✕"};
    if (!network_button || level < 0 || level > 3)
        return;
    for (int i = 0; i < 4; i++) {
        gtk_widget_remove_css_class(network_dot, colors[i]);
        gtk_widget_remove_css_class(network_title, colors[i]);
    }
    gtk_widget_add_css_class(network_dot, colors[level]);
    gtk_widget_add_css_class(network_title, colors[level]);
    gtk_label_set_text(GTK_LABEL(network_dot), marks[level]);
    gtk_label_set_text(GTK_LABEL(network_label), label);
    gtk_label_set_text(GTK_LABEL(network_title), label);
    gtk_label_set_text(GTK_LABEL(network_detail), detail);
    g_autofree char *tip = g_strdup_printf("%s\n\n%s", label, detail);
    gtk_widget_set_tooltip_text(network_button, tip);
    gtk_accessible_update_property(GTK_ACCESSIBLE(network_button), GTK_ACCESSIBLE_PROPERTY_LABEL, label,
                                   GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, detail, -1);
}
static GtkWidget *network_control(void) {
    network_button = gtk_menu_button_new();
    gtk_widget_add_css_class(network_button, "network");
    gtk_widget_set_margin_end(network_button, 4);
    GtkWidget *item = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 7);
    network_dot = gtk_label_new(NULL);
    network_label = gtk_label_new(NULL);
    gtk_widget_set_visible(network_label, FALSE);
    gtk_widget_add_css_class(network_dot, "indicator");
    gtk_widget_add_css_class(network_label, "caption-status");
    gtk_box_append(GTK_BOX(item), network_dot);
    gtk_box_append(GTK_BOX(item), network_label);
    gtk_menu_button_set_child(GTK_MENU_BUTTON(network_button), item);

    GtkWidget *popover = gtk_popover_new();
    gtk_widget_add_css_class(popover, "network-card");
    GtkWidget *card = gtk_box_new(GTK_ORIENTATION_VERTICAL, 9);
    gtk_widget_set_margin_start(card, 10);
    gtk_widget_set_margin_end(card, 10);
    gtk_widget_set_margin_top(card, 8);
    gtk_widget_set_margin_bottom(card, 8);
    network_title = gtk_label_new(NULL);
    network_detail = gtk_label_new(NULL);
    gtk_label_set_xalign(GTK_LABEL(network_title), 0);
    gtk_label_set_xalign(GTK_LABEL(network_detail), 0);
    gtk_widget_add_css_class(network_title, "network-heading");
    gtk_widget_add_css_class(network_detail, "network-body");
    gtk_label_set_wrap(GTK_LABEL(network_detail), TRUE);
    gtk_label_set_max_width_chars(GTK_LABEL(network_detail), 48);
    gtk_box_append(GTK_BOX(card), network_title);
    gtk_box_append(GTK_BOX(card), network_detail);
    gtk_popover_set_child(GTK_POPOVER(popover), card);
    gtk_menu_button_set_popover(GTK_MENU_BUTTON(network_button), popover);
    gcd_header_network(0, "Traitement local", "Vérification des protections réseau en cours.");
    return network_button;
}
static void resize(GdkSurface *surface, int w, int h, GtkWidget *frame) {
    gtk_widget_set_visible(brand, w >= 700);
    gtk_widget_set_visible(network_label, w >= 1110);
    for (int i = 0; i < NAV_COUNT; i++)
        gtk_widget_set_visible(labels[i], w >= 990);
    if (w < 990)
        gtk_widget_add_css_class(frame, "compact");
    else
        gtk_widget_remove_css_class(frame, "compact");
}
static void realized(GtkWidget *win, GtkWidget *frame) {
    GdkSurface *surface = gtk_native_get_surface(GTK_NATIVE(win));
    g_signal_connect_object(surface, "layout", G_CALLBACK(resize), frame, 0);
}
void gcd_titlebar(GtkWindow *owner, const char *subtitle) {
    gboolean desktop = subtitle == NULL;
    GtkWidget *handle = gtk_window_handle_new();
    GtkWidget *center = gtk_center_box_new();
    GtkBox *left = GTK_BOX(gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10));
    GtkBox *right = GTK_BOX(gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 3));
    gtk_widget_add_css_class(GTK_WIDGET(owner), "gen-cypher-desktop");
    gtk_widget_add_css_class(handle, "gcd-frame");
    gtk_widget_set_valign(GTK_WIDGET(right), GTK_ALIGN_CENTER);
    gtk_window_handle_set_child(GTK_WINDOW_HANDLE(handle), center);
    gtk_center_box_set_start_widget(GTK_CENTER_BOX(center), GTK_WIDGET(left));
    gtk_center_box_set_end_widget(GTK_CENTER_BOX(center), GTK_WIDGET(right));
    gtk_box_append(left, logo(owner, desktop ? 34 : 24));
    GtkWidget *title = gtk_label_new(desktop ? "Gen-Cypher" : subtitle);
    gtk_widget_add_css_class(title, desktop ? "product" : "caption");
    gtk_box_append(left, title);
    if (desktop) {
        gtk_widget_add_css_class(handle, "desktop");
        brand = title;
        GtkBox *nav = GTK_BOX(gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 5));
        gtk_widget_set_valign(GTK_WIDGET(nav), GTK_ALIGN_CENTER);
        gtk_center_box_set_center_widget(GTK_CENTER_BOX(center), GTK_WIDGET(nav));
        const char *titles[] = {"Atelier", "Trousseaux", "Sécurité", "Profils"};
        const Glyph symbols[] = {FILES, KEY, SHIELD, PROFILE};
        for (int i = 0; i < NAV_COUNT; i++) {
            GtkBox *item = GTK_BOX(gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 9));
            gtk_box_append(item, glyph(symbols[i]));
            labels[i] = gtk_label_new(titles[i]);
            gtk_box_append(item, labels[i]);
            tabs[i] = gtk_button_new();
            gtk_button_set_child(GTK_BUTTON(tabs[i]), GTK_WIDGET(item));
            gtk_widget_add_css_class(tabs[i], "tab");
            if (i == PROFILES_ACTION)
                gtk_widget_add_css_class(tabs[i], "profiles");
            describe(tabs[i], titles[i]);
            g_autofree char *tip = g_strdup_printf("%s (Ctrl + %d)", titles[i], i + 1);
            gtk_widget_set_tooltip_text(tabs[i], tip);
            g_signal_connect_swapped(tabs[i], "clicked", G_CALLBACK(choose), GINT_TO_POINTER(i));
            gtk_box_append(nav, tabs[i]);
        }
        gtk_box_append(right, network_control());
        lock_button = control(right, "Trousseaux", LOCK, G_CALLBACK(session_action), NULL);
        lock_symbol = gtk_button_get_child(GTK_BUTTON(lock_button));
        gtk_widget_add_css_class(lock_button, "session");
        gtk_box_append(right, gtk_separator_new(GTK_ORIENTATION_VERTICAL));
        gcd_header_tab(0);
        gcd_header_state(TRUE, TRUE, FALSE);
        g_signal_connect(owner, "realize", G_CALLBACK(realized), handle);
    }
    if (gtk_window_get_resizable(owner)) {
        control(right, "Réduire", MINIMIZE, G_CALLBACK(gtk_window_minimize), owner);
        GtkWidget *button = control(right, "Agrandir", MAXIMIZE, G_CALLBACK(maximize), owner);
        g_signal_connect_object(owner, "notify::maximized", G_CALLBACK(sync_size), button, 0);
    }
    GtkWidget *close = control(right, "Fermer", CLOSE, G_CALLBACK(gtk_window_close), owner);
    gtk_widget_add_css_class(close, "close");
    gtk_window_set_titlebar(owner, handle);
}
void gcd_main_header(GtkWindow *owner, void (*navigate)(int), void (*lock)(void)) {
    select_tab = navigate;
    lock_session = lock;
    gcd_titlebar(owner, NULL);
}
