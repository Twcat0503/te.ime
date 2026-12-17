#include "choices.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))

static const TeChoice SHIFT_TOGGLES[] = {
    {"both", "左右兩側的 Shift"},
    {"left", "只有左邊的 Shift"},
    {"right", "只有右邊的 Shift"},
    {"off", "不用 Shift 切換"},
};
static const TeChoice CAPS_LOCK[] = {
    {"upper", "鎖定大寫，照樣打注音"},
    {"lower", "打英文，按住 Shift 打大寫"},
};
static const TeChoice MODE_SWITCH_COMPOSITIONS[] = {
    {"keep", "保留，中英並排（預設）"},
    {"commit", "先送出"},
    {"clear", "清除"},
};
static const TeChoice MODE_SCOPES[] = {
    {"global", "所有程式共用"},
    {"app", "每個程式各自記住"},
};
/* IBus does not tell the engine which program it serves, so each input field keeps its own. */
static const TeChoice MODE_SCOPES_IBUS[] = {
    {"global", "所有程式共用"},
    {"app", "每個輸入框各自記住"},
};
static const TeChoice DEFAULT_MODES[] = {
    {"smart", "智慧注音"},
    {"english", "英文"},
};
static const TeChoice CODE_MODE_ENTRIES[] = {
    {"smart", "Code 智慧模式（可中英混打，半形標點）"},
    {"english", "進 IDE 自動切純英文（離開後還原）"},
};
static const TeChoice CANDIDATE_ANCHORS[] = {
    {"auto", "游標後是注音就往後，否則到游標為止（預設）"},
    {"after", "從游標往後"},
    {"before", "到游標為止"},
};
static const TeChoice CURSORS_AFTER_CHOOSE[] = {
    {"stay", "留在原處（預設）"},
    {"after_word", "移到選中的詞後面"},
};
static const TeChoice BARE_INITIALS[] = {
    {"english", "當成英文（預設）"},
    {"zhuyin", "打出注音符號"},
};
static const TeChoice ENGLISH_MIN_CHARS[] = {
    {"1", "1 個字母"},
    {"2", "2 個字母（預設）"},
    {"3", "3 個字母"},
    {"4", "4 個字母"},
    {"5", "5 個字母"},
};
static const TeChoice ENGLISH_CASE_VARIANTS[] = {
    {"canonical", "詞表的寫法，如 iPhone（預設）"},
    {"all", "加上開頭大寫與全大寫"},
    {"off", "照輸入的大小寫"},
};
static const TeChoice ENGLISH_SELECT_APPEND_SPACES[] = {
    {"off", "不加（預設）"},
    {"smart", "接著打英文時自動補"},
    {"on", "一律加空白"},
};
/* None first: there is no key by default (docs/adr/0034-punctuation-width.md). The core labels
 * the keys. */
