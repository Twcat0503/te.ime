/* The rows of the general page that check for a new version of te.ime and of the plugins
 * (docs/adr/0051-automatic-updates.md). */
#pragma once

#include <gtk/gtk.h>
#include <te_ime.h>

/* The version and the button that checks. `ime_dir` is NULL when there is no settings folder;
 * `open_catalog` is the button's handler that opens the plugin catalog. */
GtkWidget *te_update_version_row_new(const char *ime_dir, GCallback open_catalog);

/* What the check found, one row each, hidden until there is something to say. */
GtkWidget *te_update_results_new(GtkWidget *version_row);

/* Drops the plugins that now have the version the check found. */
void te_update_plugins_changed(GtkWidget *version_row, TeSettingsEditor *editor);
