#include "selection.h"
#include "contract.h"
#include "header.h"
#include <glib-unix.h>
#include <sys/socket.h>
#include <string.h>

// The viewer is single-use. The document and widgets belong to viewer.c.
static GMainLoop *direct_loop;
static GtkWidget *view, *copy, *copy_all, *clear, *status;
static GtkTextBuffer *buffer;
static GdkClipboard *clipboard;
static GdkContentProvider *offer;
static guint expires, extracting;
static gulong changed;
static guint64 clipboard_version, starting_version;
static PopplerDocument *document;
static PopplerRectangle area;
static int page_index, next_page;
static double scale;
static gboolean selected, entire, allowed, visible;
// Borrow the viewer's zeroizing Rust buffer for this single modal lifetime.
// Copying the whole text never requires putting it in a GTK text buffer.
static const char *source_text;
static gsize source_length;
static GString *pages;

static void inform(const char *text) {
    if (status)
        gtk_label_set_text(GTK_LABEL(status), text);
}
static void wipe(gpointer data) {
    char *text = data;
    if (text) {
        explicit_bzero(text, strlen(text));
        g_free(text);
    }
}
static void reset_offer(void) {
    g_clear_handle_id(&expires, g_source_remove);
    if (direct_loop && offer)
        g_main_loop_quit(direct_loop);
    g_clear_object(&offer);
    if (clear)
        gtk_widget_set_sensitive(clear, FALSE);
}
static void owner_changed(GdkClipboard *cb, gpointer data) {
    clipboard_version++;
    if (offer && gdk_clipboard_get_content(cb) != offer) {
        reset_offer();
        inform("La copie a été remplacée.");
    }
}
static void release_offer(void) {
    // Never read clipboard contents, or clear a more recent copy from another app.
    gboolean ours = offer && gdk_clipboard_get_content(clipboard) == offer;
    reset_offer();
    if (ours)
        inform(gdk_clipboard_set_content(clipboard, NULL) ? "Copie retirée du presse-papiers."
                                                        : "Impossible de retirer la copie.");
}
static gboolean expire(gpointer data) {
    expires = 0;
    release_offer();
    return G_SOURCE_REMOVE;
}
static void clear_clicked(GtkButton *button, gpointer data) { release_offer(); }

static void publish(char *text, gboolean all) {
    if (!text || !*text) {
        wipe(text);
        inform("Aucun texte à copier.");
        return;
    }
    gsize len = strlen(text);
    if (len > GCD_COPY_LIMIT || !g_utf8_validate(text, len, NULL)) {
        wipe(text);
        inform("Copie impossible. Sélectionnez un extrait plus court.");
        return;
    }
    // A single, wipe-on-release plain text payload. No GTK buffer, HTML or file link.
    // The password manager hint is advisory and not honored by every desktop.
    g_autoptr(GBytes) bytes = g_bytes_new_with_free_func(text, len, wipe, text);
    g_autoptr(GBytes) secret = g_bytes_new_static("secret", 6);
    GdkContentProvider *formats[] = {
        gdk_content_provider_new_for_bytes("text/plain;charset=utf-8", bytes),
        gdk_content_provider_new_for_bytes("text/plain", bytes),
        gdk_content_provider_new_for_bytes("x-kde-passwordManagerHint", secret),
    };
    GdkContentProvider *next = gdk_content_provider_new_union(formats, G_N_ELEMENTS(formats));
    if (!gdk_clipboard_set_content(clipboard, next) || gdk_clipboard_get_content(clipboard) != next) {
        g_object_unref(next);
        inform("Le presse-papiers est indisponible.");
        return;
    }
    reset_offer();
    offer = next;
    expires = g_timeout_add(GCD_COPY_LIFETIME_MS, expire, NULL);
    if (clear)
        gtk_widget_set_sensitive(clear, TRUE);
    inform(all ? "Document copié · Retrait sous 30 s." : "Extrait copié · Retrait sous 30 s.");
}

