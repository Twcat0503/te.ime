/* The row of each action on the keys page: its keys, what the checks find about them, and
 * recording, removing and restoring them (docs/adr/0036-settings-tabs-and-shortcut-recording.md
 * decisions 2 to 4). The core judges every key. */
#pragma once

#include <gtk/gtk.h>
#include <te_ime.h>

GtkWidget *te_key_row_new(const TeAction *action);

/* Once per window: the event controllers and menu actions, which outlive the rows. */
void te_key_rows_attach(GtkWindow *window);

/* Ends a recording without a change; call it before the rows go away or out of sight. */
void te_key_rows_stop(GtkWindow *window);

/* Sets the key rows under `widget`, and greys out the settings that change nothing now; the
 * editor has just checked every key. */
void te_key_rows_show(GtkWidget *widget, TeSettingsEditor *editor);
