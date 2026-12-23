#ifndef TEIME_SETTINGS_CATALOG_DIALOG_H
#define TEIME_SETTINGS_CATALOG_DIALOG_H

#include <gtk/gtk.h>

/* The te-plugin to run, or NULL when there is none; free it with g_free. */
char *te_plugin_program(void);

void te_catalog_dialog_show(GtkWindow *parent, const char *ime_dir,
                            void (*on_closed)(GtkWindow *parent));

#endif
