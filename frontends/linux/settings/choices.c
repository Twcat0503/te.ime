#include "choices.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))

static const TeChoice SHIFT_TOGGLES[] = {
    {"both", "左右皆可"},
    {"left", "左 Shift"},
    {"right", "右 Shift"},
    {"off", "關閉"},
};
static const TeChoice CAPS_LOCK[] = {
    {"upper", "鎖定大寫"},
    {"lower", "打英文"},
};
static const TeChoice MODE_SWITCH_COMPOSITIONS[] = {
    {"keep", "保留（預設）"},
    {"commit", "送出"},
    {"clear", "清除"},
};
static const TeChoice MODE_SCOPES[] = {
    {"global", "所有應用程式共用"},
    {"app", "每個應用程式分開"},
};
/* IBus does not tell the engine which application it serves, so each input field keeps its own. */
static const TeChoice MODE_SCOPES_IBUS[] = {
    {"global", "所有應用程式共用"},
    {"app", "每個輸入框分開"},
};
static const TeChoice DEFAULT_MODES[] = {
    {"smart", "智慧注音"},
    {"english", "英文"},
};
static const TeChoice CODE_MODE_ENTRIES[] = {
    {"smart", "智慧注音"},
    {"english", "英文（離開後還原）"},
};
static const TeChoice CANDIDATE_ANCHORS[] = {
    {"auto", "自動（預設）"},
    {"after", "游標之後"},
    {"before", "游標之前"},
};
static const TeChoice CURSORS_AFTER_CHOOSE[] = {
    {"stay", "不動（預設）"},
    {"after_word", "移到詞後"},
};
static const TeChoice BARE_INITIALS[] = {
    {"english", "英文（預設）"},
    {"zhuyin", "注音符號"},
};
static const TeChoice ENGLISH_MIN_CHARS[] = {
    {"1", "1"},
    {"2", "2（預設）"},
    {"3", "3"},
    {"4", "4"},
    {"5", "5"},
};
static const TeChoice ENGLISH_CASE_VARIANTS[] = {
    {"canonical", "詞表寫法（預設）"},
    {"all", "全部列出"},
    {"off", "照輸入"},
};
static const TeChoice ENGLISH_SELECT_APPEND_SPACES[] = {
    {"off", "不加（預設）"},
    {"smart", "接英文時才加"},
    {"on", "一律加"},
};
/* None first: there is no key by default (docs/adr/0034-punctuation-width.md). The core labels
 * the keys. */
static const TeChoice SHORTCUTS[] = {
    {"", "無（預設）"},     {"ctrl+.", NULL},      {"ctrl+shift+.", NULL},
    {"ctrl+shift+,", NULL}, {"alt+shift+h", NULL}, {"shift+space", NULL},
};
/* The digits, then the home row as other Zhuyin input methods offer it; the first is the
 * default. */
static const char *const SELECT_KEYS[] = {"123456789", "asdfghjkl"};

/* 0 is no limit and stays last. */
static const long SHIFT_TAP_TIMEOUTS[] = {150, 250, 400, 600, 0};
static const long DEFAULT_SHIFT_TAP_TIMEOUT = 250;

#define PAGE(label, section) {TE_ROW_PAGE, label, section, NULL, 0, 0}
#define HEADING(label) {TE_ROW_HEADING, label, NULL, NULL, 0, 0}
#define ROW(kind, label, name) {kind, label, name, NULL, 0, 0}
#define LIST(label, name, choices) {TE_ROW_LIST, label, name, choices, COUNT(choices), 0}
#define KEYS(context) {TE_ROW_KEYS, NULL, NULL, NULL, 0, context}

