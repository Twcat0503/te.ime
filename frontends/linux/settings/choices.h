#pragma once

#include <stdbool.h>
#include <stddef.h>

/* What the settings window shows, row by row, and the value each entry of a list writes into
 * the settings file (docs/settings.md, docs/adr/0030-linux-settings-window.md). The core
 * checks every value; this file needs neither GTK nor GLib so its tests run without a display. */

typedef enum {
    TE_FRAMEWORK_IBUS,
    TE_FRAMEWORK_FCITX5,
} TeFramework;

typedef enum {
    TE_ROW_HEADING,
    TE_ROW_LIST,
    TE_ROW_NUMBERS,
    TE_ROW_SWITCH,
    TE_ROW_FORGET,
    /* A list of keys that also shows a key typed into the file. */
    TE_ROW_SHORTCUT,
    /* A note, then a check box per punctuation mark (te_punctuation_mark): checked is
     * full-width. */
    TE_ROW_MARKS,
} TeRowKind;

typedef struct {
    const char *value;
    const char *label;
} TeChoice;

typedef struct {
    TeRowKind kind;
    const char *label;
    /* Name in the settings file; NULL for headings and buttons. */
    const char *name;
    const TeChoice *choices;
    size_t choice_count;
} TeRow;

#define TE_ENTRIES_MAX 8

typedef struct {
    char value[32];
    char label[64];
} TeEntry;

typedef struct {
    TeEntry entries[TE_ENTRIES_MAX];
    size_t count;
    /* The entry showing the current value; `count` when none does. */
    size_t selected;
} TeEntries;

/* The rows in order; the labels of one row may depend on the framework. */
const TeRow *te_settings_rows(TeFramework framework, size_t *count);

/* The entries of a list or numbers row for `current`, the setting's value in the file. A
 * number the presets lack is added in its place so the window shows and keeps it. */
void te_row_entries(const TeRow *row, const char *current, TeEntries *out);

/* "ctrl+shift+." as "Ctrl＋Shift＋.". */
void te_shortcut_label(const char *value, char *out, size_t size);

/* "名稱（詞庫，1.0）", or the ID when the plugin cannot be used and has no name. */
void te_plugin_title(const char *id, const char *name, const char *version, bool program,
                     char *out, size_t size);
