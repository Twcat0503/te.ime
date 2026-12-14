#include "choices.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include <te_ime.h>

static int failures = 0;

#define CHECK(condition, ...)                                                                     \
    do {                                                                                          \
        if (!(condition)) {                                                                       \
            fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                  \
            fprintf(stderr, __VA_ARGS__);                                                         \
            fputc('\n', stderr);                                                                  \
            failures++;                                                                           \
        }                                                                                         \
    } while (0)

static const char *joined(const TeEntries *entries) {
    static char text[256];
    text[0] = '\0';
    for (size_t i = 0; i < entries->count; i++) {
        strncat(text, entries->entries[i].value, sizeof(text) - strlen(text) - 1);
        strncat(text, i + 1 < entries->count ? "," : "", sizeof(text) - strlen(text) - 1);
    }
    return text;
}

/* Every value the window can write is one the core takes, so no choice silently fails. */
static void core_takes_every_value(TeFramework framework) {
    TeSettingsEditor *editor = te_settings_editor_new();
    CHECK(editor != NULL, "no editor");
    size_t count = 0;
    const TeRow *rows = te_settings_rows(framework, &count);
    for (size_t r = 0; r < count; r++) {
        const TeRow *row = &rows[r];
        if (row->name == NULL)
            continue;
        const char *current = te_settings_editor_get(editor, row->name);
        CHECK(current != NULL, "the core does not know %s", row->name);
        if (row->kind == TE_ROW_SWITCH) {
            CHECK(strcmp(current, "on") == 0 || strcmp(current, "off") == 0, "%s is %s", row->name,
                  current);
            CHECK(te_settings_editor_set(editor, row->name, "off"), "%s off", row->name);
            CHECK(te_settings_editor_set(editor, row->name, "on"), "%s on", row->name);
            continue;
        }
        TeEntries entries;
        te_row_entries(row, current, &entries);
        CHECK(entries.count > 1, "%s has %zu entries", row->name, entries.count);
        CHECK(entries.selected < entries.count, "default %s=%s is not listed", row->name,
              current);
        for (size_t i = 0; i < entries.count; i++) {
            CHECK(entries.entries[i].label[0] != '\0', "%s entry %zu has no label", row->name, i);
            CHECK(te_settings_editor_set(editor, row->name, entries.entries[i].value),
                  "the core refuses %s=%s", row->name, entries.entries[i].value);
        }
    }
    te_settings_editor_free(editor);
}

static const TeRow *row_named(const char *name) {
    size_t count = 0;
    const TeRow *rows = te_settings_rows(TE_FRAMEWORK_FCITX5, &count);
    for (size_t r = 0; r < count; r++) {
        if (rows[r].name != NULL && strcmp(rows[r].name, name) == 0)
            return &rows[r];
    }
    return NULL;
}

static void typed_numbers_are_kept_in_order(void) {
    const TeRow *row = row_named("shift_tap_timeout_ms");
    CHECK(row != NULL && row->kind == TE_ROW_NUMBERS, "no shift_tap_timeout_ms row");
    if (row == NULL)
        return;
    TeEntries entries;
    te_row_entries(row, "250", &entries);
    CHECK(strcmp(joined(&entries), "150,250,400,600,0") == 0, "presets: %s", joined(&entries));
    CHECK(entries.selected == 1, "250 selected %zu", entries.selected);
    CHECK(strcmp(entries.entries[1].label, "250 毫秒（預設）") == 0, "label %s",
          entries.entries[1].label);
    CHECK(strcmp(entries.entries[4].label, "不限時間") == 0, "label %s", entries.entries[4].label);

    te_row_entries(row, "333", &entries);
    CHECK(strcmp(joined(&entries), "150,250,333,400,600,0") == 0, "333: %s", joined(&entries));
    CHECK(entries.selected == 2, "333 selected %zu", entries.selected);

    te_row_entries(row, "5000", &entries);
    CHECK(strcmp(joined(&entries), "150,250,400,600,5000,0") == 0, "5000: %s", joined(&entries));

    te_row_entries(row, "0", &entries);
    CHECK(strcmp(joined(&entries), "150,250,400,600,0") == 0, "0: %s", joined(&entries));
    CHECK(entries.selected == 4, "0 selected %zu", entries.selected);

    te_row_entries(row, "fast", &entries);
    CHECK(entries.count == 5 && entries.selected == 5, "text: %s, selected %zu", joined(&entries),
          entries.selected);
}

