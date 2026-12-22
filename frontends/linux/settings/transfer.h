/* Exporting the settings to a file and importing them from one. */
#pragma once

#include <gtk/gtk.h>

void te_export_settings(GtkWindow *window);

void te_import_settings(GtkWindow *window);