static void refresh(void) {
    if (buffer)
        selected = gtk_text_buffer_get_has_selection(buffer);
    gtk_widget_set_sensitive(copy, visible && allowed && selected && !extracting);
    gtk_widget_set_sensitive(copy_all, allowed && !extracting &&
                             (!buffer || source_length > 0));
}
static void selection_changed(GtkTextBuffer *text, GParamSpec *pspec, gpointer data) {
    refresh();
    if (visible && !offer)
        inform(selected ? "Sélection prête · Ctrl + C" : "Tout sélectionner · Ctrl + A");
}

// Extract one page at a time so that lock, cancellation and the heartbeat remain responsive.
static void discard_pages(void) {
    if (pages) {
        wipe(g_string_free(pages, FALSE));
        pages = NULL;
    }
}
static gboolean append_page(GString *result, PopplerPage *page) {
    char *text = poppler_page_get_text(page);
    if (!text)
        return FALSE;
    gsize len = strlen(text);
    gboolean fits = !len || (len <= GCD_COPY_LIMIT && result->len + len + (result->len > 0) <= GCD_COPY_LIMIT &&
                              g_utf8_validate(text, len, NULL));
    if (fits && len) {
        if (result->len)
            g_string_append_c(result, '\n');
        g_string_append_len(result, text, len);
    }
    wipe(text);
    return fits;
}
static gboolean extract_page(gpointer data) {
    if (starting_version != clipboard_version ||
        !gtk_window_is_active(GTK_WINDOW(gtk_widget_get_root(view)))) {
        inform("Copie annulée. La fenêtre ou le presse-papiers a changé.");
    } else {
        g_autoptr(PopplerPage) page = poppler_document_get_page(document, next_page++);
        if (!page) {
            inform("Page illisible. Copie annulée.");
        } else {
            gboolean fits = append_page(pages, page);
            if (!fits)
                inform("Texte trop long ou illisible. Sélectionnez un extrait.");
            else if (next_page < poppler_document_get_n_pages(document))
                return G_SOURCE_CONTINUE;
            else {
                publish(g_string_free(pages, FALSE), TRUE);
                pages = NULL;
            }
        }
    }
    discard_pages();
    extracting = 0;
    refresh();
    return G_SOURCE_REMOVE;
}
static void copy_document(gboolean all) {
    if (!allowed || extracting || (!all && (!visible || !selected)))
        return;
    if (buffer) {
        if (all) {
            if (source_length > GCD_COPY_LIMIT)
                inform("Texte supérieur à 8 Mio. Dévoilez et sélectionnez un extrait.");
            else
                publish(g_strndup(source_text, source_length), TRUE);
            return;
        }
        GtkTextIter a, b;
        if (gtk_text_buffer_get_selection_bounds(buffer, &a, &b))
            publish(gtk_text_buffer_get_text(buffer, &a, &b, FALSE), FALSE);
    } else if (all || entire) {
        next_page = 0;
        starting_version = clipboard_version;
        // Reserve once so an expanding buffer cannot leave discarded plaintext behind.
        pages = g_string_sized_new(GCD_COPY_LIMIT);
        extracting = g_idle_add(extract_page, NULL);
        inform("Extraction du texte du PDF…");
        refresh();
    } else {
        g_autoptr(PopplerPage) page = poppler_document_get_page(document, page_index);
        if (page)
            publish(poppler_page_get_selected_text(page, POPPLER_SELECTION_GLYPH, &area), FALSE);
    }
}
static void copy_clicked(GtkButton *button, gpointer data) {
    copy_document(GTK_WIDGET(button) == copy_all);
}
static void text_copy(GtkTextView *self, gpointer data) {
    g_signal_stop_emission_by_name(self, "copy-clipboard");
    copy_document(FALSE);
}
static void prevent_cut(GtkTextView *self, gpointer data) {
    g_signal_stop_emission_by_name(self, "cut-clipboard");
}
// GtkTextView registers the buffer with PRIMARY on realization. Detach it until
// unrealization, then balance GTK's removal with an empty selection.
static void private_selection(GtkWidget *widget, gpointer data) {
    gtk_text_buffer_remove_selection_clipboard(buffer, gtk_widget_get_primary_clipboard(widget));
}
static void end_selection(GtkWidget *widget, gpointer data) {
    GtkTextIter start;
    gtk_text_buffer_get_start_iter(buffer, &start);
    gtk_text_buffer_place_cursor(buffer, &start);
    gtk_text_buffer_add_selection_clipboard(buffer, gtk_widget_get_primary_clipboard(widget));
}
// Pressing on selected text starts a fresh selection, never an outbound drag.
static gboolean restart_selection(GtkEventControllerLegacy *controller, GdkEvent *event, gpointer data) {
    GdkEventType type = gdk_event_get_event_type(event);
    if (selected && (type == GDK_TOUCH_BEGIN ||
                     (type == GDK_BUTTON_PRESS && gdk_button_event_get_button(event) == 1)) &&
        !(gdk_event_get_modifier_state(event) & GDK_SHIFT_MASK)) {
        GtkTextIter it;
        gtk_text_buffer_get_iter_at_mark(buffer, &it, gtk_text_buffer_get_insert(buffer));
        gtk_text_buffer_place_cursor(buffer, &it);
    }
    return FALSE;
}

