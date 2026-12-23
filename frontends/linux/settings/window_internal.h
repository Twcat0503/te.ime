/* What window.c shares with the other parts of the settings window. */
#pragma once

#include <gtk/gtk.h>
#include <te_ime.h>

#include "choices.h"

/* The editor behind the window; replaced whole when the window is shown again. */
typedef struct {
    TeSettingsEditor *editor;
    TeFramework framework;
    /* The controls are being set to the file's values, which need no saving. */
    gboolean showing;
    GtkWidget *stack;
    GtkWidget *bar;
    GtkWidget *bar_label;
    GtkWidget *marks_grid;
    GtkWidget *code_apps_list;
    GtkWidget *code_app_entry;
    GtkWidget *plugins_list;
    GtkWidget *version_row;
} State;

State *state_of(GtkWindow *window);

/* NULL once the window is closed, though a dialog of it may still answer. */
State *open_state(GtkWindow *window);

/* Reads the file into a new editor and shows its values. */
void reload(GtkWindow *window);

/* Writes the file and shows what the change may have altered besides the control itself. */
gboolean save(GtkWindow *window);

void show_message(GtkWindow *window, const char *title, const char *detail);

/* Asks `question` with `cancel` and `action`; `chosen` gets `data` and runs `action` on 1. */
void ask_with(GtkWindow *window, const char *question, const char *detail, const char *cancel,
              const char *action, GAsyncReadyCallback chosen, gpointer data);

GtkWidget *wrapped_label(const char *text);

GtkWidget *row_new(const char *text, const char *detail, GtkWidget *control);
