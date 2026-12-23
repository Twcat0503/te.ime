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
    /* A check box per punctuation mark (te_punctuation_mark): checked is full-width. */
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
    /* A row per action of `context` (a TE_CONTEXT_* value): its keys and what the checks find. */
    TE_ROW_KEYS,
    /* Every action's keys and the select keys back to the preset's, after asking. */
    TE_ROW_RESET_KEYS,
    /* Every setting back to its default, after asking and a backup. */
    TE_ROW_RESET_ALL,
    /* A switch per installed plugin, and the button that opens their folder. */
    TE_ROW_PLUGINS,
    /* The version, the button that checks for a new one, and what the check found. */
    TE_ROW_UPDATE,
    /* Writes settings to a file the user names, after asking which. */
    TE_ROW_EXPORT,
    /* Reads settings from a file, after saying what they would change. */
    TE_ROW_IMPORT,
    /* Opens the settings file in the user's editor. */
    TE_ROW_OPEN_FILE,
    /* Opens what the settings do, docs/settings.md, in the browser. */
    TE_ROW_GUIDE,
    /* Open the files of the user's own words, made with an example when there are none. */
    TE_ROW_OPEN_PHRASES,
    TE_ROW_OPEN_ENGLISH_WORDS,
    /* The lines of those files that are not read; hidden when there are none. */
    TE_ROW_WORDS_PROBLEMS,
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

/* "衝突　Enter：「送出」也用這個鍵", as the Windows window shows a finding. */
void te_finding_text(const TeKeyFinding *finding, char *out, size_t size);

/* "第 3 行 font_scale：…", as the Windows window lists a line the settings file did not use. */
void te_problem_line(const TeSettingsProblem *problem, char *out, size_t size);

/* "名稱（資料包，1.0）", or the ID when the plugin cannot be used and has no name. */
void te_plugin_title(const char *id, const char *name, const char *version, bool program,
                     char *out, size_t size);

/* "license・author", description and homepage (or the problem text) under a plugin row. */
void te_plugin_subtitle(const TePluginInfo *info, char *out, size_t size);

/* The texts of an action's row (docs/adr/0036-settings-tabs-and-shortcut-recording.md). */
#define TE_TEXT_RECORDING "按下按鍵…"
#define TE_TEXT_UNNAMED_KEY "不能用這個鍵"

/* The menu items that remove a key or add a modifier tap, by the key's label. */
void te_remove_key_text(const char *key, char *out, size_t size);
void te_add_key_text(const char *key, char *out, size_t size);

/* Accessible names of a row's controls, which repeat on every row, by the action's label. */
void te_record_name(const char *action, char *out, size_t size);
void te_cancel_recording_name(const char *action, char *out, size_t size);
void te_more_name(const char *action, char *out, size_t size);
void te_restore_name(const char *action, char *out, size_t size);

#define TE_HELD_MAX 32

/* The keys down now, by key code. Toolkits do not mark repeats, so a key that was down when a
 * recording started or stopped is ignored until it is released. */
typedef struct {
    uint32_t codes[TE_HELD_MAX];
    bool ignored[TE_HELD_MAX];
    size_t count;
} TeHeldKeys;

/* A press or a repeat of `code`; true when it is ignored. */
bool te_held_press(TeHeldKeys *held, uint32_t code);

/* The release of `code`; true when it was ignored. */
bool te_held_release(TeHeldKeys *held, uint32_t code);

void te_held_ignore_all(TeHeldKeys *held);

void te_held_clear(TeHeldKeys *held);