static void typed_shortcuts_are_kept(void) {
    const TeRow *row = row_named("punctuation_toggle_key");
    CHECK(row != NULL && row->kind == TE_ROW_SHORTCUT, "no punctuation_toggle_key row");
    if (row == NULL)
        return;
    TeEntries entries;
    te_row_entries(row, "", &entries);
    CHECK(entries.count == 5 && entries.selected == 0, "none: %s, selected %zu", joined(&entries),
          entries.selected);
    CHECK(strcmp(entries.entries[0].label, "不使用（預設）") == 0, "label %s",
          entries.entries[0].label);
    te_row_entries(row, "ctrl+shift+.", &entries);
    CHECK(entries.count == 5 && entries.selected == 2, "preset: %s, selected %zu",
          joined(&entries), entries.selected);
    te_row_entries(row, "alt+super+p", &entries);
    CHECK(entries.count == 6 && entries.selected == 5, "typed: %s, selected %zu",
          joined(&entries), entries.selected);
    CHECK(strcmp(entries.entries[5].label, "Alt＋Super＋P") == 0, "label %s",
          entries.entries[5].label);
    char label[64];
    te_shortcut_label("ctrl+shift+space", label, sizeof(label));
    CHECK(strcmp(label, "Ctrl＋Shift＋Space") == 0, "%s", label);
}

static void marks_are_kept_half_width(void) {
    TeSettingsEditor *editor = te_settings_editor_new();
    size_t count = te_punctuation_mark_count();
    CHECK(count == 14, "%zu marks", count);
    for (size_t i = 0; i < count; i++) {
        TePunctuationMark mark;
        CHECK(te_punctuation_mark(i, &mark), "mark %zu", i);
        CHECK(!te_settings_editor_punctuation_half_width(editor, mark.key), "%s is half-width",
              mark.full_width);
        CHECK(te_settings_editor_set_punctuation_half_width(editor, mark.key, true), "%s",
              mark.full_width);
        CHECK(te_settings_editor_punctuation_half_width(editor, mark.key), "%s", mark.full_width);
    }
    const char *all = te_settings_editor_get(editor, "half_width_punctuation");
    CHECK(all != NULL && strcmp(all, "， 。 、 ； ： ？ ！ 「 」 『 』 （ ） ～") == 0, "%s", all);
    te_settings_editor_free(editor);
}

static void ibus_names_the_input_field(void) {
    size_t count = 0;
    const TeRow *rows = te_settings_rows(TE_FRAMEWORK_IBUS, &count);
    for (size_t r = 0; r < count; r++) {
        if (rows[r].name == NULL || strcmp(rows[r].name, "mode_scope") != 0)
            continue;
        TeEntries entries;
        te_row_entries(&rows[r], "app", &entries);
        CHECK(entries.selected == 1 && strcmp(entries.entries[1].label, "每個輸入框各自記住") == 0,
              "IBus mode_scope app: %s", entries.entries[1].label);
        return;
    }
    CHECK(0, "no mode_scope row for IBus");
}

static void plugin_titles(void) {
    char title[128];
    te_plugin_title("places", "地名", "1.0", false, title, sizeof(title));
    CHECK(strcmp(title, "地名（詞庫，1.0）") == 0, "%s", title);
    te_plugin_title("sync", "跨裝置同步", "0.1.0", true, title, sizeof(title));
    CHECK(strcmp(title, "跨裝置同步（程式，0.1.0）") == 0, "%s", title);
    te_plugin_title("broken", "", "", false, title, sizeof(title));
    CHECK(strcmp(title, "broken") == 0, "%s", title);
}

int main(void) {
    /* The editor reads the settings file; keep the user's out of the test. */
    char dir[] = "/tmp/te-ime-settings-test-XXXXXX";
    if (mkdtemp(dir) == NULL || setenv("XDG_CONFIG_HOME", dir, 1) != 0) {
        perror("temporary settings folder");
        return 1;
    }
    core_takes_every_value(TE_FRAMEWORK_IBUS);
    core_takes_every_value(TE_FRAMEWORK_FCITX5);
    typed_numbers_are_kept_in_order();
    typed_shortcuts_are_kept();
    marks_are_kept_half_width();
    ibus_names_the_input_field();
    plugin_titles();
    rmdir(dir);
    if (failures > 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    puts("settings choices: OK");
    return 0;
}
