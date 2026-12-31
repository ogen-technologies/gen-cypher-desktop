#pragma once
#include <gtk/gtk.h>
#include <poppler.h>

// Each viewer process owns one document. Nothing selected crosses the engine IPC.
void gcd_selection_init(GtkWidget *view, GtkBox *toolbar, GtkBox *layout, PopplerDocument *pdf,
                        const char *text, gsize length);
void gcd_selection_visible(gboolean visible);
void gcd_selection_private_controls(GtkBox *actions);
void gcd_selection_page(int index, double scale);
void gcd_selection_draw(PopplerPage *page, cairo_t *cr);
gboolean gcd_selection_key(guint key, GdkModifierType modifiers);
void gcd_selection_close(void);
