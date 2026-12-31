#include <gtk/gtk.h>
#include <glib-unix.h>
#include <dlfcn.h>
#include <signal.h>
#include <stdio.h>
#include <time.h>

static void mark(const char *event) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    fprintf(stderr, "BELLBIRD_BENCH %s %lld\n", event,
            (long long)now.tv_sec * 1000000000LL + now.tv_nsec);
    fflush(stderr);
}

static void first_paint(GdkFrameClock *clock, gpointer unused) {
    (void)unused;
    mark("paint");
    g_signal_handlers_disconnect_by_func(clock, first_paint, NULL);
}

static gboolean close_window(gpointer window) {
    g_object_steal_data(G_OBJECT(window), "bellbird-bench-close-source");
    gtk_window_close(GTK_WINDOW(window));
    return G_SOURCE_REMOVE;
}

static void remove_close_source(gpointer source) {
    if (source)
        g_source_remove(GPOINTER_TO_UINT(source));
}

static gboolean closing(GtkWindow *window, gpointer unused) {
    (void)unused;
    g_object_set_data(G_OBJECT(window), "bellbird-bench-close-source", NULL);
    mark("close");
    return FALSE;
}

static void mapped(GtkWidget *widget, gpointer unused) {
    (void)unused;
    mark("map");
    GdkFrameClock *clock = gtk_widget_get_frame_clock(widget);
    if (clock)
        g_signal_connect(clock, "after-paint", G_CALLBACK(first_paint), NULL);
    guint source = g_unix_signal_add(SIGUSR1, close_window, widget);
    g_object_set_data_full(G_OBJECT(widget), "bellbird-bench-close-source",
                           GUINT_TO_POINTER(source), remove_close_source);
}

void gtk_window_present(GtkWindow *window) {
    static void (*present)(GtkWindow *);
    if (!present)
        present = dlsym(RTLD_NEXT, "gtk_window_present");
    if (!present)
        return;
    g_signal_connect(window, "map", G_CALLBACK(mapped), NULL);
    g_signal_connect(window, "close-request", G_CALLBACK(closing), NULL);
    present(window);
}
