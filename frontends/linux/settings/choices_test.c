#include "choices.h"
#include "catalog_model.h"
#include "sync_model.h"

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
        if (row->name == NULL || row->kind == TE_ROW_PAGE)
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
        te_row_entries(editor, row, current, &entries);
        CHECK(entries.count > 1u, "%s has %zu entries", row->name, entries.count);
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
    te_row_entries(NULL, row, "250", &entries);
    CHECK(strcmp(joined(&entries), "150,250,400,600,0") == 0, "presets: %s", joined(&entries));
    CHECK(entries.selected == 1, "250 selected %zu", entries.selected);
    CHECK(strcmp(entries.entries[1].label, "250 毫秒（預設）") == 0, "label %s",
          entries.entries[1].label);
    CHECK(strcmp(entries.entries[4].label, "不限") == 0, "label %s", entries.entries[4].label);

    te_row_entries(NULL, row, "333", &entries);
    CHECK(strcmp(joined(&entries), "150,250,333,400,600,0") == 0, "333: %s", joined(&entries));
    CHECK(entries.selected == 2, "333 selected %zu", entries.selected);

    te_row_entries(NULL, row, "5000", &entries);
    CHECK(strcmp(joined(&entries), "150,250,400,600,5000,0") == 0, "5000: %s", joined(&entries));

    te_row_entries(NULL, row, "0", &entries);
    CHECK(strcmp(joined(&entries), "150,250,400,600,0") == 0, "0: %s", joined(&entries));
    CHECK(entries.selected == 4, "0 selected %zu", entries.selected);

    te_row_entries(NULL, row, "fast", &entries);
    CHECK(entries.count == 5 && entries.selected == 5, "text: %s, selected %zu", joined(&entries),
          entries.selected);
}

/* The core labels the keys (docs/adr/0035-keymap-actions-and-presets.md decision 10). */
static void typed_shortcuts_are_kept(void) {
    const TeRow *row = row_named("punctuation_toggle_key");
    CHECK(row != NULL && row->kind == TE_ROW_SHORTCUT, "no punctuation_toggle_key row");
    if (row == NULL)
        return;
    TeSettingsEditor *editor = te_settings_editor_new();
    TeEntries entries;
    te_row_entries(editor, row, "", &entries);
    CHECK(entries.count == 6 && entries.selected == 0, "none: %s, selected %zu", joined(&entries),
          entries.selected);
    CHECK(strcmp(entries.entries[0].label, "無（預設）") == 0, "label %s",
          entries.entries[0].label);
    te_row_entries(editor, row, "ctrl+shift+.", &entries);
    CHECK(entries.count == 6 && entries.selected == 2, "preset: %s, selected %zu",
          joined(&entries), entries.selected);
    CHECK(strcmp(entries.entries[2].label, "Ctrl＋Shift＋.") == 0, "label %s",
          entries.entries[2].label);
    CHECK(strcmp(entries.entries[3].label, "Ctrl＋Shift＋,") == 0, "label %s",
          entries.entries[3].label);
    CHECK(strcmp(entries.entries[4].label, "Alt＋Shift＋H") == 0, "label %s",
          entries.entries[4].label);
    CHECK(strcmp(entries.entries[5].label, "Shift＋Space") == 0, "label %s",
          entries.entries[5].label);
    te_row_entries(editor, row, "alt+super+p", &entries);
    CHECK(entries.count == 7 && entries.selected == 6, "typed: %s, selected %zu",
          joined(&entries), entries.selected);
    CHECK(strcmp(entries.entries[6].label, "Alt＋Super＋P") == 0, "label %s",
          entries.entries[6].label);
    te_settings_editor_free(editor);
}

static void zhuyin_layouts_and_punctuation_presets_work(void) {
    const TeRow *layout_row = row_named("zhuyin_layout");
    CHECK(layout_row != NULL && layout_row->kind == TE_ROW_ZHUYIN_LAYOUT,
          "no zhuyin_layout row");
    if (layout_row != NULL) {
        TeSettingsEditor *editor = te_settings_editor_new();
        TeEntries entries;
        te_row_entries(editor, layout_row, "standard", &entries);
        CHECK(strcmp(joined(&entries), "standard,eten41,ibm") == 0 && entries.selected == 0,
              "layouts: %s selected %zu", joined(&entries), entries.selected);
        te_row_entries(editor, layout_row, "custom:my", &entries);
        CHECK(entries.count == 4 && entries.selected == 3, "custom layout: %s",
              joined(&entries));
        CHECK(strcmp(entries.entries[3].label, "自訂：my") == 0, "label %s",
              entries.entries[3].label);
        te_settings_editor_free(editor);
    }

    const TeRow *punct_row = row_named("punctuation_preset");
    CHECK(punct_row != NULL && punct_row->kind == TE_ROW_PUNCTUATION_PRESET,
          "no punctuation_preset row");
    if (punct_row != NULL) {
        TeEntries entries;
        te_row_entries(NULL, punct_row, "mac", &entries);
        CHECK(strcmp(joined(&entries), "standard,mac") == 0 && entries.selected == 1,
              "punct presets: %s selected %zu", joined(&entries), entries.selected);
    }
}

