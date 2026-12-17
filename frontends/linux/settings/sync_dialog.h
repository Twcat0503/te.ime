#ifndef TEIME_SETTINGS_SYNC_DIALOG_H
#define TEIME_SETTINGS_SYNC_DIALOG_H

#include <gtk/gtk.h>

void te_sync_dialog_show(GtkWindow *parent, const char *program_path, const char *ime_dir,
                         void (*on_closed)(GtkWindow *parent));

#endif