static void drag_begin(GtkGestureDrag *gesture, double x, double y, gpointer data) {
    selected = entire = FALSE;
    area = (PopplerRectangle){x / scale, y / scale, x / scale, y / scale};
    refresh();
    gtk_widget_queue_draw(view);
}
static void drag_move(GtkGestureDrag *gesture, double dx, double dy, gpointer data) {
    area.x2 = area.x1 + dx / scale;
    area.y2 = area.y1 + dy / scale;
    selected = dx * dx + dy * dy > 4;
    refresh();
    gtk_widget_queue_draw(view);
}
static void drag_end(GtkGestureDrag *gesture, double dx, double dy, gpointer data) {
    drag_move(gesture, dx, dy, data);
    if (selected) {
        g_autoptr(PopplerPage) page = poppler_document_get_page(document, page_index);
        cairo_region_t *region = page ? poppler_page_get_selected_region(
            page, 1, POPPLER_SELECTION_GLYPH, &area) : NULL;
        selected = region && !cairo_region_is_empty(region);
        if (region)
            cairo_region_destroy(region);
        if (!selected)
            inform("Aucun texte sélectionnable dans cette zone.");
        else if (!offer)
            inform("Sélection prête · Ctrl + C");
        refresh();
    }
}
void gcd_selection_page(int index, double zoom) {
    if (allowed && page_index != index && !entire) {
        selected = FALSE;
        refresh();
        if (!offer && !extracting)
            inform("Tout sélectionner · Ctrl + A");
    }
    page_index = index;
    scale = zoom;
}
void gcd_selection_draw(PopplerPage *page, cairo_t *cr) {
    if (!selected || !allowed)
        return;
    PopplerRectangle rect = area;
    if (entire) {
        rect = (PopplerRectangle){0};
        poppler_page_get_size(page, &rect.x2, &rect.y2);
    }
    cairo_region_t *region = poppler_page_get_selected_region(page, 1, POPPLER_SELECTION_GLYPH, &rect);
    if (!region)
        return;
    cairo_save(cr);
    cairo_set_source_rgba(cr, 0.1, 0.48, 0.95, 0.37);
    gdk_cairo_region(cr, region);
    cairo_fill(cr);
    cairo_restore(cr);
    cairo_region_destroy(region);
}

gboolean gcd_selection_key(guint key, GdkModifierType modifiers) {
    if (!view || !allowed)
        return FALSE;
    GdkModifierType mods = modifiers & gtk_accelerator_get_default_mod_mask();
    guint lower = gdk_keyval_to_lower(key);
    if (mods == (GDK_CONTROL_MASK | GDK_SHIFT_MASK) && lower == GDK_KEY_c) {
        copy_document(TRUE);
        return TRUE;
    }
    if (!visible || mods != GDK_CONTROL_MASK)
        return FALSE;
    if (lower == GDK_KEY_c || lower == GDK_KEY_Insert) {
        copy_document(FALSE);
        return TRUE;
    }
    if (lower == GDK_KEY_a) {
        gtk_widget_grab_focus(view);
        if (buffer) {
            GtkTextIter start, end;
            gtk_text_buffer_get_bounds(buffer, &start, &end);
            gtk_text_buffer_select_range(buffer, &end, &start);
        } else {
            entire = selected = TRUE;
            inform("Tout le PDF est sélectionné.");
            refresh();
            gtk_widget_queue_draw(view);
        }
        return TRUE;
    }
    return FALSE;
}