/* The presets of docs/adr/0040-mac-keyboard-preset.md, labelled by the core. */
static void presets_are_listed_by_the_core(void) {
    const TeRow *row = row_named("preset");
    CHECK(row != NULL && row->kind == TE_ROW_PRESET, "no preset row");
    if (row == NULL)
        return;
    TeEntries entries;
    te_row_entries(NULL, row, "pc", &entries);
    CHECK(strcmp(joined(&entries), "pc,mac") == 0 && entries.selected == 0,
          "presets: %s, selected %zu", joined(&entries), entries.selected);
    CHECK(strcmp(entries.entries[0].label, "PC") == 0, "label %s", entries.entries[0].label);
    CHECK(strcmp(entries.entries[1].label, "Mac") == 0, "label %s", entries.entries[1].label);
    te_row_entries(NULL, row, "mac", &entries);
    CHECK(entries.count == 2 && entries.selected == 1, "mac: %s, selected %zu", joined(&entries),
          entries.selected);
}

static void typed_select_keys_are_kept(void) {
    const TeRow *row = row_named("candidate_select_keys");
    CHECK(row != NULL && row->kind == TE_ROW_SELECT_KEYS, "no candidate_select_keys row");
    if (row == NULL)
        return;
    TeEntries entries;
    te_row_entries(NULL, row, "123456789", &entries);
    CHECK(strcmp(joined(&entries), "123456789,asdfghjkl") == 0 && entries.selected == 0,
          "presets: %s, selected %zu", joined(&entries), entries.selected);
    CHECK(strcmp(entries.entries[0].label, "1 2 3 4 5 6 7 8 9（預設）") == 0, "label %s",
          entries.entries[0].label);
    CHECK(strcmp(entries.entries[1].label, "a s d f g h j k l") == 0, "label %s",
          entries.entries[1].label);
    te_row_entries(NULL, row, "qwer", &entries);
    CHECK(entries.count == 3 && entries.selected == 2, "typed: %s, selected %zu",
          joined(&entries), entries.selected);
    CHECK(strcmp(entries.entries[2].label, "q w e r") == 0, "label %s", entries.entries[2].label);
}

/* Five pages as the sections of docs/adr/0036-settings-tabs-and-shortcut-recording.md
 * decision 1, each context's keys on the keys page. */
static void pages_follow_the_sections(TeFramework framework) {
    static const char *const PAGES[][2] = {
        {"general", "一般"},          {"keys", "按鍵"},    {"punctuation", "標點"},
        {"dictionary", "詞庫與英文"}, {"plugins", "外掛"},
    };
    size_t count = 0;
    const TeRow *rows = te_settings_rows(framework, &count);
    CHECK(count > 0 && rows[0].kind == TE_ROW_PAGE, "the rows do not start with a page");
    size_t pages = 0;
    bool contexts[3] = {false, false, false};
    for (size_t r = 0; r < count; r++) {
        if (rows[r].kind == TE_ROW_KEYS) {
            CHECK(pages == 2, "keys on page %zu", pages);
            if (rows[r].context < 3)
                contexts[rows[r].context] = true;
        }
        if (rows[r].kind != TE_ROW_PAGE)
            continue;
        CHECK(pages < 5 && strcmp(rows[r].name, PAGES[pages][0]) == 0 &&
                  strcmp(rows[r].label, PAGES[pages][1]) == 0,
              "page %zu is %s", pages, rows[r].name);
        pages++;
    }
    CHECK(pages == 5, "%zu pages", pages);
    CHECK(contexts[TE_CONTEXT_GLOBAL] && contexts[TE_CONTEXT_COMPOSING] &&
              contexts[TE_CONTEXT_CANDIDATES],
          "a context has no keys");
}

static void the_settings_file_rows_are_in_order(TeFramework framework) {
    static const struct {
        TeRowKind kind;
        const char *label;
    } EXPECTED[] = {
        {TE_ROW_EXPORT, "匯出…"},
        {TE_ROW_IMPORT, "匯入…"},
        {TE_ROW_RESET_ALL, "全部重設…"},
        {TE_ROW_OPEN_FILE, "開啟設定檔"},
        {TE_ROW_GUIDE, "設定說明"},
    };
    size_t count = 0;
    const TeRow *rows = te_settings_rows(framework, &count);
    const char *page = "";
    size_t heading = 0;
    for (; heading < count; heading++) {
        const TeRow *row = &rows[heading];
        if (row->kind == TE_ROW_PAGE)
            page = row->name;
        if (row->kind == TE_ROW_HEADING && row->label != NULL && strcmp(row->label, "設定檔") == 0)
            break;
    }
    CHECK(heading < count, "no heading for the settings file");
    CHECK(strcmp(page, "general") == 0, "the settings file is on page %s", page);
    for (size_t i = 0; i < sizeof(EXPECTED) / sizeof(EXPECTED[0]); i++) {
        size_t r = heading + 1 + i;
        CHECK(r < count && rows[r].kind == EXPECTED[i].kind &&
                  strcmp(rows[r].label, EXPECTED[i].label) == 0,
              "row %zu after the heading is not %s", i + 1, EXPECTED[i].label);
    }
}

static void the_update_row_is_above_the_settings_file(TeFramework framework) {
    size_t count = 0;
    const TeRow *rows = te_settings_rows(framework, &count);
    size_t r = 0;
    while (r < count && rows[r].kind != TE_ROW_UPDATE)
        r++;
    CHECK(r > 0 && r + 1 < count, "no update row");
    if (r > 0 && r + 1 < count) {
        CHECK(rows[r - 1].kind == TE_ROW_HEADING && strcmp(rows[r - 1].label, "更新") == 0,
              "the update row has no heading");
        CHECK(rows[r + 1].kind == TE_ROW_HEADING && strcmp(rows[r + 1].label, "設定檔") == 0,
              "the settings file does not follow");
    }
}

