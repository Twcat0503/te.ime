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
/* None first: there is no key by default (docs/adr/0034-punctuation-width.md). */
static const TeChoice SHORTCUTS[] = {
    {"", "不使用（預設）"},
    {"ctrl+.", "Ctrl＋."},
    {"ctrl+shift+.", "Ctrl＋Shift＋."},
    {"ctrl+shift+,", "Ctrl＋Shift＋,"},
    {"shift+space", "Shift＋Space"},
};

/* 0 is no limit and stays last. */
static const long SHIFT_TAP_TIMEOUTS[] = {150, 250, 400, 600, 0};
static const long DEFAULT_SHIFT_TAP_TIMEOUT = 250;

#define ROWS(mode_scopes)                                                                         \
    {                                                                                             \
        {TE_ROW_HEADING, "中英切換", NULL, NULL, 0},                                              \
        {TE_ROW_LIST, "單按 Shift 切換中英", "shift_toggle", SHIFT_TOGGLES, COUNT(SHIFT_TOGGLES)}, \
        {TE_ROW_NUMBERS, "單按要在多久內放開", "shift_tap_timeout_ms", NULL, 0},                  \
        {TE_ROW_LIST, "Caps Lock", "caps_lock", CAPS_LOCK, COUNT(CAPS_LOCK)},                     \
        {TE_ROW_HEADING, "模式", NULL, NULL, 0},                                                  \
        {TE_ROW_LIST, "中英模式", "mode_scope", mode_scopes, COUNT(mode_scopes)},                 \
        {TE_ROW_LIST, "開始時的模式", "default_mode", DEFAULT_MODES, COUNT(DEFAULT_MODES)},       \
        {TE_ROW_HEADING, "標點", NULL, NULL, 0},                                                  \
        {TE_ROW_SWITCH, "智慧注音模式用 Shift＋符號鍵與 ' [ ] 打全形中文標點",                   \
         "chinese_punctuation", NULL, 0},                                                         \
        {TE_ROW_MARKS,                                                                            \
         "打全形標點時，勾選的符號打全形，沒勾的打半形。半形是按鍵本身的字元，"                   \
         "只有 Shift＋, . ' 是 , . ;",                                                            \
         NULL, NULL, 0},                                                                          \
        {TE_ROW_SHORTCUT, "切換全形／半形標點的快捷鍵", "punctuation_toggle_key", SHORTCUTS,     \
         COUNT(SHORTCUTS)},                                                                       \
        {TE_ROW_SWITCH, "用 Ctrl＋, . ' ; / 與 Ctrl＋Shift＋1 打「，。、；？！」",                \
         "ctrl_punctuation", NULL, 0},                                                            \
        {TE_ROW_HEADING, "詞庫", NULL, NULL, 0},                                                  \
        {TE_ROW_SWITCH, "記住在候選窗選過的詞，下次優先使用", "learning", NULL, 0},               \
        {TE_ROW_FORGET, "清除記住的詞…", NULL, NULL, 0},                                          \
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

void te_shortcut_label(const char *value, char *out, size_t size) {
    static const struct {
        const char *name;
        const char *label;
    } names[] = {
        {"ctrl", "Ctrl"}, {"alt", "Alt"}, {"shift", "Shift"}, {"super", "Super"}, {"space", "Space"},
    };
    size_t used = 0;
    out[0] = '\0';
    const char *part = value;
    while (part != NULL && *part != '\0' && used < size) {
        const char *end = strchr(part, '+');
        size_t length = end != NULL ? (size_t)(end - part) : strlen(part);
        const char *label = NULL;
        for (size_t i = 0; i < COUNT(names); i++) {
            if (strlen(names[i].name) == length && strncmp(part, names[i].name, length) == 0)
                label = names[i].label;
        }
        char key[2] = {length == 1 && *part >= 'a' && *part <= 'z' ? (char)(*part - 'a' + 'A')
                                                                     : *part,
                       '\0'};
        int written = snprintf(out + used, size - used, "%s%s", used > 0 ? "＋" : "",
                               label != NULL ? label : key);
        if (written < 0)
            break;
        used += (size_t)written;
        part = end != NULL ? end + 1 : NULL;
    }
}

void te_row_entries(const TeRow *row, const char *current, TeEntries *out) {
    out->count = 0;
    if (row->kind == TE_ROW_NUMBERS) {
        number_entries(current, out);
    } else if (row->kind == TE_ROW_LIST || row->kind == TE_ROW_SHORTCUT) {
        bool listed = false;
        for (size_t i = 0; i < row->choice_count && i < TE_ENTRIES_MAX; i++) {
            snprintf(out->entries[i].value, sizeof(out->entries[i].value), "%s",
                     row->choices[i].value);
            snprintf(out->entries[i].label, sizeof(out->entries[i].label), "%s",
                     row->choices[i].label);
            listed = listed || (current != NULL && strcmp(row->choices[i].value, current) == 0);
            out->count++;
        }
        if (row->kind == TE_ROW_SHORTCUT && !listed && current != NULL &&
            out->count < TE_ENTRIES_MAX && strlen(current) < sizeof(out->entries[0].value)) {
            TeEntry *typed = &out->entries[out->count];
            snprintf(typed->value, sizeof(typed->value), "%s", current);
            te_shortcut_label(current, typed->label, sizeof(typed->label));
            out->count++;
        }
    }
    out->selected = out->count;
    for (size_t i = 0; current != NULL && i < out->count; i++) {
        if (strcmp(out->entries[i].value, current) == 0) {
            out->selected = i;
            break;
        }
    }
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