/* The tabs of docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 1. */
#define ROWS(mode_scopes)                                                                         \
    {                                                                                             \
        PAGE("一般", "general"),                                                                  \
        HEADING("中英切換"),                                                                      \
        LIST("單按 Shift", "shift_toggle", SHIFT_TOGGLES),                                        \
        ROW(TE_ROW_NUMBERS, "單按時限", "shift_tap_timeout_ms"),                                  \
        LIST("Caps Lock", "caps_lock", CAPS_LOCK),                                                \
        LIST("切換時的組字", "mode_switch_composition", MODE_SWITCH_COMPOSITIONS),                \
        ROW(TE_ROW_SWITCH, "切換提示", "switch_notice"),                                          \
        HEADING("模式"),                                                                          \
        LIST("模式範圍", "mode_scope", mode_scopes),                                              \
        LIST("預設模式", "default_mode", DEFAULT_MODES),                                          \
        HEADING("Code 模式"),                                                                     \
        ROW(TE_ROW_SWITCH, "自動開啟", "code_mode_auto_ide"),                                     \
        LIST("起始模式", "code_mode_entry", CODE_MODE_ENTRIES),                                   \
        ROW(TE_ROW_SWITCH, "Esc 切回英文", "code_vim_mode"),                                      \
        ROW(TE_ROW_CODE_APPS, NULL, NULL),                                                        \
        HEADING("更新"),                                                                          \
        ROW(TE_ROW_UPDATE, NULL, NULL),                                                           \
        HEADING("設定檔"),                                                                        \
        ROW(TE_ROW_EXPORT, "匯出…", NULL),                                                        \
        ROW(TE_ROW_IMPORT, "匯入…", NULL),                                                        \
        ROW(TE_ROW_RESET_ALL, "全部重設…", NULL),                                                 \
        ROW(TE_ROW_OPEN_FILE, "開啟設定檔", NULL),                                                \
        ROW(TE_ROW_GUIDE, "設定說明", NULL),                                                      \
        PAGE("按鍵", "keys"),                                                                     \
        HEADING(NULL),                                                                            \
        {TE_ROW_PRESET, "按鍵風格", "preset", NULL, 0, 0},                                        \
        ROW(TE_ROW_ZHUYIN_LAYOUT, "注音鍵盤", "zhuyin_layout"),                                   \
        ROW(TE_ROW_OPEN_KEYMAPS, "開啟鍵位資料夾", NULL),                                         \
        ROW(TE_ROW_SELECT_KEYS, "選字鍵", "candidate_select_keys"),                               \
        LIST("按 ↓ 列出", "candidate_anchor", CANDIDATE_ANCHORS),                                 \
        LIST("選字後的游標", "cursor_after_choose", CURSORS_AFTER_CHOOSE),                        \
        HEADING("全域"),                                                                          \
        KEYS(TE_CONTEXT_GLOBAL),                                                                  \
        HEADING("組字時"),                                                                        \
        KEYS(TE_CONTEXT_COMPOSING),                                                               \
        HEADING("選字時"),                                                                        \
        KEYS(TE_CONTEXT_CANDIDATES),                                                              \
        ROW(TE_ROW_RESET_KEYS, "重設按鍵…", NULL),                                                \
        PAGE("標點", "punctuation"),                                                              \
        HEADING(NULL),                                                                            \
        ROW(TE_ROW_PUNCTUATION_PRESET, "標點風格", "punctuation_preset"),                         \
        ROW(TE_ROW_SWITCH, "全形標點", "chinese_punctuation"),                                    \
        ROW(TE_ROW_MARKS, NULL, NULL),                                                            \
        {TE_ROW_SHORTCUT, "全形／半形切換鍵", "punctuation_toggle_key", SHORTCUTS,                \
         COUNT(SHORTCUTS), 0},                                                                    \
        ROW(TE_ROW_SWITCH, "Ctrl＋符號鍵打全形標點", "ctrl_punctuation"),                         \
        PAGE("詞庫與英文", "dictionary"),                                                         \
        HEADING("記住的詞"),                                                                      \
        ROW(TE_ROW_SWITCH, "記住選過的詞", "learning"),                                           \
        ROW(TE_ROW_SWITCH, "記住英文詞", "english_learning"),                                     \
        ROW(TE_ROW_FORGET, "清除記住的詞…", NULL),                                                \
        HEADING("自訂詞"),                                                                        \
        ROW(TE_ROW_OPEN_PHRASES, "開啟自訂詞檔", NULL),                                           \
        ROW(TE_ROW_OPEN_ENGLISH_WORDS, "開啟自訂英文詞檔", NULL),                                 \
        ROW(TE_ROW_WORDS_PROBLEMS, NULL, NULL),                                                   \
        HEADING("智慧判斷"),                                                                      \
        ROW(TE_ROW_SWITCH, "自動判斷英文", "smart_english"),                                      \
        LIST("單一聲母加 Space", "bare_initial", BARE_INITIALS),                                  \
        ROW(TE_ROW_SWITCH, "中英之間加空白", "auto_space"),                                       \
        HEADING("英文候選"),                                                                      \
        ROW(TE_ROW_SWITCH, "按 ↓ 列候選", "english_candidates"),                                  \
        ROW(TE_ROW_SWITCH, "顯示補全", "english_autocomplete"),                                   \
        ROW(TE_ROW_SWITCH, "自動跳出候選", "english_popup_auto"),                                 \
        LIST("最少字母數", "english_min_chars", ENGLISH_MIN_CHARS),                               \
        LIST("候選大小寫", "english_case_variants", ENGLISH_CASE_VARIANTS),                       \
        LIST("選字後加空白", "english_select_append_space", ENGLISH_SELECT_APPEND_SPACES),        \
        ROW(TE_ROW_SWITCH, "英文模式也組字", "english_in_english_mode"),                          \
        PAGE("外掛", "plugins"),                                                                  \
        ROW(TE_ROW_PLUGINS, "開啟資料夾", NULL),                                                  \
    }