static void findings_are_shown_with_their_level(void) {
    TeSettingsEditor *editor = te_settings_editor_new();
    CHECK(te_settings_editor_set(editor, "key.comp.cancel", "enter"), "cancel = enter");
    size_t count = te_settings_editor_check_all(editor);
    bool found = false;
    TeKeyFinding finding;
    for (size_t i = 0; i < count && te_settings_editor_finding(editor, i, &finding); i++) {
        if (strcmp(finding.action, "key.comp.cancel") != 0 || finding.level != TE_FINDING_CONFLICT)
            continue;
        char text[512];
        te_finding_text(&finding, text, sizeof(text));
        found = found || strncmp(text, "衝突　Enter：", strlen("衝突　Enter：")) == 0;
    }
    CHECK(found, "no conflict shown for Enter");
    TeKeyFinding none = {"key.comp.commit", NULL, NULL, TE_FINDING_FORBIDDEN, NULL, "沒有鍵"};
    char text[128];
    te_finding_text(&none, text, sizeof(text));
    CHECK(strcmp(text, "不能用　沒有鍵") == 0, "%s", text);
    te_settings_editor_free(editor);
}

static void problems_are_listed_by_line(void) {
    char text[128];
    TeSettingsProblem problem = {3, "font_scale", TE_PROBLEM_INVALID_VALUE, "值不正確"};
    te_problem_line(&problem, text, sizeof(text));
    CHECK(strcmp(text, "第 3 行 font_scale：值不正確") == 0, "%s", text);
    problem.key = "";
    te_problem_line(&problem, text, sizeof(text));
    CHECK(strcmp(text, "第 3 行：值不正確") == 0, "%s", text);
    problem.line = 0;
    te_problem_line(&problem, text, sizeof(text));
    CHECK(strcmp(text, "值不正確") == 0, "%s", text);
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
        te_row_entries(NULL, &rows[r], "app", &entries);
        CHECK(entries.selected == 1 && strcmp(entries.entries[1].label, "每個輸入框分開") == 0,
              "IBus mode_scope app: %s", entries.entries[1].label);
        return;
    }
    CHECK(0, "no mode_scope row for IBus");
}

static void plugin_titles(void) {
    char title[128];
    te_plugin_title("places", "地名", "1.0", false, title, sizeof(title));
    CHECK(strcmp(title, "地名（資料包，1.0）") == 0, "%s", title);
    te_plugin_title("sync", "跨裝置同步", "0.1.0", true, title, sizeof(title));
    CHECK(strcmp(title, "跨裝置同步（程式，0.1.0）") == 0, "%s", title);
    te_plugin_title("broken", "", "", false, title, sizeof(title));
    CHECK(strcmp(title, "broken") == 0, "%s", title);

    char sub[512];
    TePluginInfo ok = {
        "places", "地名", "1.0", "CC0-1.0", "維護者", "https://example.com", "常用地名", NULL,
        TE_PLUGIN_DATA, true,
    };
    te_plugin_subtitle(&ok, sub, sizeof(sub));
    CHECK(strcmp(sub, "CC0-1.0・維護者\n常用地名\nhttps://example.com") == 0, "%s", sub);

    TePluginInfo bad = {
        "broken", "", "", "", NULL, NULL, NULL, "沒有 plugin.ini", TE_PLUGIN_DATA, false,
    };
    te_plugin_subtitle(&bad, sub, sizeof(sub));
    CHECK(strcmp(sub, "沒有 plugin.ini") == 0, "%s", sub);
}