static const TeChoice SHORTCUTS[] = {
    {"", "不使用（預設）"}, {"ctrl+.", NULL},     {"ctrl+shift+.", NULL},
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
        LIST("單按 Shift 切換中英", "shift_toggle", SHIFT_TOGGLES),                               \
        ROW(TE_ROW_NUMBERS, "單按要在多久內放開", "shift_tap_timeout_ms"),                        \
        LIST("Caps Lock", "caps_lock", CAPS_LOCK),                                                \
        LIST("用按鍵切換時的組字", "mode_switch_composition", MODE_SWITCH_COMPOSITIONS),          \
        ROW(TE_ROW_SWITCH, "切換中英或全形／半形標點時顯示提示", "switch_notice"),                \
        HEADING("模式"),                                                                          \
        LIST("中英模式", "mode_scope", mode_scopes),                                              \
        LIST("開始時的模式", "default_mode", DEFAULT_MODES),                                      \
        HEADING("Code 模式（開發者）"),                                                           \
        ROW(TE_ROW_SWITCH, "自動在常見 IDE 與終端機開啟 Code 模式", "code_mode_auto_ide"),        \
        LIST("進入 Code App 時的起始模式", "code_mode_entry", CODE_MODE_ENTRIES),                 \
        ROW(TE_ROW_SWITCH, "Vim 友善：Code 智慧模式無組字按 Esc（或 Ctrl+[）切回純英文",          \
            "code_vim_mode"),                                                                     \
        ROW(TE_ROW_CODE_APPS, NULL, NULL),                                                        \
        HEADING("設定檔"),                                                                        \
        ROW(TE_ROW_RESET_ALL, "全部重設…", NULL),                                                 \
        PAGE("按鍵與快捷鍵", "keys"),                                                             \
        HEADING(NULL),                                                                            \
        {TE_ROW_PRESET, "按鍵的風格", "preset", NULL, 0, 0},                                      \
        ROW(TE_ROW_ZHUYIN_LAYOUT, "注音鍵盤配置", "zhuyin_layout"),                               \
        ROW(TE_ROW_OPEN_KEYMAPS, "打開鍵位資料夾", NULL),                                         \
        ROW(TE_ROW_SELECT_KEYS, "候選窗的選字鍵", "candidate_select_keys"),                       \
        LIST("↓ 列出的詞", "candidate_anchor", CANDIDATE_ANCHORS),                               \
        LIST("選字後的游標", "cursor_after_choose", CURSORS_AFTER_CHOOSE),                        \
        ROW(TE_ROW_NOTE,                                                                          \
            "要改下面這些按鍵，請用文字編輯器打開設定檔，加上 key. 開頭的設定（寫法見說明文件的"  \
            "「按鍵」）。之後的版本可以在這裡直接錄製。",                                          \
            NULL),                                                                                \
        HEADING("全域（智慧注音模式，不論有沒有在打字）"),                                        \
        KEYS(TE_CONTEXT_GLOBAL),                                                                  \
        HEADING("組字時"),                                                                        \
        KEYS(TE_CONTEXT_COMPOSING),                                                               \
        HEADING("候選窗開著時"),                                                                  \
        KEYS(TE_CONTEXT_CANDIDATES),                                                              \
        ROW(TE_ROW_RESET_KEYS, "只重設按鍵…", NULL),                                              \
        PAGE("標點", "punctuation"),                                                              \
        HEADING(NULL),                                                                            \
        ROW(TE_ROW_PUNCTUATION_PRESET, "標點風格", "punctuation_preset"),                         \
        ROW(TE_ROW_SWITCH, "智慧注音模式用符號鍵打全形中文標點",                                  \
            "chinese_punctuation"),                                                               \
        ROW(TE_ROW_MARKS,                                                                         \
            "打全形標點時，勾選的符號打全形，沒勾的打半形。半形是按鍵本身的字元，"                 \
            "只有 Shift＋, . ' 是 , . ;",                                                         \
            NULL),                                                                                \
        {TE_ROW_SHORTCUT, "切換全形／半形標點的快捷鍵", "punctuation_toggle_key", SHORTCUTS,     \
         COUNT(SHORTCUTS), 0},                                                                    \
        ROW(TE_ROW_SWITCH, "用 Ctrl＋, . ' ; / 與 Ctrl＋Shift＋1 打「，。、；？！」",             \
            "ctrl_punctuation"),                                                                  \
        PAGE("詞庫與英文", "dictionary"),                                                         \
        HEADING("記住的詞"),                                                                      \
        ROW(TE_ROW_SWITCH, "記住在候選窗選過的詞，下次優先使用", "learning"),                     \
        ROW(TE_ROW_SWITCH, "記住選過與補全的英文詞", "english_learning"),                         \
        ROW(TE_ROW_FORGET, "清除記住的詞…", NULL),                                                \
        HEADING("智慧判斷"),                                                                      \
        ROW(TE_ROW_SWITCH, "智慧模式自動判斷英文與英文後接注音", "smart_english"),                \
        LIST("只有單一聲母按 Space 時", "bare_initial", BARE_INITIALS),                           \
        HEADING("英文選詞與補全"),                                                                \
        ROW(TE_ROW_SWITCH, "英文段按 ↓ 列出英文候選", "english_candidates"),                     \
        ROW(TE_ROW_SWITCH, "打英文時在提示框顯示補全，按 Tab 或 → 接受", "english_autocomplete"), \
        ROW(TE_ROW_SWITCH, "打英文時自動跳出英文候選窗", "english_popup_auto"),                   \
        LIST("補全與自動跳出所需字母數", "english_min_chars", ENGLISH_MIN_CHARS),                 \
        LIST("英文候選的大小寫", "english_case_variants", ENGLISH_CASE_VARIANTS),                 \
        LIST("選完英文詞後自動加空白", "english_select_append_space",                             \
             ENGLISH_SELECT_APPEND_SPACES),                                                       \
        ROW(TE_ROW_SWITCH, "英文模式也組字並提供英文候選與補全", "english_in_english_mode"),      \
        ROW(TE_ROW_NOTE,                                                                          \
            "開啟「英文模式也組字」後，終端機與密碼欄等英文輸入場合的行為會改變（Code 模式下不"  \
            "受影響）。",                                                                         \
            NULL),                                                                                \
        PAGE("外掛", "plugins"),                                                                  \
        ROW(TE_ROW_PLUGINS, "打開外掛資料夾", NULL),                                              \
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
            snprintf(entry->label, sizeof(entry->label), "不限時間");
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
    snprintf(out, size, "%s（%s，%s）", name, program ? "程式" : "詞庫",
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
    if (info->license != NULL && *info->license != '\0') {
        append_text(out, size, &used, "授權：");
        append_text(out, size, &used, info->license);
    }
    if (info->author != NULL && *info->author != '\0') {
        if (used > 0)
            append_text(out, size, &used, "・");
        append_text(out, size, &used, "作者：");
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
