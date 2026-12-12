#pragma once

#include <gtk/gtk.h>

#include "choices.h"

/* Shows the settings window, reading the settings file again when it is already open: it may
 * have been edited by hand since. */
void te_settings_window_present(GtkApplication *app, TeFramework framework);