static void sync_model_parses_json_and_local_settings(void) {
    /* te-sync still sends the device, the te.ime folder, the key storage and the autostart
     * mechanism; the window shows none of them, so the parser has to skip them. */
    const char *status_json =
        "{\"ok\":true,\"configured\":true,\"disabled\":false,\"device\":\"a1b2\","
        "\"backend\":\"folder\",\"target\":\"/home/user/Syncthing\\n\\\"te\\\"\","
        "\"ime_dir\":\"/home/user/.config/te-ime\",\"last_sync\":1700000000,"
        "\"secret_storage\":\"linux-secret-service\","
        "\"options\":{\"settings\":true,\"keymaps\":false,\"custom_words\":true,"
        "\"learned\":false,\"local_settings\":[\"font_scale\",\"caps_lock\",\"ui.theme\"]},"
        "\"autostart\":{\"enabled\":true,\"every\":900,\"mechanism\":\"systemd\","
        "\"detail\":\"active every 900s\"}}";
    TeSyncStatus st;
    char err[256] = "";
    CHECK(te_sync_parse_status_json(status_json, &st, err, sizeof(err)), "status: %s", err);
    CHECK(st.configured && !st.disabled, "status flags");
    CHECK(strcmp(st.backend, "folder") == 0, "backend");
    CHECK(strcmp(st.target, "/home/user/Syncthing\n\"te\"") == 0, "escaped target: %s", st.target);
    CHECK(st.last_sync == 1700000000u, "last_sync");
    CHECK(st.options.settings && !st.options.keymaps && st.options.custom_words &&
              !st.options.learned,
          "options bools");
    CHECK(strcmp(st.options.local_settings, "font_scale,caps_lock,ui.theme") == 0,
          "local_settings: %s", st.options.local_settings);
    CHECK(st.autostart.enabled && st.autostart.has_every && st.autostart.every == 900u,
          "autostart");

    bool quick[TE_SYNC_QUICK_LOCAL_COUNT];
    char extra[256];
    te_sync_split_local_settings(st.options.local_settings, quick, extra, sizeof(extra));
    CHECK(quick[0] && !quick[1] && !quick[2] && quick[3] && !quick[4] && !quick[5], "quick bits");
    CHECK(strcmp(extra, "ui.theme") == 0, "extra: %s", extra);

    quick[5] = true;
    char spec[256];
    CHECK(te_sync_merge_local_settings(quick, "disabled_plugins, ui.theme, switch_notice", spec,
                                       sizeof(spec), err, sizeof(err)),
          "merge: %s", err);
    CHECK(strcmp(spec, "font_scale,caps_lock,code_mode_apps,code_mode_exclude_apps,ui.theme,"
                       "switch_notice") == 0,
          "merged: %s", spec);

    bool none_quick[TE_SYNC_QUICK_LOCAL_COUNT] = {false};
    CHECK(te_sync_merge_local_settings(none_quick, "", spec, sizeof(spec), err, sizeof(err)),
          "merge empty");
    CHECK(strcmp(spec, "none") == 0, "none spec");
    CHECK(!te_sync_merge_local_settings(none_quick, "bad key", spec, sizeof(spec), err, sizeof(err)),
          "reject invalid key");
    CHECK(strcmp(err, "不認得的設定：bad key") == 0, "invalid key message: %s", err);

    const char *setup_json =
        "{\"ok\":true,\"made\":true,\"secret_storage\":\"linux-secret-service\","
        "\"report\":{\"devices\":2,\"skipped\":0,\"words\":5,\"files\":[\"settings.ini\"],"
        "\"forgot\":false,\"uploaded\":true}}";
    TeSyncSetupResult setup;
    CHECK(te_sync_parse_setup_json(setup_json, &setup, err, sizeof(err)), "setup: %s", err);
    CHECK(setup.made && setup.report.devices == 2u && setup.report.words == 5u &&
              setup.report.uploaded && setup.report.file_count == 1u,
          "setup values");
    char desc[256];
    te_sync_describe_report(&setup.report, desc, sizeof(desc));
    CHECK(strcmp(desc, "已同步（其他 2 台裝置）・新增 5 個詞・更新 settings.ini・已上傳") == 0,
          "desc: %s", desc);

    TeSyncReport report;
    CHECK(te_sync_parse_report_json("{\"ok\":true,\"devices\":0,\"skipped\":0,\"words\":0,"
                                    "\"files\":[],\"forgot\":false,\"uploaded\":false}",
                                    &report, err, sizeof(err)),
          "report: %s", err);
    te_sync_describe_report(&report, desc, sizeof(desc));
    CHECK(strcmp(desc, "已同步") == 0, "alone: %s", desc);
    CHECK(te_sync_parse_report_json(
              "{\"ok\":true,\"devices\":1,\"skipped\":2,\"words\":0,"
              "\"files\":[\"settings.ini\",\"keymaps/my.ini\"],\"forgot\":true,\"uploaded\":false}",
              &report, err, sizeof(err)),
          "report: %s", err);
    te_sync_describe_report(&report, desc, sizeof(desc));
    CHECK(strcmp(desc,
                 "已同步（其他 1 台裝置）・更新 settings.ini、keymaps/my.ini・已清除記住的詞・"
                 "2 份無法讀取") == 0,
          "files: %s", desc);

    char line[128];
    te_sync_status_line(&st, 1700000000u + 4 * 86400, line, sizeof(line));
    CHECK(strcmp(line, "上次同步：4 天前") == 0, "last sync line: %s", line);
    te_sync_status_line(&st, 1700000000u - 30, line, sizeof(line));
    CHECK(strcmp(line, "上次同步：剛剛") == 0, "clocks that differ: %s", line);
    te_sync_status_line(NULL, 1700000000u, line, sizeof(line));
    CHECK(strcmp(line, "無法讀取同步狀態") == 0, "unread status line: %s", line);
    /* The schedule is on and reports success, but nothing is synced. */
    TeSyncStatus unset;
    CHECK(te_sync_parse_status_json("{\"ok\":true,\"configured\":false,\"disabled\":false,"
                                    "\"autostart\":{\"enabled\":true,\"every\":300}}",
                                    &unset, err, sizeof(err)),
          "unset status: %s", err);
    te_sync_status_line(&unset, 1700000000u, line, sizeof(line));
    CHECK(strcmp(line, "尚未設定") == 0, "unset line: %s", line);
    unset.disabled = true;
    te_sync_status_line(&unset, 1700000000u, line, sizeof(line));
    CHECK(line[0] == '\0', "disabled line: %s", line);

    bool exists = false;
    CHECK(te_sync_parse_group_exists_json("{\"ok\":true,\"exists\":true}", &exists, err,
                                          sizeof(err)) &&
              exists,
          "group-exists");
    TeSyncOptions opts;
    CHECK(te_sync_parse_options_json(
              "{\"ok\":true,\"options\":{\"settings\":false,\"keymaps\":true,\"custom_words\":"
              "true,\"learned\":true,\"local_settings\":[]}}",
              &opts, err, sizeof(err)) &&
              !opts.settings && opts.local_settings[0] == '\0',
          "parse options");
    TeSyncMessageResult msg;
    CHECK(te_sync_parse_message_json(
              "{\"ok\":true,\"message\":\"已設定 \\u540c\\u6b65\","
              "\"autostart\":{\"enabled\":false,\"every\":null,\"mechanism\":\"systemd\","
              "\"detail\":\"off\"}}",
              &msg, err, sizeof(err)),
          "parse msg");
    CHECK(strcmp(msg.message, "已設定 同步") == 0 && msg.has_autostart && !msg.autostart.enabled &&
              !msg.autostart.has_every,
          "msg utf8 escape: %s", msg.message);
    CHECK(!te_sync_parse_status_json("{\"ok\":false,\"error\":\"這台裝置還沒設定同步\"}", &st, err,
                                     sizeof(err)),
          "error envelope");
    CHECK(strcmp(err, "這台裝置還沒設定同步") == 0, "error message: %s", err);

    /* Whatever else goes wrong with a reply gets the one message; only te-sync's own error
     * text is shown as it is. */
    CHECK(!te_sync_parse_status_json("{\"ok\":false}", &st, err, sizeof(err)), "no error text");
    CHECK(strcmp(err, "te-sync 執行失敗") == 0, "no error text message: %s", err);
    CHECK(!te_sync_parse_status_json("not json", &st, err, sizeof(err)), "not json");
    CHECK(strcmp(err, "te-sync 的回應無法解析") == 0, "not json message: %s", err);
    CHECK(!te_sync_parse_setup_json("{\"ok\":true,\"made\":true}", &setup, err, sizeof(err)),
          "setup without a report");
    CHECK(strcmp(err, "te-sync 的回應無法解析") == 0, "setup message: %s", err);
    CHECK(!te_sync_parse_group_exists_json("{\"ok\":true}", &exists, err, sizeof(err)),
          "group-exists without a value");
    CHECK(strcmp(err, "te-sync 的回應無法解析") == 0, "group-exists message: %s", err);
}