static GtkWidget *control(GtkBox *row, const char *label, const char *help, GCallback action) {
    GtkWidget *b = gtk_button_new_with_label(label);
    gtk_widget_set_tooltip_text(b, help);
    gtk_box_append(row, b);
    g_signal_connect(b, "clicked", action, NULL);
    return b;
}

static void private_copy(GtkButton *button, gpointer data) { copy_document(TRUE); }

void gcd_selection_private_controls(GtkBox *actions) {
    if (!allowed)
        return;
    GtkWidget *all = control(actions, "Copier tout", "Copier tout le texte sans l’afficher (Ctrl + Maj + C)",
                             G_CALLBACK(private_copy));
    g_object_bind_property(copy_all, "sensitive", all, "sensitive", G_BINDING_SYNC_CREATE);
}

void gcd_selection_visible(gboolean show) {
    if (!allowed)
        return;
    visible = show;
    entire = selected = FALSE;
    if (buffer) {
        gtk_text_buffer_set_text(buffer, show ? source_text : "", show ? (int)source_length : 0);
        GtkTextIter start;
        gtk_text_buffer_get_start_iter(buffer, &start);
        gtk_text_buffer_place_cursor(buffer, &start);
    }
    refresh();
    if (!offer && !extracting)
        inform(show ? "Tout sélectionner · Ctrl + A" : "Copier tout · Ctrl + Maj + C");
}

void gcd_selection_init(GtkWidget *widget, GtkBox *bar, GtkBox *layout, PopplerDocument *pdf,
                        const char *text, gsize length) {
    view = widget;
    source_text = text;
    source_length = length;
    document = pdf;
    allowed = !pdf || (poppler_document_get_permissions(pdf) & POPPLER_PERMISSIONS_OK_TO_COPY);
    if (!allowed) {
        gtk_box_append(bar, gtk_label_new("Copie interdite par ce PDF"));
        return;
    }
    if (pdf) {
        gtk_widget_set_focusable(view, TRUE);
        gtk_widget_set_cursor_from_name(view, "text");
        GtkGesture *drag = gtk_gesture_drag_new();
        g_signal_connect(drag, "drag-begin", G_CALLBACK(drag_begin), NULL);
        g_signal_connect(drag, "drag-update", G_CALLBACK(drag_move), NULL);
        g_signal_connect(drag, "drag-end", G_CALLBACK(drag_end), NULL);
        gtk_widget_add_controller(view, GTK_EVENT_CONTROLLER(drag));
    } else {
        buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(view));
        g_signal_connect_after(view, "realize", G_CALLBACK(private_selection), NULL);
        g_signal_connect(view, "unrealize", G_CALLBACK(end_selection), NULL);
        g_signal_connect(view, "copy-clipboard", G_CALLBACK(text_copy), NULL);
        g_signal_connect(view, "cut-clipboard", G_CALLBACK(prevent_cut), NULL);
        g_signal_connect(buffer, "notify::has-selection", G_CALLBACK(selection_changed), NULL);
        GtkEventController *pointer = gtk_event_controller_legacy_new();
        gtk_event_controller_set_propagation_phase(pointer, GTK_PHASE_CAPTURE);
        g_signal_connect(pointer, "event", G_CALLBACK(restart_selection), NULL);
        gtk_widget_add_controller(view, pointer);
    }
    clipboard = gtk_widget_get_clipboard(widget);
    changed = g_signal_connect(clipboard, "changed", G_CALLBACK(owner_changed), NULL);
    copy = control(bar, "Copier", "Copier la sélection (Ctrl + C)", G_CALLBACK(copy_clicked));
    copy_all = control(bar, "Copier tout", "Copier tout le texte (Ctrl + Maj + C)",
                       G_CALLBACK(copy_clicked));
    gtk_widget_add_css_class(copy, "copy");
    GtkWidget *footer = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
    gtk_widget_add_css_class(footer, "copy-footer");
    status = gtk_label_new("Tout sélectionner · Ctrl + A");
    gtk_label_set_wrap(GTK_LABEL(status), TRUE);
    gtk_label_set_xalign(GTK_LABEL(status), 0);
    gtk_widget_set_hexpand(status, TRUE);
    GtkWidget *notice = gtk_label_new("Presse-papiers partagé · L’historique peut conserver le texte.");
    gtk_widget_add_css_class(notice, "clipboard-note");
    gtk_label_set_wrap(GTK_LABEL(notice), TRUE);
    gtk_label_set_xalign(GTK_LABEL(notice), 0);
    gtk_box_append(GTK_BOX(footer), status);
    gtk_box_append(GTK_BOX(footer), notice);
    clear = control(GTK_BOX(footer), "Effacer", "Retirer cette copie du presse-papiers",
                    G_CALLBACK(clear_clicked));
    gtk_widget_add_css_class(clear, "erase");
    if (clear)
        gtk_widget_set_sensitive(clear, FALSE);
    gtk_box_append(layout, footer);
    refresh();
}
void gcd_selection_close(void) {
    if (!view || !allowed)
        return;
    allowed = visible = FALSE;
    source_text = NULL;
    source_length = 0;
    g_clear_handle_id(&extracting, g_source_remove);
    discard_pages();
    g_signal_handler_disconnect(clipboard, changed);
    release_offer();
    if (buffer) {
        g_signal_handlers_disconnect_by_func(buffer, selection_changed, NULL);
        gtk_text_buffer_set_text(buffer, "", 0);
    }
}

