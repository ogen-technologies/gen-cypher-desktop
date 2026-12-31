#pragma once
#include <gtk/gtk.h>

// Each process creates its own frame. GTK handles title-bar gestures and resize edges.
gboolean gcd_init_gtk(void);
void gcd_frame_style(void);
void gcd_titlebar(GtkWindow *owner, const char *subtitle);
void gcd_main_header(GtkWindow *owner, void (*navigate)(int), void (*lock)(void));
void gcd_header_tab(int index);
void gcd_header_network(int level, const char *label, const char *detail);
void gcd_dialog_lock_shortcut(GtkWindow *dialog);
void gcd_header_state(gboolean locked, gboolean busy, gboolean suspended);