static void catalog_model_parses_json_and_formats_labels(void) {
    /* te-plugin still sends the platform, the date and the hash; the window shows none of them. */
    const char *cat_json =
        "{\"ok\":true,\"official\":true,\"catalog_url\":\"https://example.com/catalog.ini\","
        "\"target\":\"linux-x64\",\"updated\":\"2026-12-17\","
        "\"plugins\":[{\"id\":\"sync\",\"name\":\"跨裝置同步\",\"version\":\"0.1.0-beta.6\","
        "\"kind\":\"program\",\"trust\":\"official\",\"license\":\"Apache-2.0\","
        "\"supported\":true,\"installed\":false,\"update_available\":false,\"sha256\":\"abcd\","
        "\"installed_version\":null,\"author\":\"Authors\",\"homepage\":\"https://example.com\","
        "\"description\":\"Sync desc\",\"size\":2048}]}";
    TeCatalogResponse resp;
    char err[256] = "";
    CHECK(te_catalog_parse_response_json(cat_json, &resp, err, sizeof(err)), "catalog: %s", err);
    CHECK(resp.official && resp.count == 1, "catalog header");
    CHECK(strcmp(resp.catalog_url, "https://example.com/catalog.ini") == 0, "catalog address: %s",
          resp.catalog_url);
    CHECK(strcmp(resp.plugins[0].id, "sync") == 0 && resp.plugins[0].has_size &&
              resp.plugins[0].size == 2048u,
          "catalog entry");
    char row[256];
    te_catalog_format_row(&resp.plugins[0], row, sizeof(row));
    CHECK(strcmp(row, "跨裝置同步　0.1.0-beta.6　[官方] [程式]") == 0, "row: %s", row);

    TeCatalogPlugin entry = resp.plugins[0];
    entry.installed = true;
    te_catalog_format_row(&entry, row, sizeof(row));
    CHECK(strcmp(row, "跨裝置同步　0.1.0-beta.6　[官方] [程式]　已安裝") == 0, "installed: %s",
          row);
    entry.update_available = true;
    te_catalog_format_row(&entry, row, sizeof(row));
    CHECK(strcmp(row, "跨裝置同步　0.1.0-beta.6　[官方] [程式]　可更新") == 0, "update: %s", row);
    entry.supported = false;
    te_catalog_format_row(&entry, row, sizeof(row));
    CHECK(strcmp(row, "跨裝置同步　0.1.0-beta.6　[官方] [程式]　不支援") == 0, "unsupported: %s",
          row);
    CHECK(strcmp(te_catalog_trust_label("verified"), "已驗證") == 0, "verified label");
    CHECK(strcmp(te_catalog_trust_label("third-party"), "第三方") == 0, "third-party label");
    CHECK(strcmp(te_catalog_kind_label("data"), "資料包") == 0, "data label");

    char detail[512];
    te_catalog_format_detail(&resp.plugins[0], detail, sizeof(detail));
    CHECK(strcmp(detail, "Sync desc\nApache-2.0・Authors\nhttps://example.com") == 0, "detail: %s",
          detail);
    snprintf(entry.installed_version, sizeof(entry.installed_version), "0.1.0-beta.5");
    te_catalog_format_detail(&entry, detail, sizeof(detail));
    CHECK(strcmp(detail,
                 "Sync desc\nApache-2.0・Authors\nhttps://example.com\n已安裝 0.1.0-beta.5") == 0,
          "installed detail: %s", detail);

    TePluginInstallResult inst;
    CHECK(te_catalog_parse_install_json(
              "{\"ok\":true,\"id\":\"sync\",\"name\":\"跨裝置同步\",\"version\":\"0.1.0-beta.6\","
              "\"kind\":\"program\",\"trust\":\"official\",\"license\":\"Apache-2.0\"}",
              &inst, err, sizeof(err)),
          "install: %s", err);
    CHECK(strcmp(inst.name, "跨裝置同步") == 0, "install name");

    TePluginInspectResult insp;
    CHECK(te_catalog_parse_inspect_json(
              "{\"ok\":true,\"id\":\"demo\",\"name\":\"Demo\",\"version\":\"1.0\","
              "\"kind\":\"data\",\"license\":\"MIT\",\"author\":null,\"homepage\":null,"
              "\"description\":null,\"archive_url\":\"https://example.com/demo.zip\","
              "\"sha256\":\"0123\",\"installed\":true,\"installed_version\":\"0.9\"}",
              &insp, err, sizeof(err)),
          "inspect: %s", err);
    CHECK(insp.installed && strcmp(insp.installed_version, "0.9") == 0, "inspect values");

    CHECK(!te_catalog_parse_response_json("{\"ok\":false,\"error\":\"無法下載\"}", &resp, err,
                                          sizeof(err)),
          "catalog error");
    CHECK(strcmp(err, "無法下載") == 0, "catalog error msg: %s", err);

    /* Whatever else goes wrong with a reply gets the one message; only te-plugin's own error
     * text is shown as it is. */
    CHECK(!te_catalog_parse_response_json("{\"ok\":false}", &resp, err, sizeof(err)),
          "no error text");
    CHECK(strcmp(err, "te-plugin 執行失敗") == 0, "no error text message: %s", err);
    CHECK(!te_catalog_parse_response_json("not json", &resp, err, sizeof(err)), "not json");
    CHECK(strcmp(err, "te-plugin 的回應無法解析") == 0, "not json message: %s", err);
}