// Direct copies use a single-purpose GTK owner. Only a native button press
// followed by authorization from the engine can place data on CLIPBOARD.
static char *pending_text;
static GtkWindow *confirmation;
static gboolean signal_engine(char signal) {
    return send(0, &signal, 1, MSG_NOSIGNAL | MSG_DONTWAIT) == 1;
}
static gboolean engine_closed(gint fd, GIOCondition condition, gpointer data) {
    g_main_loop_quit(direct_loop);
    return G_SOURCE_CONTINUE;
}
static gboolean keep_alive(gpointer data) {
    if (!offer && !signal_engine('H'))
        g_main_loop_quit(direct_loop);
    return G_SOURCE_CONTINUE;
}
static gboolean decline(GtkWindow *window, gpointer data) {
    signal_engine('C');
    g_main_loop_quit(direct_loop);
    return TRUE;
}
static void cancel_copy(GtkButton *button, gpointer data) { decline(confirmation, NULL); }
static gboolean direct_key(GtkEventControllerKey *keys, guint key, guint code,
                           GdkModifierType modifiers, gpointer data) {
    if (key == GDK_KEY_Escape)
        return decline(confirmation, NULL);
    if ((modifiers & GDK_CONTROL_MASK) && gdk_keyval_to_lower(key) == GDK_KEY_l) {
        signal_engine('L');
        g_main_loop_quit(direct_loop);
        return TRUE;
    }
    return FALSE;
}
static void confirm_copy(GtkButton *button, gpointer data) {
    char reply = 0;
    if (!pending_text || !signal_engine('Y') || recv(0, &reply, 1, 0) != 1 || reply != 'Y') {
        g_main_loop_quit(direct_loop);
        return;
    }
    publish(g_steal_pointer(&pending_text), TRUE);
    if (!signal_engine(offer ? 'D' : 'E') || !offer)
        g_main_loop_quit(direct_loop);
    gtk_widget_set_visible(GTK_WIDGET(confirmation), FALSE);
}
static char *pdf_text(unsigned char *data, guint64 len) {
    g_autoptr(GBytes) bytes = g_bytes_new_static(data, len);
    g_autoptr(PopplerDocument) pdf = poppler_document_new_from_bytes(bytes, NULL, NULL);
    if (!pdf || !(poppler_document_get_permissions(pdf) & POPPLER_PERMISSIONS_OK_TO_COPY))
        return NULL;
    GString *result = g_string_sized_new(GCD_COPY_LIMIT);
    int count = poppler_document_get_n_pages(pdf);
    for (int i = 0; i < count; i++) {
        g_autoptr(PopplerPage) page = poppler_document_get_page(pdf, i);
        if (!page || !append_page(result, page)) {
            wipe(g_string_free(result, FALSE));
            return NULL;
        }
    }
    return g_string_free(result, FALSE);
}
static GtkWidget *paragraph(GtkBox *box, const char *text) {
    GtkWidget *label = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(label), 0);
    gtk_label_set_wrap(GTK_LABEL(label), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(label), PANGO_WRAP_WORD_CHAR);
    gtk_label_set_max_width_chars(GTK_LABEL(label), 53);
    gtk_box_append(box, label);
    return label;
}
int gcd_copy_document(int format, unsigned char *data, uint64_t len, const char *name) {
    if (format == GCD_COPY_PDF)
        pending_text = pdf_text(data, len);
    else if (format == GCD_COPY_TEXT && len <= GCD_COPY_LIMIT && g_utf8_validate((char *)data, len, NULL))
        pending_text = g_strndup((char *)data, len);
    explicit_bzero(data, len);
    if (!pending_text || !*pending_text) {
        wipe(pending_text);
        signal_engine('E');
        return 1;
    }
    confirmation = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(confirmation, "Gen-Cypher Desktop · Copier le texte");
    gcd_titlebar(confirmation, "Copier le texte");
    gtk_window_set_default_size(confirmation, 476, -1);
    GtkBox *box = GTK_BOX(gtk_box_new(GTK_ORIENTATION_VERTICAL, 12));
    gtk_window_set_child(confirmation, GTK_WIDGET(box));
    gtk_widget_set_margin_top(GTK_WIDGET(box), 20);
    gtk_widget_set_margin_bottom(GTK_WIDGET(box), 20);
    gtk_widget_set_margin_start(GTK_WIDGET(box), 22);
    gtk_widget_set_margin_end(GTK_WIDGET(box), 22);
    gtk_widget_add_css_class(paragraph(box, format == GCD_COPY_PDF ? "Copier le texte extrait du PDF ?"
                                                                   : "Copier tout le texte ?"), "title-3");
    gtk_widget_add_css_class(paragraph(box, name), "heading");
    paragraph(box, "Ce texte sera accessible aux autres applications pendant 30 secondes. "
                   "L’historique du presse-papiers peut en conserver une copie.");
    GtkBox *actions = GTK_BOX(gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10));
    gtk_widget_set_halign(GTK_WIDGET(actions), GTK_ALIGN_END);
    gtk_widget_set_margin_top(GTK_WIDGET(actions), 6);
    gtk_box_append(box, GTK_WIDGET(actions));
    GtkWidget *cancel = control(actions, "Annuler", "Annuler (Échap)", G_CALLBACK(cancel_copy));
    GtkWidget *accept = control(actions, "Copier le texte", "Copier pendant 30 s", G_CALLBACK(confirm_copy));
    gtk_widget_add_css_class(accept, "copy");
    gtk_window_set_default_widget(confirmation, cancel);
    gtk_window_set_focus(confirmation, cancel);
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(direct_key), NULL);
    gtk_widget_add_controller(GTK_WIDGET(confirmation), keys);
    g_signal_connect(confirmation, "close-request", G_CALLBACK(decline), NULL);
    clipboard = gtk_widget_get_clipboard(GTK_WIDGET(confirmation));
    changed = g_signal_connect(clipboard, "changed", G_CALLBACK(owner_changed), NULL);
    direct_loop = g_main_loop_new(NULL, FALSE);
    guint disconnected = g_unix_fd_add(0, G_IO_IN | G_IO_HUP | G_IO_ERR, engine_closed, NULL);
    guint heartbeat = g_timeout_add_seconds(5, keep_alive, NULL);
    gtk_window_present(confirmation);
    g_main_loop_run(direct_loop);
    g_source_remove(disconnected);
    g_source_remove(heartbeat);
    g_signal_handler_disconnect(clipboard, changed);
    release_offer();
    gdk_display_flush(gtk_widget_get_display(GTK_WIDGET(confirmation)));
    wipe(pending_text);
    gtk_window_destroy(confirmation);
    g_clear_pointer(&direct_loop, g_main_loop_unref);
    return 0;
}