static const TeRow ROWS_FCITX5[] = ROWS(MODE_SCOPES);
static const TeRow ROWS_IBUS[] = ROWS(MODE_SCOPES_IBUS);

const TeRow *te_settings_rows(TeFramework framework, size_t *count) {
    if (framework == TE_FRAMEWORK_IBUS) {
        *count = COUNT(ROWS_IBUS);
        return ROWS_IBUS;
    }
    *count = COUNT(ROWS_FCITX5);
    return ROWS_FCITX5;
}

/* A whole non-negative decimal number, as the settings file writes it. */
static bool parse_number(const char *text, long *out) {
    if (text == NULL || *text < '0' || *text > '9')
        return false;
    char *end = NULL;
    errno = 0;
    long number = strtol(text, &end, 10);
    if (errno != 0 || *end != '\0')
        return false;
    *out = number;
    return true;
}

static bool sorts_before(long a, long b) {
    if (a == 0)
        return false;
    return b == 0 || a < b;
}

static void number_entries(const char *current, TeEntries *out) {
    long numbers[TE_ENTRIES_MAX];
    size_t count = COUNT(SHIFT_TAP_TIMEOUTS);
    memcpy(numbers, SHIFT_TAP_TIMEOUTS, sizeof(SHIFT_TAP_TIMEOUTS));
    long typed;
    if (parse_number(current, &typed)) {
        bool listed = false;
        for (size_t i = 0; i < count; i++)
            listed = listed || numbers[i] == typed;
        if (!listed) {
            size_t at = count;
            while (at > 0 && sorts_before(typed, numbers[at - 1])) {
                numbers[at] = numbers[at - 1];
                at--;
            }
            numbers[at] = typed;
            count++;
        }
    }
    for (size_t i = 0; i < count; i++) {
        TeEntry *entry = &out->entries[i];
        snprintf(entry->value, sizeof(entry->value), "%ld", numbers[i]);
        if (numbers[i] == 0)
            snprintf(entry->label, sizeof(entry->label), "不限");
        else if (numbers[i] == DEFAULT_SHIFT_TAP_TIMEOUT)
            snprintf(entry->label, sizeof(entry->label), "%ld 毫秒（預設）", numbers[i]);
        else
            snprintf(entry->label, sizeof(entry->label), "%ld 毫秒", numbers[i]);
    }
    out->count = count;
}

static bool add_entry(TeEntries *out, const char *value, const char *label) {
    if (out->count >= TE_ENTRIES_MAX || strlen(value) >= sizeof(out->entries[0].value))
        return false;
    TeEntry *entry = &out->entries[out->count++];
    snprintf(entry->value, sizeof(entry->value), "%s", value);
    snprintf(entry->label, sizeof(entry->label), "%s", label);
    return true;
}

static bool listed(const TeEntries *entries, const char *value) {
    for (size_t i = 0; i < entries->count; i++) {
        if (strcmp(entries->entries[i].value, value) == 0)
            return true;
    }
    return false;
}

/* `key`, one key as `punctuation_toggle_key` writes it, as the core shows it on Linux:
 * "Ctrl＋Shift＋.". */