#define UPDATE_PAGE "https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.13"

/* `error` and `plugins_error` are JSON: a string or null. */
static void parse_update(TeUpdateCheck *check, bool available, const char *page, const char *error,
                         const char *plugins, const char *plugins_error) {
    char json[2048];
    snprintf(json, sizeof(json),
             "{\"ok\":true,\"current_version\":\"0.1.0-beta.12\",\"update_available\":%s,"
             "\"version\":%s,\"prerelease\":%s,\"date\":null,\"page_url\":\"%s\","
             "\"update_error\":%s,\"plugins\":[%s],\"plugins_error\":%s}",
             available ? "true" : "false", available ? "\"0.1.0-beta.13\"" : "null",
             available ? "true" : "false", page, error, plugins, plugins_error);
    char err[256] = "";
    CHECK(te_update_parse_json(json, check, err, sizeof(err)), "update: %s", err);
}

static void replies_nested_without_end_are_refused(void) {
    static const char head[] = "{\"ok\":true,\"x\":";
    static char json[1000000];
    memset(json, '[', sizeof(json) - 1);
    memcpy(json, head, sizeof(head) - 1);
    char err[256] = "";
    TeSyncStatus status;
    CHECK(!te_sync_parse_status_json(json, &status, err, sizeof(err)), "te-sync: %s", err);
    static TeCatalogResponse catalog;
    CHECK(!te_catalog_parse_response_json(json, &catalog, err, sizeof(err)), "te-plugin: %s", err);
}

static void update_checks_report_te_ime_and_the_plugins_apart(void) {
    static TeUpdateCheck check;
    char text[TE_UPDATE_TEXT_MAX];

    parse_update(&check, false, "", "null", "", "null");
    te_update_release_text(&check, text, sizeof(text));
    CHECK(strcmp(text, "已是最新版本") == 0, "latest: %s", text);
    te_update_plugins_text(&check, text, sizeof(text));
    CHECK(text[0] == '\0', "no plugin: %s", text);

    parse_update(&check, true, UPDATE_PAGE, "null", "", "\"無法連線\"");
    te_update_release_text(&check, text, sizeof(text));
    CHECK(strcmp(text, "有新版 0.1.0-beta.13") == 0, "new: %s", text);
    CHECK(strcmp(check.page_url, UPDATE_PAGE) == 0, "page: %s", check.page_url);
    te_update_plugins_text(&check, text, sizeof(text));
    CHECK(strcmp(text, "無法檢查外掛：無法連線") == 0, "plugins error: %s", text);

    parse_update(&check, true, "https://example.com/", "null", "", "null");
    CHECK(check.page_url[0] == '\0' && check.version[0] != '\0', "a page that is not te.ime's");

    parse_update(&check, false, "", "\"這個版本還不能檢查更新\"",
                 "{\"id\":\"sync\",\"name\":\"設定同步\",\"installed_version\":\"1.0\","
                 "\"version\":\"1.1\"},{\"id\":\"dev\",\"name\":\"縮寫\","
                 "\"installed_version\":\"2.0\",\"version\":\"2.1\"}",
                 "null");
    te_update_release_text(&check, text, sizeof(text));
    CHECK(strcmp(text, "無法檢查更新：這個版本還不能檢查更新") == 0, "error: %s", text);
    te_update_plugins_text(&check, text, sizeof(text));
    CHECK(strcmp(text, "外掛有新版：設定同步、縮寫") == 0, "plugins: %s", text);
    te_update_plugins_text(&check, text, sizeof("外掛有新版：設定同步…"));
    CHECK(strcmp(text, "外掛有新版：設定同步…") == 0, "plugins cut: %s", text);
    te_update_forget_plugin(&check, "sync", "1.0");
    CHECK(check.plugin_count == 2, "still the old version");
    te_update_forget_plugin(&check, "sync", "1.1");
    te_update_plugins_text(&check, text, sizeof(text));
    CHECK(strcmp(text, "外掛有新版：縮寫") == 0, "plugins after an update: %s", text);

    char err[256] = "";
    CHECK(!te_update_parse_json("{\"ok\":false,\"error\":\"無法連線\"}", &check, err,
                                sizeof(err)) &&
              strcmp(err, "無法連線") == 0,
          "failed check: %s", err);
    CHECK(!te_update_parse_json("{\"ok\":true,\"update_available\":true}", &check, err,
                                sizeof(err)) &&
              strcmp(err, "te-plugin 的回應無法解析") == 0,
          "a new version without its number: %s", err);
}

