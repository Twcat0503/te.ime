#ifndef TEIME_SETTINGS_CATALOG_DIALOG_H
#define TEIME_SETTINGS_CATALOG_DIALOG_H

#include <gtk/gtk.h>

void te_catalog_dialog_show(GtkWindow *parent, const char *ime_dir,
                            void (*on_closed)(GtkWindow *parent));

#endif