static void add_keys(TeSettingsEditor *editor, TeEntries *out, const char *key) {
    /* The core reads a list of keys, which commas separate, so the comma key goes by its name. */
    char named[64];
    const char *listed_as = key;
    size_t length = strlen(key);
    if (length > 0 && key[length - 1] == ',' && length + 5 < sizeof(named)) {
        snprintf(named, sizeof(named), "%.*scomma", (int)(length - 1), key);
        listed_as = named;
    }
    const char *label = te_settings_editor_key_label(editor, listed_as);
    add_entry(out, key, label != NULL ? label : key);
}

static void add_select_keys(TeEntries *out, const char *keys) {
    char label[sizeof(out->entries[0].label)];
    size_t used = 0;
    for (const char *key = keys; *key != '\0' && used + 3 < sizeof(label); key++) {
        if (used > 0)
            label[used++] = ' ';
        label[used++] = *key;
    }
    label[used] = '\0';
    if (strcmp(keys, SELECT_KEYS[0]) == 0)
        snprintf(label + used, sizeof(label) - used, "（預設）");
    add_entry(out, keys, label);
}

void te_row_entries(TeSettingsEditor *editor, const TeRow *row, const char *current,
                    TeEntries *out) {
    out->count = 0;
    /* `current` may be the editor's own string, which labelling keys replaces. */
    char *typed = NULL;
    if (current != NULL) {
        size_t length = strlen(current);
        typed = malloc(length + 1);
        if (typed != NULL)
            memcpy(typed, current, length + 1);
    }
    switch (row->kind) {
    case TE_ROW_NUMBERS:
        number_entries(typed, out);
        break;
    case TE_ROW_LIST:
        for (size_t i = 0; i < row->choice_count; i++)
            add_entry(out, row->choices[i].value, row->choices[i].label);
        break;
    case TE_ROW_SHORTCUT:
        for (size_t i = 0; i < row->choice_count; i++) {
            if (row->choices[i].label != NULL)
                add_entry(out, row->choices[i].value, row->choices[i].label);
            else
                add_keys(editor, out, row->choices[i].value);
        }
        if (typed != NULL && !listed(out, typed))
            add_keys(editor, out, typed);
        break;
    case TE_ROW_PRESET:
        for (size_t i = 0; i < te_preset_count(); i++) {
            TePreset preset;
            if (te_preset(i, &preset))
                add_entry(out, preset.name, preset.label);
        }
        break;
    case TE_ROW_ZHUYIN_LAYOUT:
        for (size_t i = 0; i < te_zhuyin_layout_count(); i++) {
            TeZhuyinLayout layout;
            if (te_zhuyin_layout(i, &layout))
                add_entry(out, layout.name, layout.label);
        }
        if (editor != NULL) {
            size_t custom_count = te_settings_editor_custom_layout_count(editor);
            for (size_t i = 0; i < custom_count; i++) {
                const char *name = te_settings_editor_custom_layout(editor, i);
                if (name == NULL)
                    continue;
                char value[80];
                char label[128];
                snprintf(value, sizeof(value), "custom:%s", name);
                snprintf(label, sizeof(label), "自訂：%s", name);
                add_entry(out, value, label);
            }
        }
        if (typed != NULL && *typed != '\0' && !listed(out, typed)) {
            if (strncmp(typed, "custom:", 7) == 0) {
                char label[128];
                snprintf(label, sizeof(label), "自訂：%s", typed + 7);
                add_entry(out, typed, label);
            } else {
                add_entry(out, typed, typed);
            }
        }
        break;
    case TE_ROW_PUNCTUATION_PRESET:
        for (size_t i = 0; i < te_punctuation_preset_count(); i++) {
            TePunctuationPreset preset;
            if (te_punctuation_preset(i, &preset))
                add_entry(out, preset.name, preset.label);
        }
        break;
    case TE_ROW_SELECT_KEYS:
        for (size_t i = 0; i < COUNT(SELECT_KEYS); i++)
            add_select_keys(out, SELECT_KEYS[i]);
        if (typed != NULL && !listed(out, typed))
            add_select_keys(out, typed);
        break;
    default:
        break;
    }
    out->selected = out->count;
    for (size_t i = 0; typed != NULL && i < out->count; i++) {
        if (strcmp(out->entries[i].value, typed) == 0) {
            out->selected = i;
            break;
        }
    }
    free(typed);
}