static void the_choice_of_automatic_updates_is_read(void) {
    static const char *const names[] = {"off", "notify", "download"};
    char err[256] = "";
    char json[128];
    TeAutoUpdate choice = TE_AUTO_OFF;
    CHECK(te_auto_update_parse_json("{\"ok\":true,\"auto\":null}", &choice, err, sizeof(err)) &&
              choice == TE_AUTO_UNSET,
          "not asked yet: %d %s", (int)choice, err);
    for (int i = 0; i < 3; i++) {
        snprintf(json, sizeof(json), "{\"ok\":true,\"auto\":\"%s\"}", names[i]);
        CHECK(te_auto_update_parse_json(json, &choice, err, sizeof(err)) && (int)choice == i,
              "%s: %d %s", names[i], (int)choice, err);
        CHECK(strcmp(te_auto_update_name(choice), names[i]) == 0, "name of %d", i);
    }
    CHECK(!te_auto_update_parse_json("{\"ok\":true,\"auto\":\"always\"}", &choice, err,
                                     sizeof(err)),
          "an unknown choice");
    CHECK(!te_auto_update_parse_json("{\"ok\":true}", &choice, err, sizeof(err)), "no choice");
    CHECK(!te_auto_update_parse_json("{\"ok\":false,\"error\":\"無法寫入\"}", &choice, err,
                                     sizeof(err)) &&
              strcmp(err, "無法寫入") == 0,
          "failed: %s", err);
}

#define SYNC_PLUGIN                                                                                \
    "{\"id\":\"sync\",\"name\":\"設定同步\",\"installed_version\":\"1\",\"version\":\"2\"}"

static bool parse_background(TeUpdateCheck *check, const char *announce, bool available,
                             const char *update_error, const char *plugins) {
    char json[2048];
    char err[256] = "";
    bool told = false;
    snprintf(json, sizeof(json),
             "{\"ok\":true,\"checked\":true,\"announce\":%s,\"downloaded\":null,"
             "\"download_error\":null,\"plugin_updates\":[],\"updates\":{\"ok\":true,"
             "\"channel\":\"release\",\"current_version\":\"0.1.0-beta.12\","
             "\"update_available\":%s,\"version\":%s,\"page_url\":\"" UPDATE_PAGE "\","
             "\"update_error\":%s,\"plugins\":[%s],\"plugins_error\":null}}",
             announce, available ? "true" : "false", available ? "\"0.1.0-beta.13\"" : "null",
             update_error, plugins);
    CHECK(te_background_parse_json(json, &told, check, err, sizeof(err)), "background: %s", err);
    return told;
}

static void a_background_check_tells_only_what_is_new(void) {
    static TeUpdateCheck check;
    char title[TE_UPDATE_TEXT_MAX];
    char text[TE_UPDATE_TEXT_MAX];
    CHECK(parse_background(&check, "true", true, "null", SYNC_PLUGIN), "both are new");
    CHECK(te_update_notice(&check, title, text, sizeof(title)) &&
              strcmp(title, "有新版 0.1.0-beta.13") == 0 &&
              strcmp(text, "外掛有新版：設定同步") == 0,
          "both: %s / %s", title, text);
    CHECK(parse_background(&check, "true", true, "null", ""), "te.ime is new");
    CHECK(te_update_notice(&check, title, text, sizeof(title)) &&
              strcmp(title, "有新版 0.1.0-beta.13") == 0 && text[0] == '\0',
          "te.ime: %s / %s", title, text);
    CHECK(parse_background(&check, "true", false, "\"無法連線\"", SYNC_PLUGIN), "a plugin is new");
    CHECK(te_update_notice(&check, title, text, sizeof(title)) &&
              strcmp(title, "外掛有新版：設定同步") == 0 && text[0] == '\0',
          "a plugin: %s / %s", title, text);

    CHECK(!parse_background(&check, "false", true, "null", SYNC_PLUGIN), "told before");
    CHECK(!te_update_notice(&check, title, text, sizeof(title)), "told before: %s", title);
    char err[256] = "";
    bool told = true;
    CHECK(te_background_parse_json("{\"ok\":true,\"checked\":false}", &told, &check, err,
                                   sizeof(err)) &&
              !told,
          "not checked: %s", err);
    CHECK(!te_background_parse_json("{\"ok\":true,\"announce\":true}", &told, &check, err,
                                    sizeof(err)) &&
              !told,
          "nothing to tell of");
    CHECK(!te_background_parse_json("{\"ok\":false,\"error\":\"無法連線\"}", &told, &check, err,
                                    sizeof(err)) &&
              !told && strcmp(err, "無法連線") == 0,
          "failed: %s", err);
}

/* A name longer than its field ends on a character boundary, with nothing after the cut. */
static void catalog_model_cuts_long_text_between_characters(void) {
    char name[512] = "a";
    for (int i = 0; i < 60; i++)
        strcat(name, "測");
    strcat(name, "b");
    char json[1024];
    snprintf(json, sizeof(json),
             "{\"ok\":true,\"plugins\":[{\"id\":\"long\",\"name\":\"%s\",\"version\":\"1.0\"}]}",
             name);
    TeCatalogResponse resp;
    char err[256] = "";
    bool parsed = te_catalog_parse_response_json(json, &resp, err, sizeof(err)) && resp.count == 1;
    CHECK(parsed, "long: %s", err);
    if (parsed) {
        const char *got = resp.plugins[0].name;
        size_t len = strlen(got);
        CHECK(len == 127, "long name cut at %zu", len);
        if (len == 127) {
            CHECK(got[0] == 'a' && got[len - 1] != 'b', "long name keeps only its start");
            CHECK(((unsigned char)got[len - 3] & 0xF0u) == 0xE0u,
                  "long name ends on a whole character");
        }
        CHECK(strcmp(resp.plugins[0].version, "1.0") == 0, "field after the long name");
    }

    CHECK(!te_catalog_parse_response_json("{\"ok\":true,\"plugins\":[{\"name\":\"\xE6\xB8\"}]}",
                                          &resp, err, sizeof(err)),
          "a split character is refused");
}

