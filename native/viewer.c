#include <gtk/gtk.h>
#include "header.h"
#include "contract.h"
#include <poppler.h>
#include <gst/gst.h>
#include <gst/app/gstappsrc.h>
#include <gst/app/gstappsink.h>
#include <gst/video/video.h>
#include <math.h>
#include <sys/socket.h>
#include <unistd.h>
#include <string.h>

extern int gcd_restrict_viewer(void);
static GtkWindow *window;
static GtkWidget *content, *caption, *search, *slider, *play, *picture;
static GtkStack *surface;
static GtkBox *bar;
static GMainLoop *loop;
static int kind, failed, page, pages, width, height;
static double zoom = 1;
static PopplerDocument *pdf;
static GstElement *pipeline, *volume, *sink;
static gboolean playing = TRUE;
static void playback(GtkButton *b, gpointer u);
static guint64 offset, total;
static GMutex pos_lock;
// Control events are zero-length ranges on the inherited socket. They
// never carry text, file names or input coordinates.
static void touch(gboolean lock) {
    static gint64 last;
    gint64 now = g_get_monotonic_time();
    if (!lock && now - last < 2 * G_USEC_PER_SEC)
        return;
    guint8 control[GCD_CONTROL_BYTES] = {0};
    control[7] = lock ? GCD_VIEWER_LOCK : GCD_VIEWER_INPUT;
    if (send(0, control, sizeof control, MSG_NOSIGNAL | MSG_DONTWAIT) == sizeof control)
        last = now;
}
// This reports main-loop liveness only. It must never extend the idle deadline.
static gboolean heartbeat(gpointer data) {
    guint8 control[GCD_CONTROL_BYTES] = {0};
    control[7] = GCD_VIEWER_ALIVE;
    send(0, control, sizeof control, MSG_NOSIGNAL | MSG_DONTWAIT);
    return G_SOURCE_CONTINUE;
}
static gboolean activity(GtkEventControllerLegacy *c, GdkEvent *e, gpointer data) {
    GdkEventType t = gdk_event_get_event_type(e);
    if (t == GDK_KEY_PRESS || t == GDK_BUTTON_PRESS || t == GDK_SCROLL || t == GDK_TOUCH_BEGIN)
        touch(FALSE);
    return FALSE;
}
static gboolean quit(GtkWindow *w, gpointer u) {
    if (kind == 3)
        shutdown(0, SHUT_RDWR);
    g_main_loop_quit(loop);
    return TRUE;
}
static void finish(GtkButton *b, gpointer u) { quit(window, NULL); }
static void fullscreen(GtkButton *b, gpointer u) {
    if (gtk_window_is_fullscreen(window))
        gtk_window_unfullscreen(window);
    else
        gtk_window_fullscreen(window);
}
static gboolean key(GtkEventControllerKey *c, guint k, guint code, GdkModifierType mod, gpointer u) {
    if ((mod & GDK_CONTROL_MASK) && gdk_keyval_to_lower(k) == GDK_KEY_l) {
        touch(TRUE);
        return TRUE;
    }
    if (k == GDK_KEY_Escape) {
        finish(NULL, NULL);
        return TRUE;
    }
    if (k == GDK_KEY_F11) {
        fullscreen(NULL, NULL);
        return TRUE;
    }
    if (kind == 3 && k == GDK_KEY_space) {
        playback(NULL, NULL);
        return TRUE;
    }
    return FALSE;
}
static GtkWidget *button(const char *label, GCallback cb, int arg) {
    GtkWidget *b = gtk_button_new_with_label(label);
    g_signal_connect(b, "clicked", cb, GINT_TO_POINTER(arg));
    gtk_box_append(bar, b);
    return b;
}
static void draw_page(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer u) {
    PopplerPage *p = poppler_document_get_page(pdf, page);
    if (!p)
        return;
    cairo_set_source_rgb(cr, 1, 1, 1);
    cairo_paint(cr);
    cairo_scale(cr, zoom, zoom);
    poppler_page_render(p, cr);
    g_object_unref(p);
}
static void resize_content(void) {
    if (kind == 0) {
        GtkTextBuffer *buf = gtk_text_view_get_buffer(GTK_TEXT_VIEW(content));
        GtkTextTag *size = gtk_text_tag_table_lookup(gtk_text_buffer_get_tag_table(buf), "size");
        GtkTextIter a, b;
        gtk_text_buffer_get_bounds(buf, &a, &b);
        g_object_set(size, "size-points", 13 * zoom, NULL);
        gtk_text_buffer_apply_tag(buf, size, &a, &b);
        return;
    }
    if (kind == 2) {
        PopplerPage *p = poppler_document_get_page(pdf, page);
        if (!p) {
            failed = 1;
            quit(NULL, NULL);
            return;
        }
        double w, h;
        poppler_page_get_size(p, &w, &h);
        g_object_unref(p);
        if (!(w > 0 && h > 0 && w < 20000 && h < 20000)) {
            failed = 1;
            quit(NULL, NULL);
            return;
        }
        width = ceil(w);
        height = ceil(h);
        char s[64];
        g_snprintf(s, sizeof s, "%d / %d", page + 1, pages);
        gtk_label_set_text(GTK_LABEL(caption), s);
        gtk_widget_queue_draw(content);
    }
    gtk_widget_set_size_request(content, MAX(1, (int)(width * zoom)), MAX(1, (int)(height * zoom)));
}
static void adjust(GtkButton *b, gpointer v) {
    int a = GPOINTER_TO_INT(v);
    if (abs(a) == 2)
        page = CLAMP(page + a / 2, 0, pages - 1);
    else
        zoom = CLAMP(zoom * (a > 0 ? 1.2 : 1 / 1.2), kind == 0 ? 0.65 : 0.03, 4.0);
    resize_content();
}
static void find_text(GtkWidget *w, gpointer u) {
    const char *q = gtk_editable_get_text(GTK_EDITABLE(search));
    GtkTextBuffer *buf = gtk_text_view_get_buffer(GTK_TEXT_VIEW(content));
    GtkTextIter it, a, b;
    gtk_text_buffer_get_bounds(buf, &a, &b);
    gtk_text_buffer_remove_tag_by_name(buf, "match", &a, &b);
    if (!*q)
        return;
    gtk_text_buffer_get_iter_at_mark(buf, &it, gtk_text_buffer_get_insert(buf));
    for (int i = 0; i < 2; i++) {
        if (gtk_text_iter_forward_search(&it, q, GTK_TEXT_SEARCH_CASE_INSENSITIVE, &a, &b, NULL)) {
            // A real selection would expose document content through X11 PRIMARY.
            gtk_text_buffer_apply_tag_by_name(buf, "match", &a, &b);
            gtk_text_buffer_place_cursor(buf, &b);
            gtk_text_view_scroll_to_iter(GTK_TEXT_VIEW(content), &a, 0.12, FALSE, 0, 0);
            return;
        }
        gtk_text_buffer_get_start_iter(buf, &it);
    }
}
static gboolean exact(void *buf, size_t n) { return recv(0, buf, n, MSG_WAITALL) == (ssize_t)n; }
static void need_data(GstAppSrc *src, guint requested, gpointer u) {
    g_mutex_lock(&pos_lock);
    if (offset >= total) {
        g_mutex_unlock(&pos_lock);
        gst_app_src_end_of_stream(src);
        return;
    }
    guint8 range[GCD_CONTROL_BYTES];
    guint32 n = 0;
    GST_WRITE_UINT64_BE(range, offset);
    GST_WRITE_UINT32_BE(range + 8, 65536);
    if (send(0, range, sizeof range, MSG_NOSIGNAL) != sizeof range || !exact(&n, 4) ||
        !(n = GUINT32_FROM_BE(n)) || n > 65536 || n > total - offset) {
        g_mutex_unlock(&pos_lock);
        gst_app_src_end_of_stream(src);
        return;
    }
    GstBuffer *buf = gst_buffer_new_allocate(NULL, n, NULL);
    GstMapInfo map;
    if (!gst_buffer_map(buf, &map, GST_MAP_WRITE)) {
        gst_buffer_unref(buf);
        g_mutex_unlock(&pos_lock);
        return;
    }
    gboolean ok = exact(map.data, n);
    gst_buffer_unmap(buf, &map);
    GST_BUFFER_OFFSET(buf) = offset;
    offset += n;
    g_mutex_unlock(&pos_lock);
    if (ok)
        gst_app_src_push_buffer(src, buf);
    else {
        gst_buffer_unref(buf);
        gst_app_src_end_of_stream(src);
    }
}
static gboolean seek_data(GstAppSrc *src, guint64 pos, gpointer u) {
    if (pos > total)
        return FALSE;
    g_mutex_lock(&pos_lock);
    offset = pos;
    g_mutex_unlock(&pos_lock);
    return TRUE;
}
static void source_created(GstElement *bin, GstElement *source, gpointer u) {
    if (!GST_IS_APP_SRC(source))
        return;
    gst_app_src_set_size(GST_APP_SRC(source), total);
    gst_app_src_set_stream_type(GST_APP_SRC(source), GST_APP_STREAM_TYPE_SEEKABLE);
    gst_app_src_set_max_bytes(GST_APP_SRC(source), 1024 * 1024);
    g_signal_connect(source, "need-data", G_CALLBACK(need_data), NULL);
    g_signal_connect(source, "seek-data", G_CALLBACK(seek_data), NULL);
}
static void playback(GtkButton *b, gpointer u) {
    playing = !playing;
    gst_element_set_state(pipeline, playing ? GST_STATE_PLAYING : GST_STATE_PAUSED);
    gtk_button_set_label(GTK_BUTTON(play), playing ? "Pause" : "Lecture");
}
static gboolean on_bus(GstBus *bus, GstMessage *m, gpointer u) {
    if (GST_MESSAGE_TYPE(m) == GST_MESSAGE_ERROR) {
        failed = 1;
        quit(NULL, NULL);
    }
    if (GST_MESSAGE_TYPE(m) == GST_MESSAGE_EOS) {
        if (playing)
            playback(NULL, NULL);
        gst_element_seek_simple(pipeline, GST_FORMAT_TIME, GST_SEEK_FLAG_FLUSH, 0);
    }
    return TRUE;
}
static gboolean timer(gpointer ignored) {
    gint64 pos = 0, dur = 0;
    if (gst_element_query_duration(pipeline, GST_FORMAT_TIME, &dur) && dur > 0 &&
        gst_element_query_position(pipeline, GST_FORMAT_TIME, &pos)) {
        gtk_range_set_value(GTK_RANGE(slider), (double)pos / dur);
        char s[64];
        g_snprintf(s, sizeof s, "%ld:%02ld / %ld:%02ld", pos / GST_SECOND / 60, pos / GST_SECOND % 60,
                   dur / GST_SECOND / 60, dur / GST_SECOND % 60);
        gtk_label_set_text(GTK_LABEL(caption), s);
    }
    return TRUE;
}
static gboolean seek(GtkRange *range, GtkScrollType t, double value, gpointer u) {
    gint64 dur = 0;
    if (gst_element_query_duration(pipeline, GST_FORMAT_TIME, &dur) && dur > 0)
        gst_element_seek_simple(pipeline, GST_FORMAT_TIME, GST_SEEK_FLAG_FLUSH | GST_SEEK_FLAG_KEY_UNIT,
                                dur * CLAMP(value, 0, 1));
    return FALSE;
}
static void change_volume(GtkRange *range, gpointer u) {
    g_object_set(volume, "volume", gtk_range_get_value(range), NULL);
}
static void release_frame(gpointer data) {
    gst_video_frame_unmap(data);
    g_free(data);
}
// Pull only the most recent synchronized frame. Keep the mapping alive for
// the lifetime of the GDK texture, including when GTK uses a software renderer.
static gboolean frame_tick(GtkWidget *widget, GdkFrameClock *clock, gpointer u) {
    GstSample *sample = gst_app_sink_try_pull_sample(GST_APP_SINK(sink), 0);
    if (!sample && !playing)
        sample = gst_app_sink_try_pull_preroll(GST_APP_SINK(sink), 0);
    if (!sample)
        return TRUE;
    GstVideoInfo info;
    GstVideoFrame *frame = g_new0(GstVideoFrame, 1);
    if (!gst_video_info_from_caps(&info, gst_sample_get_caps(sample)) ||
        GST_VIDEO_INFO_FORMAT(&info) != GST_VIDEO_FORMAT_RGBA ||
        !gst_video_frame_map(frame, &info, gst_sample_get_buffer(sample), GST_MAP_READ)) {
        g_free(frame);
        gst_sample_unref(sample);
        failed = 1;
        quit(NULL, NULL);
        return FALSE;
    }
    gst_sample_unref(sample);
    int w = GST_VIDEO_FRAME_WIDTH(frame), h = GST_VIDEO_FRAME_HEIGHT(frame);
    int stride = GST_VIDEO_FRAME_PLANE_STRIDE(frame, 0);
    guint8 *plane = GST_VIDEO_FRAME_PLANE_DATA(frame, 0);
    if (w < 1 || h < 1 || w > 8192 || h > 8192 || stride < w * 4 || stride > 65536 ||
        plane != frame->map[0].data || frame->map[0].size < (gsize)stride * h) {
        release_frame(frame);
        failed = 1;
        quit(NULL, NULL);
        return FALSE;
    }
    GBytes *pixels = g_bytes_new_with_free_func(plane, (gsize)stride * h, release_frame, frame);
    GdkTexture *tex = gdk_memory_texture_new(w, h, GDK_MEMORY_R8G8B8A8, pixels, stride);
    gtk_picture_set_paintable(GTK_PICTURE(picture), GDK_PAINTABLE(tex));
    gtk_stack_set_visible_child(surface, picture);
    g_object_unref(tex);
    g_bytes_unref(pixels);
    return TRUE;
}
static int media(GtkWidget *box) {
    pipeline = gst_element_factory_make("playbin3", NULL);
    sink = gst_element_factory_make("appsink", NULL);
    if (!pipeline || !sink)
        return 1;
    GstCaps *caps = gst_caps_from_string(
        "video/"
        "x-raw,format=RGBA,width=(int)[1,8192],height=(int)[1,8192],pixel-aspect-ratio=(fraction)1/1");
    g_object_set(sink, "caps", caps, "max-buffers", 1u, "drop", TRUE, "sync", TRUE, "wait-on-eos",
                 FALSE, "enable-last-sample", FALSE, NULL);
    gst_caps_unref(caps);
    // Video + audio + soft volume only. In particular no download flag,
    // temp-template, external subtitle discovery or persistent buffer.
    g_signal_connect(pipeline, "source-setup", G_CALLBACK(source_created), NULL);
    g_object_set(pipeline, "flags", 1u | 2u | 16u, "uri", "appsrc://", "video-sink", sink, NULL);
    volume = pipeline;
    surface = GTK_STACK(gtk_stack_new());
    GtkWidget *sound = gtk_box_new(GTK_ORIENTATION_VERTICAL, 18);
    gtk_widget_set_valign(sound, GTK_ALIGN_CENTER);
    GtkWidget *icon = gtk_image_new_from_icon_name("audio-x-generic-symbolic");
    gtk_image_set_pixel_size(GTK_IMAGE(icon), 72);
    gtk_box_append(GTK_BOX(sound), icon);
    gtk_box_append(GTK_BOX(sound), gtk_label_new("Lecture en mémoire"));
    gtk_stack_add_child(surface, sound);
    picture = gtk_picture_new();
    gtk_stack_add_child(surface, picture);
    gtk_widget_set_vexpand(GTK_WIDGET(surface), TRUE);
    gtk_box_append(GTK_BOX(box), GTK_WIDGET(surface));
    gtk_widget_add_tick_callback(GTK_WIDGET(surface), frame_tick, NULL, NULL);
    play = button("Pause", G_CALLBACK(playback), 0);
    slider = gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, 0, 1, 0.001);
    gtk_widget_set_hexpand(slider, TRUE);
    gtk_box_append(bar, slider);
    gtk_widget_set_tooltip_text(slider, "Position de lecture");
    g_signal_connect(slider, "change-value", G_CALLBACK(seek), NULL);
    GtkWidget *vol = gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, 0, 1, 0.02);
    gtk_range_set_value(GTK_RANGE(vol), 1);
    gtk_widget_set_size_request(vol, 110, -1);
    gtk_widget_set_tooltip_text(vol, "Volume");
    gtk_box_append(bar, vol);
    g_signal_connect(vol, "value-changed", G_CALLBACK(change_volume), NULL);
    GstBus *bus = gst_element_get_bus(pipeline);
    gst_bus_add_watch(bus, on_bus, NULL);
    gst_object_unref(bus);
    g_timeout_add(450, timer, NULL);
    return gst_element_set_state(pipeline, GST_STATE_PLAYING) == GST_STATE_CHANGE_FAILURE;
}
int gcd_view_init(int k) {
    kind = k;
    g_setenv("GST_REGISTRY_FORK", "no", TRUE);
    g_setenv("GST_PLUGIN_PATH_1_0", "", TRUE);
    g_setenv("GST_PLUGIN_SYSTEM_PATH_1_0", "/usr/lib/x86_64-linux-gnu/gstreamer-1.0", TRUE);
    g_setenv("GST_REGISTRY", "/dev/null", TRUE);
    if (!gtk_init_check())
        return 1;
    g_object_set(gtk_settings_get_default(), "gtk-application-prefer-dark-theme", TRUE, NULL);
    GtkCssProvider *css = gtk_css_provider_new();
    gtk_css_provider_load_from_string(
        css, "window, textview, textview text{background:#0b1422;color:#edf4ff;}"
             "button,entry,searchentry{border-radius:18px;background:#192940;color:#deebff;border:1px "
             "solid #2e4564;box-shadow:none;padding:6px 15px;}"
             "button:hover,button:focus-visible{background:#224063;border-color:#65baff;}"
             "scale highlight{background:#69baff;} scale slider{background:#9cd4ff;border:0;}"
             "stack label,stack image{color:#92cbff;font-size:18px;}");
    gtk_style_context_add_provider_for_display(gdk_display_get_default(), GTK_STYLE_PROVIDER(css),
                                               GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    g_object_unref(css);
    gcd_frame_style();
    if (k == 3 && !gst_init_check(NULL, NULL, NULL))
        return 1;
    return gcd_restrict_viewer();
}
int gcd_view(int k, const unsigned char *data, guint64 len, guint32 w, guint32 h) {
    total = len;
    width = w;
    height = h;
    window = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(window, "Gen-Cypher Desktop · Consultation temporaire");
    gcd_titlebar(window, "Consultation temporaire");
    gtk_window_set_default_size(window, 960, 700);
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_window_set_child(window, box);
    bar = GTK_BOX(gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6));
    gtk_widget_set_margin_start(GTK_WIDGET(bar), 12);
    gtk_widget_set_margin_end(GTK_WIDGET(bar), 12);
    gtk_widget_set_margin_top(GTK_WIDGET(bar), 10);
    gtk_box_append(GTK_BOX(box), GTK_WIDGET(bar));
    caption = gtk_label_new(kind == 3 ? "Chargement…" : "En mémoire");
    gtk_box_append(bar, caption);
    loop = g_main_loop_new(NULL, FALSE);
    if (kind == 3) {
        if (media(box))
            return 1;
    } else {
        GtkWidget *scroll = gtk_scrolled_window_new();
        gtk_widget_set_vexpand(scroll, TRUE);
        gtk_box_append(GTK_BOX(box), scroll);
        if (kind == 0) {
            if (!g_utf8_validate((const char *)data, len, NULL))
                return 1;
            content = gtk_text_view_new();
            GtkTextView *text = GTK_TEXT_VIEW(content);
            gtk_text_view_set_editable(text, FALSE);
            gtk_text_view_set_cursor_visible(text, FALSE);
            gtk_widget_set_can_target(content, FALSE);
            gtk_widget_set_focusable(content, FALSE);
            gtk_text_view_set_wrap_mode(text, GTK_WRAP_WORD_CHAR);
            gtk_text_view_set_monospace(text, TRUE);
            gtk_text_view_set_left_margin(text, 24);
            gtk_text_view_set_top_margin(text, 18);
            GtkTextBuffer *b = gtk_text_view_get_buffer(text);
            gtk_text_buffer_set_text(b, (const char *)data, len);
            gtk_text_buffer_create_tag(b, "size", NULL);
            gtk_text_buffer_create_tag(b, "match", "background", "#326c9f", "foreground", "#ffffff",
                                       NULL);
            GtkTextIter start;
            gtk_text_buffer_get_start_iter(b, &start);
            gtk_text_buffer_place_cursor(b, &start);
            search = gtk_search_entry_new();
            gtk_box_append(bar, search);
            g_signal_connect(search, "activate", G_CALLBACK(find_text), NULL);
        } else if (kind == 1) {
            if (!w || !h || len != 4ull * w * h)
                return 1;
            GBytes *pixels = g_bytes_new_static(data, len);
            GdkTexture *tex = gdk_memory_texture_new(w, h, GDK_MEMORY_R8G8B8A8, pixels, 4 * w);
            content = gtk_picture_new_for_paintable(GDK_PAINTABLE(tex));
            g_object_unref(tex);
            g_bytes_unref(pixels);
            zoom = MIN(1.0, MIN(900.0 / w, 575.0 / h));
        } else {
            GBytes *bytes = g_bytes_new_static(data, len);
            pdf = poppler_document_new_from_bytes(bytes, NULL, NULL);
            g_bytes_unref(bytes);
            if (!pdf || !(pages = poppler_document_get_n_pages(pdf)))
                return 1;
            content = gtk_drawing_area_new();
            gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(content), draw_page, NULL, NULL);
            button("Précédente", G_CALLBACK(adjust), -2);
            button("Suivante", G_CALLBACK(adjust), 2);
        }
        if (kind != 0) {
            gtk_widget_set_halign(content, GTK_ALIGN_CENTER);
            gtk_widget_set_valign(content, GTK_ALIGN_CENTER);
        }
        gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scroll), content);
        button("−", G_CALLBACK(adjust), -1);
        button("+", G_CALLBACK(adjust), 1);
        resize_content();
        if (failed)
            return 1;
        GtkWidget *space = gtk_label_new(NULL);
        gtk_widget_set_hexpand(space, TRUE);
        gtk_box_append(bar, space);
    }
    button("Plein écran", G_CALLBACK(fullscreen), 0);
    g_signal_connect(window, "close-request", G_CALLBACK(quit), NULL);
    GtkEventController *keys = gtk_event_controller_key_new();
    g_signal_connect(keys, "key-pressed", G_CALLBACK(key), NULL);
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    gtk_widget_add_controller(GTK_WIDGET(window), keys);
    GtkEventController *events = gtk_event_controller_legacy_new();
    gtk_event_controller_set_propagation_phase(events, GTK_PHASE_CAPTURE);
    g_signal_connect(events, "event", G_CALLBACK(activity), NULL);
    gtk_widget_add_controller(GTK_WIDGET(window), events);
    gtk_window_present(window);
    guint timer_id = g_timeout_add_seconds(10, heartbeat, NULL);
    g_main_loop_run(loop);
    g_source_remove(timer_id);
    if (pipeline) {
        gst_element_set_state(pipeline, GST_STATE_NULL);
        gst_object_unref(pipeline);
    }
    gtk_window_destroy(window);
    g_clear_object(&pdf);
    return failed;
}