void te_finding_text(const TeKeyFinding *finding, char *out, size_t size) {
    static const char *const LEVELS[] = {"不能用", "衝突", "系統保留", "注意"};
    const char *level = finding->level < COUNT(LEVELS) ? LEVELS[finding->level] : "注意";
    if (finding->key_label != NULL)
        snprintf(out, size, "%s　%s：%s", level, finding->key_label, finding->description);
    else
        snprintf(out, size, "%s　%s", level, finding->description);
}

void te_problem_line(const TeSettingsProblem *problem, char *out, size_t size) {
    if (problem->line == 0)
        snprintf(out, size, "%s", problem->description);
    else if (problem->key == NULL || *problem->key == '\0')
        snprintf(out, size, "第 %zu 行：%s", problem->line, problem->description);
    else
        snprintf(out, size, "第 %zu 行 %s：%s", problem->line, problem->key, problem->description);
}

void te_plugin_title(const char *id, const char *name, const char *version, bool program,
                     char *out, size_t size) {
    if (name == NULL || *name == '\0') {
        snprintf(out, size, "%s", id);
        return;
    }
    snprintf(out, size, "%s（%s，%s）", name, program ? "程式" : "資料包",
             version != NULL ? version : "");
}

static void append_text(char *out, size_t size, size_t *used, const char *text) {
    if (text == NULL || *text == '\0' || *used + 1 >= size)
        return;
    int wrote = snprintf(out + *used, size - *used, "%s", text);
    if (wrote > 0) {
        size_t n = (size_t)wrote;
        *used = (*used + n < size) ? (*used + n) : (size - 1);
    }
}

void te_plugin_subtitle(const TePluginInfo *info, char *out, size_t size) {
    if (size == 0)
        return;
    out[0] = '\0';
    if (info == NULL)
        return;
    if (info->problem != NULL && *info->problem != '\0') {
        snprintf(out, size, "%s", info->problem);
        return;
    }
    size_t used = 0;
    if (info->license != NULL && *info->license != '\0')
        append_text(out, size, &used, info->license);
    if (info->author != NULL && *info->author != '\0') {
        if (used > 0)
            append_text(out, size, &used, "・");
        append_text(out, size, &used, info->author);
    }
    if (info->description != NULL && *info->description != '\0') {
        if (used > 0)
            append_text(out, size, &used, "\n");
        append_text(out, size, &used, info->description);
    }
    if (info->homepage != NULL && *info->homepage != '\0') {
        if (used > 0)
            append_text(out, size, &used, "\n");
        append_text(out, size, &used, info->homepage);
    }
}

void te_remove_key_text(const char *key, char *out, size_t size) {
    snprintf(out, size, "移除「%s」", key);
}

void te_add_key_text(const char *key, char *out, size_t size) {
    snprintf(out, size, "加入「%s」", key);
}

void te_record_name(const char *action, char *out, size_t size) {
    snprintf(out, size, "錄製「%s」", action);
}

void te_cancel_recording_name(const char *action, char *out, size_t size) {
    snprintf(out, size, "取消錄製「%s」", action);
}

void te_more_name(const char *action, char *out, size_t size) {
    snprintf(out, size, "「%s」的其他操作", action);
}

void te_restore_name(const char *action, char *out, size_t size) {
    snprintf(out, size, "還原「%s」", action);
}

static size_t held_index(const TeHeldKeys *held, uint32_t code) {
    size_t i = 0;
    while (i < held->count && held->codes[i] != code)
        i++;
    return i;
}

bool te_held_press(TeHeldKeys *held, uint32_t code) {
    size_t i = held_index(held, code);
    if (i < held->count)
        return held->ignored[i];
    if (held->count < TE_HELD_MAX) {
        held->codes[held->count] = code;
        held->ignored[held->count] = false;
        held->count++;
    }
    return false;
}

bool te_held_release(TeHeldKeys *held, uint32_t code) {
    size_t i = held_index(held, code);
    if (i == held->count)
        return false;
    bool ignored = held->ignored[i];
    held->count--;
    held->codes[i] = held->codes[held->count];
    held->ignored[i] = held->ignored[held->count];
    return ignored;
}

void te_held_ignore_all(TeHeldKeys *held) {
    for (size_t i = 0; i < held->count; i++)
        held->ignored[i] = true;
}

void te_held_clear(TeHeldKeys *held) {
    held->count = 0;
}