static void key_row_texts_match_macos(void) {
    char text[128];
    te_remove_key_text("Ctrl＋Space", text, sizeof(text));
    CHECK(strcmp(text, "移除「Ctrl＋Space」") == 0, "%s", text);
    te_add_key_text("單按右 Shift", text, sizeof(text));
    CHECK(strcmp(text, "加入「單按右 Shift」") == 0, "%s", text);
    te_record_name("送出", text, sizeof(text));
    CHECK(strcmp(text, "錄製「送出」") == 0, "%s", text);
    te_cancel_recording_name("送出", text, sizeof(text));
    CHECK(strcmp(text, "取消錄製「送出」") == 0, "%s", text);
    te_more_name("送出", text, sizeof(text));
    CHECK(strcmp(text, "「送出」的其他操作") == 0, "%s", text);
    te_restore_name("送出", text, sizeof(text));
    CHECK(strcmp(text, "還原「送出」") == 0, "%s", text);
}

static void a_key_down_before_a_recording_is_ignored_until_released(void) {
    TeHeldKeys held = {0};
    CHECK(!te_held_press(&held, 36), "first press");
    te_held_ignore_all(&held);
    CHECK(te_held_press(&held, 36), "its repeat");
    CHECK(!te_held_press(&held, 75), "another key");
    CHECK(!te_held_press(&held, 75), "its repeat counts");
    CHECK(te_held_release(&held, 36), "release of the ignored key");
    CHECK(!te_held_press(&held, 36), "pressed again");
    CHECK(!te_held_release(&held, 75), "release of a key that counts");
    CHECK(!te_held_release(&held, 75), "release of a key not seen down");
    te_held_ignore_all(&held);
    te_held_clear(&held);
    CHECK(!te_held_press(&held, 36), "forgotten with the focus");
}

static void more_keys_than_are_tracked_do_no_harm(void) {
    TeHeldKeys held = {0};
    for (uint32_t code = 0; code < TE_HELD_MAX + 8; code++)
        te_held_press(&held, code);
    CHECK(held.count == TE_HELD_MAX, "%zu", held.count);
    te_held_ignore_all(&held);
    CHECK(!te_held_release(&held, TE_HELD_MAX + 1), "a key not tracked");
    CHECK(te_held_release(&held, 0), "a tracked one");
}

int main(void) {
    key_row_texts_match_macos();
    a_key_down_before_a_recording_is_ignored_until_released();
    more_keys_than_are_tracked_do_no_harm();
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
    presets_are_listed_by_the_core();
    zhuyin_layouts_and_punctuation_presets_work();
    typed_select_keys_are_kept();
    pages_follow_the_sections(TE_FRAMEWORK_IBUS);
    pages_follow_the_sections(TE_FRAMEWORK_FCITX5);
    the_settings_file_rows_are_in_order(TE_FRAMEWORK_IBUS);
    the_settings_file_rows_are_in_order(TE_FRAMEWORK_FCITX5);
    the_update_row_is_above_the_settings_file(TE_FRAMEWORK_IBUS);
    the_update_row_is_above_the_settings_file(TE_FRAMEWORK_FCITX5);
    findings_are_shown_with_their_level();
    problems_are_listed_by_line();
    marks_are_kept_half_width();
    ibus_names_the_input_field();
    plugin_titles();
    sync_model_parses_json_and_local_settings();
    catalog_model_parses_json_and_formats_labels();
    catalog_model_cuts_long_text_between_characters();
    replies_nested_without_end_are_refused();
    update_checks_report_te_ime_and_the_plugins_apart();
    the_choice_of_automatic_updates_is_read();
    a_background_check_tells_only_what_is_new();
    size_t all_count = 0;
    const TeRow *all_rows = te_settings_rows(TE_FRAMEWORK_FCITX5, &all_count);
    int found_code_apps = 0;
    for (size_t i = 0; i < all_count; i++) {
        if (all_rows[i].kind == TE_ROW_CODE_APPS)
            found_code_apps = 1;
    }
    CHECK(found_code_apps, "no TE_ROW_CODE_APPS row");
    TeSettingsEditor *rule_editor = te_settings_editor_new();
    CHECK(rule_editor != NULL, "no editor for code app rules");
    if (rule_editor != NULL) {
        CHECK(te_settings_editor_set_code_app_rule(rule_editor, "com.example.Editor",
                                                   TE_CODE_APP_PIN_INCLUDE_ENGLISH),
              "set code app rule");
        CHECK(te_settings_editor_code_app_count(rule_editor) == 1, "code app count");
        CHECK(te_settings_editor_set_code_app_rule(rule_editor, "com.example.Editor",
                                                   TE_CODE_APP_PIN_CLEAR),
              "clear code app rule");
        CHECK(te_settings_editor_code_app_count(rule_editor) == 0, "code app cleared");
        te_settings_editor_free(rule_editor);
    }
    rmdir(dir);
    if (failures > 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    puts("settings choices: OK");
    return 0;
}
