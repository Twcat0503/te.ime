#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <te_ime.h>

/* What the settings window shows, page by page and row by row, and the value each entry of a
 * list writes into the settings file (docs/settings.md, docs/adr/0030-linux-settings-window.md,
 * docs/adr/0036-settings-tabs-and-shortcut-recording.md). The core checks every value; this
 * file needs neither GTK nor GLib so its tests run without a display. */

typedef enum {
    TE_FRAMEWORK_IBUS,
    TE_FRAMEWORK_FCITX5,
} TeFramework;

typedef enum {
    /* Starts a page: `label` is its tab, `name` the core's name of its section. */
    TE_ROW_PAGE,
    TE_ROW_HEADING,
    TE_ROW_LIST,
    TE_ROW_NUMBERS,
    TE_ROW_SWITCH,
    /* Structured Code mode App rules manager (`code_mode_apps` / `code_mode_exclude_apps`). */
    TE_ROW_CODE_APPS,
    TE_ROW_FORGET,
    /* A list of keys that also shows a key typed into the file. */
    TE_ROW_SHORTCUT,
    /* A note, then a check box per punctuation mark (te_punctuation_mark): checked is
     * full-width. */
    TE_ROW_MARKS,
    /* The built-in sets of keys (te_preset). */
    TE_ROW_PRESET,
    /* The 41-key Zhuyin layouts (te_zhuyin_layout + custom keymaps). */
    TE_ROW_ZHUYIN_LAYOUT,
    /* Button opening <dir>/keymaps. */
    TE_ROW_OPEN_KEYMAPS,
    /* Built-in Smart-mode punctuation key tables (te_punctuation_preset). */
    TE_ROW_PUNCTUATION_PRESET,
    /* The candidate window's select keys, spaced out; keys typed into the file are listed too. */
    TE_ROW_SELECT_KEYS,
    /* Secondary text. */
    TE_ROW_NOTE,
    /* A row per action of `context` (a TE_CONTEXT_* value): its keys and what the checks find. */
    TE_ROW_KEYS,
    /* Every action's keys and the select keys back to the preset's, after asking. */
    TE_ROW_RESET_KEYS,
    /* Every setting back to its default, after asking and a backup. */
    TE_ROW_RESET_ALL,
    /* A switch per installed plugin, and the button that opens their folder. */
    TE_ROW_PLUGINS,
} TeRowKind;

typedef struct {
    const char *value;
    const char *label;
} TeChoice;

typedef struct {
    TeRowKind kind;
    const char *label;
    /* Name in the settings file, or of the section for a page; NULL for the other rows. */
    const char *name;
    const TeChoice *choices;
    size_t choice_count;
    /* TE_CONTEXT_* for TE_ROW_KEYS. */
    uint32_t context;
} TeRow;

#define TE_ENTRIES_MAX 32

typedef struct {
    char value[80];
    char label[128];
} TeEntry;

typedef struct {
    TeEntry entries[TE_ENTRIES_MAX];
    size_t count;
    /* The entry showing the current value; `count` when none does. */
    size_t selected;
} TeEntries;

/* The rows in order, each page starting with a TE_ROW_PAGE; the labels of one row may depend
 * on the framework. */
const TeRow *te_settings_rows(TeFramework framework, size_t *count);

/* The entries of a list row for `current`, the setting's value in the file. A number or keys
 * the presets lack are added so the window shows and keeps them. Keys are labelled by the core,
 * through `editor`. */
void te_row_entries(TeSettingsEditor *editor, const TeRow *row, const char *current,
                    TeEntries *out);

/* "衝突　Enter：「送出組字」也用這個鍵", as the Windows window shows a finding. */
void te_finding_text(const TeKeyFinding *finding, char *out, size_t size);

/* "第 3 行 font_scale：…", as the Windows window lists a line the settings file did not use. */
void te_problem_line(const TeSettingsProblem *problem, char *out, size_t size);

/* "名稱（詞庫，1.0）", or the ID when the plugin cannot be used and has no name. */
void te_plugin_title(const char *id, const char *name, const char *version, bool program,
                     char *out, size_t size);

/* License, author, description and homepage (or the problem text) under a plugin row. */
void te_plugin_subtitle(const TePluginInfo *info, char *out, size_t size);
