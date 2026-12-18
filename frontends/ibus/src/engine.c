#include "engine.h"

#include <string.h>
#include <te_ime.h>

/* GNOME Shell shows the symbol of the property with this key in its input source indicator,
 * as it does for other engines with modes of their own. */
#define TE_IBUS_MODE_PROPERTY "InputMode"
#define TE_IBUS_PUNCTUATION_PROPERTY "punctuation"
#define TE_IBUS_CODE_MODE_PROPERTY "code-mode"
#define TE_IBUS_CODE_APP_PIN_PROPERTY "code-app-pin"
#define TE_IBUS_SETUP_PROPERTY "setup"

typedef struct {
    IBusEngine parent;
    TeEngine *core;
    IBusPropList *properties;
    IBusProperty *mode_property;
    IBusProperty *punctuation_property;
    IBusProperty *code_mode_property;
    IBusProperty *code_app_pin_property;
    IBusProperty *setup_property;
    uint32_t shown_mode;
    uint32_t shown_punctuation;
    gboolean shown_code_mode;
    gboolean preedit_shown;
    gboolean hint_shown;
    gboolean candidates_shown;
} TeIbusEngine;

typedef struct {
    IBusEngineClass parent;
} TeIbusEngineClass;

G_DEFINE_TYPE(TeIbusEngine, te_ibus_engine, IBUS_TYPE_ENGINE)

static TeKeyEvent to_te_key(guint keyval, guint modifiers) {
    TeKeyEvent event = {
        .kind = TE_KEY_OTHER,
        .codepoint = 0,
        .modifiers = 0,
        .released = (modifiers & IBUS_RELEASE_MASK) != 0,
        /* IBus passes no event time, so Shift taps are timed on receipt. */
        .time_ms = (uint32_t)(g_get_monotonic_time() / 1000),
    };
    if (modifiers & IBUS_SHIFT_MASK)
        event.modifiers |= TE_MOD_SHIFT;
    if (modifiers & IBUS_CONTROL_MASK)
        event.modifiers |= TE_MOD_CONTROL;
    if (modifiers & IBUS_MOD1_MASK)
        event.modifiers |= TE_MOD_ALT;
    if (modifiers & (IBUS_SUPER_MASK | IBUS_MOD4_MASK))
        event.modifiers |= TE_MOD_SUPER;
    if (modifiers & IBUS_LOCK_MASK)
        event.modifiers |= TE_MOD_CAPS_LOCK;
    if (keyval >= IBUS_KEY_KP_Space && keyval <= IBUS_KEY_KP_Equal)
        event.modifiers |= TE_MOD_KEYPAD;

    switch (keyval) {
    case IBUS_KEY_space:
        event.kind = TE_KEY_SPACE;
        break;
    case IBUS_KEY_Return:
    case IBUS_KEY_KP_Enter:
        event.kind = TE_KEY_ENTER;
        break;
    case IBUS_KEY_BackSpace:
        event.kind = TE_KEY_BACKSPACE;
        break;
    case IBUS_KEY_Delete:
        event.kind = TE_KEY_DELETE;
        break;
    case IBUS_KEY_Escape:
        event.kind = TE_KEY_ESCAPE;
        break;
    case IBUS_KEY_Tab:
        event.kind = TE_KEY_TAB;
        break;
    case IBUS_KEY_Home:
        event.kind = TE_KEY_HOME;
        break;
    case IBUS_KEY_End:
        event.kind = TE_KEY_END;
        break;
    case IBUS_KEY_Page_Up:
        event.kind = TE_KEY_PAGE_UP;
        break;
    case IBUS_KEY_Page_Down:
        event.kind = TE_KEY_PAGE_DOWN;
        break;
    case IBUS_KEY_Left:
        event.kind = TE_KEY_LEFT;
        break;
    case IBUS_KEY_Right:
        event.kind = TE_KEY_RIGHT;
        break;
    case IBUS_KEY_Up:
        event.kind = TE_KEY_UP;
        break;
    case IBUS_KEY_Down:
        event.kind = TE_KEY_DOWN;
        break;
    case IBUS_KEY_Shift_L:
        event.kind = TE_KEY_SHIFT_LEFT;
        break;
    case IBUS_KEY_Shift_R:
        event.kind = TE_KEY_SHIFT_RIGHT;
        break;
    case IBUS_KEY_Insert:
        event.kind = TE_KEY_INSERT;
        break;
    case IBUS_KEY_Control_L:
        event.kind = TE_KEY_CONTROL_LEFT;
        break;
    case IBUS_KEY_Control_R:
        event.kind = TE_KEY_CONTROL_RIGHT;
        break;
    case IBUS_KEY_Alt_L:
        event.kind = TE_KEY_ALT_LEFT;
        break;
    case IBUS_KEY_Alt_R:
        event.kind = TE_KEY_ALT_RIGHT;
        break;
    case IBUS_KEY_Super_L:
        event.kind = TE_KEY_SUPER_LEFT;
        break;
    case IBUS_KEY_Super_R:
        event.kind = TE_KEY_SUPER_RIGHT;
        break;
    case IBUS_KEY_Caps_Lock:
        event.kind = TE_KEY_CAPS_LOCK;
        break;
    case IBUS_KEY_Meta_L:
    case IBUS_KEY_Meta_R:
    case IBUS_KEY_Hyper_L:
    case IBUS_KEY_Hyper_R:
    case IBUS_KEY_Shift_Lock:
    case IBUS_KEY_ISO_Level3_Shift:
    case IBUS_KEY_ISO_Level5_Shift:
    case IBUS_KEY_Mode_switch:
        event.kind = TE_KEY_MODIFIER;
        break;
    default: {
        if (keyval >= IBUS_KEY_F1 && keyval <= IBUS_KEY_F24) {
            event.kind = TE_KEY_FUNCTION;
            event.codepoint = keyval - IBUS_KEY_F1 + 1;
            break;
        }
        gunichar ch = ibus_keyval_to_unicode(keyval);
        if (ch != 0 && g_unichar_isprint(ch)) {
            event.kind = TE_KEY_CHAR;
            event.codepoint = ch;
        }
        break;
    }
    }
    return event;
}

static void te_ibus_engine_underline(IBusText *text, guint style, guint from, guint to) {
    if (from < to)
        ibus_text_append_attribute(text, IBUS_ATTR_TYPE_UNDERLINE, style, from, to);
}

static void te_ibus_engine_update_preedit(TeIbusEngine *self) {
    const char *preedit = te_engine_preedit(self->core);
    if (*preedit == '\0' && !self->preedit_shown)
        return;

    IBusText *text = ibus_text_new_from_string(preedit);
    guint length = ibus_text_get_length(text);
    /* The core reports UTF-8 byte offsets on character boundaries; IBus counts characters. */
    guint marked_start = 0;
    guint marked_end = 0;
    size_t start = 0;
    size_t end = 0;
    if (te_engine_selection(self->core, &start, &end)) {
        marked_start = (guint)g_utf8_pointer_to_offset(preedit, preedit + start);
        marked_end = (guint)g_utf8_pointer_to_offset(preedit, preedit + end);
    }
    /* Attributes do not overlap: with no mark the whole text gets the single underline. */
    te_ibus_engine_underline(text, IBUS_ATTR_UNDERLINE_SINGLE, 0, marked_start);
    te_ibus_engine_underline(text, IBUS_ATTR_UNDERLINE_DOUBLE, marked_start, marked_end);
    te_ibus_engine_underline(text, IBUS_ATTR_UNDERLINE_SINGLE, marked_end, length);
    guint cursor = (guint)g_utf8_pointer_to_offset(preedit, preedit + te_engine_cursor(self->core));
    /* PREEDIT_COMMIT: IBus commits the visible preedit itself when focus leaves the client. */
    ibus_engine_update_preedit_text_with_mode(IBUS_ENGINE(self), text, cursor, length > 0,
                                              IBUS_ENGINE_PREEDIT_COMMIT);
    self->preedit_shown = length > 0;
}

/* The popup shows the phrase being marked, or else the reading, or else the completion. GNOME
 * Shell on Wayland draws no preedit attributes, so the underline alone would leave the mark unseen
 * there. */
static void te_ibus_engine_update_hint(TeIbusEngine *self) {
    size_t start = 0;
    size_t end = 0;
    gboolean marked = te_engine_selection(self->core, &start, &end);
    const char *reading = te_engine_reading(self->core);
    const char *hint = *reading != '\0' ? reading : te_engine_completion(self->core);
    gboolean visible = marked || *hint != '\0';
    if (!visible && !self->hint_shown)
        return;
    IBusText *text;
    if (marked)
        text = ibus_text_new_from_printf("標記：%.*s", (int)(end - start),
                                         te_engine_preedit(self->core) + start);
    else
        text = ibus_text_new_from_string(hint);
    ibus_engine_update_auxiliary_text(IBUS_ENGINE(self), text, visible);
    self->hint_shown = visible;
}

/* The table holds only the open page: the core pages with Space, so the panel shows no page
 * buttons of its own. */
static void te_ibus_engine_update_candidates(TeIbusEngine *self) {
    if (!te_engine_candidates_open(self->core)) {
        if (self->candidates_shown)
            ibus_engine_hide_lookup_table(IBUS_ENGINE(self));
        self->candidates_shown = FALSE;
        return;
    }
    IBusLookupTable *table = ibus_lookup_table_new(TE_CANDIDATES_PER_PAGE, 0, TRUE, FALSE);
    size_t count = te_engine_candidate_count(self->core);
    for (size_t i = 0; i < count; i++) {
        ibus_lookup_table_append_candidate(
            table, ibus_text_new_from_string(te_engine_candidate(self->core, i)));
        gchar label[8] = {0};
        gunichar key = (gunichar)te_engine_candidate_label(self->core, i);
        /* 0 while the select keys still type. Panels show their own number for an empty label,
         * so a space stands for none. */
        g_unichar_to_utf8(key != 0 ? key : ' ', label);
        ibus_lookup_table_append_label(table, ibus_text_new_from_string(label));
    }
    /* Nothing is highlighted while Enter still sends what was typed. */
    size_t highlighted = te_engine_candidate_highlighted(self->core);
    if (highlighted < count)
        ibus_lookup_table_set_cursor_pos(table, (guint)highlighted);
    else
        ibus_lookup_table_set_cursor_visible(table, FALSE);
    /* The table is floating, so IBus releases it after sending. */
    ibus_engine_update_lookup_table(IBUS_ENGINE(self), table, TRUE);
    self->candidates_shown = TRUE;
}

static void te_ibus_engine_sync(TeIbusEngine *self) {
    const char *commit = te_engine_commit_text(self->core);
    if (commit != NULL)
        ibus_engine_commit_text(IBUS_ENGINE(self), ibus_text_new_from_string(commit));
    te_ibus_engine_update_preedit(self);
    te_ibus_engine_update_hint(self);
    te_ibus_engine_update_candidates(self);
}

static void te_ibus_engine_set_mode_texts(TeIbusEngine *self, uint32_t mode) {
    gboolean english = mode == TE_MODE_ENGLISH;
    const char *label = english ? "英文" : "智慧注音";
    const char *symbol = english ? "英" : "中";
    ibus_property_set_label(self->mode_property, ibus_text_new_from_static_string(label));
    ibus_property_set_symbol(self->mode_property, ibus_text_new_from_static_string(symbol));
    self->shown_mode = mode;
}

/* The mode is shared by every engine in the process; this one may still show an old one. */
static void te_ibus_engine_update_mode(TeIbusEngine *self) {
    uint32_t mode = te_engine_mode(self->core);
    if (mode == self->shown_mode)
        return;
    te_ibus_engine_set_mode_texts(self, mode);
    ibus_engine_update_property(IBUS_ENGINE(self), self->mode_property);
}

static void te_ibus_engine_set_punctuation_state(TeIbusEngine *self, uint32_t width) {
    ibus_property_set_state(self->punctuation_property, width == TE_PUNCTUATION_FULL_WIDTH
                                                            ? PROP_STATE_CHECKED
                                                            : PROP_STATE_UNCHECKED);
    self->shown_punctuation = width;
}

/* The width is shared by every engine in the process, like the mode. */
static void te_ibus_engine_update_punctuation(TeIbusEngine *self) {
    uint32_t width = te_engine_punctuation(self->core);
    if (width == self->shown_punctuation)
        return;
    te_ibus_engine_set_punctuation_state(self, width);
    ibus_engine_update_property(IBUS_ENGINE(self), self->punctuation_property);
}

/* IBus has no notice of its own: the new width shows in the hint popup until the next key, unless
 * it holds the reading or the marked phrase (docs/adr/0034-punctuation-width.md). */
static void te_ibus_engine_show_punctuation(TeIbusEngine *self) {
    if (self->hint_shown || !te_engine_switch_notice(self->core))
        return;
    const char *text = te_engine_punctuation(self->core) == TE_PUNCTUATION_FULL_WIDTH
                           ? "全形標點"
                           : "半形標點";
    ibus_engine_update_auxiliary_text(IBUS_ENGINE(self), ibus_text_new_from_static_string(text),
                                      TRUE);
    self->hint_shown = TRUE;
}

static void te_ibus_engine_set_code_mode_state(TeIbusEngine *self, gboolean code_mode) {
    ibus_property_set_state(self->code_mode_property,
                            code_mode ? PROP_STATE_CHECKED : PROP_STATE_UNCHECKED);
    self->shown_code_mode = code_mode;
}

static void te_ibus_engine_update_code_mode(TeIbusEngine *self) {
    gboolean code_mode = te_engine_code_mode(self->core);
    if (code_mode == self->shown_code_mode)
        return;
    te_ibus_engine_set_code_mode_state(self, code_mode);
    ibus_engine_update_property(IBUS_ENGINE(self), self->code_mode_property);
}

static void te_ibus_engine_show_code_mode(TeIbusEngine *self) {
    if (self->hint_shown || !te_engine_switch_notice(self->core))
        return;
    const char *text = te_engine_code_mode(self->core) ? "Code 模式" : "一般模式";
    ibus_engine_update_auxiliary_text(IBUS_ENGINE(self), ibus_text_new_from_static_string(text),
                                      TRUE);
    self->hint_shown = TRUE;
}

static gboolean te_ibus_engine_pin_info(TeIbusEngine *self, char *label, size_t len,
                                        uint32_t *action) {
    const char *app = te_engine_app_id(self->core);
    if (app == NULL || *app == '\0')
        return FALSE;
    uint32_t rule = te_engine_code_app_rule(self->core);
    if (rule == TE_CODE_APP_RULE_INCLUDED) {
        g_snprintf(label, len, "清除「%s」的 Code 模式規則", app);
        *action = TE_CODE_APP_PIN_CLEAR;
    } else if (rule == TE_CODE_APP_RULE_BUILTIN) {
        g_snprintf(label, len, "在「%s」不開啟 Code 模式", app);
        *action = TE_CODE_APP_PIN_EXCLUDE;
    } else {
        g_snprintf(label, len, "在「%s」一律開啟 Code 模式", app);
        *action = TE_CODE_APP_PIN_INCLUDE;
    }
    return TRUE;
}

static void te_ibus_engine_update_code_app_pin(TeIbusEngine *self, gboolean notify) {
    char label[256];
    uint32_t action = TE_CODE_APP_PIN_INCLUDE;
    if (te_ibus_engine_pin_info(self, label, sizeof(label), &action)) {
        ibus_property_set_label(self->code_app_pin_property, ibus_text_new_from_string(label));
        ibus_property_set_visible(self->code_app_pin_property, TRUE);
    } else {
        ibus_property_set_visible(self->code_app_pin_property, FALSE);
    }
    if (notify)
        ibus_engine_update_property(IBUS_ENGINE(self), self->code_app_pin_property);
}

static gboolean te_ibus_engine_process_key_event(IBusEngine *engine, guint keyval, guint keycode,
                                                 guint modifiers) {
    (void)keycode;
    TeIbusEngine *self = (TeIbusEngine *)engine;
    TeKeyEvent event = to_te_key(keyval, modifiers);
    uint32_t width = te_engine_punctuation(self->core);
    uint32_t mode = te_engine_mode(self->core);
    gboolean was_code = te_engine_code_mode(self->core);
    gboolean handled = te_engine_process_key(self->core, event);
    /* A lone Shift or Ctrl tap acts on its release, and switching the mode may commit or clear
     * the composition (mode_switch_composition). */
    if (!event.released || te_engine_mode(self->core) != mode)
        te_ibus_engine_sync(self);
    te_ibus_engine_update_mode(self);
    te_ibus_engine_update_punctuation(self);
    te_ibus_engine_update_code_mode(self);
    if (te_engine_code_mode(self->core) != was_code)
        te_ibus_engine_show_code_mode(self);
    else if (te_engine_punctuation(self->core) != width)
        te_ibus_engine_show_punctuation(self);
    return handled;
}

/* The settings window runs on its own (docs/adr/0030-linux-settings-window.md). */
static void te_ibus_engine_open_settings(void) {
    char *argv[] = {TEIME_IBUS_SETUP, NULL};
    GError *error = NULL;
    if (!g_spawn_async(NULL, argv, NULL, G_SPAWN_DEFAULT, NULL, NULL, NULL, &error)) {
        g_warning("settings window not started: %s", error->message);
        g_error_free(error);
    }
}

/* A click on the panel or the GNOME indicator menu. */
static void te_ibus_engine_property_activate(IBusEngine *engine, const gchar *name, guint state) {
    (void)state;
    TeIbusEngine *self = (TeIbusEngine *)engine;
    if (g_strcmp0(name, TE_IBUS_SETUP_PROPERTY) == 0) {
        te_ibus_engine_open_settings();
        return;
    }
    if (g_strcmp0(name, TE_IBUS_PUNCTUATION_PROPERTY) == 0) {
        uint32_t width = te_engine_punctuation(self->core) == TE_PUNCTUATION_FULL_WIDTH
                             ? TE_PUNCTUATION_HALF_WIDTH
                             : TE_PUNCTUATION_FULL_WIDTH;
        te_engine_set_punctuation(self->core, width);
        te_ibus_engine_update_punctuation(self);
        return;
    }
    if (g_strcmp0(name, TE_IBUS_CODE_MODE_PROPERTY) == 0) {
        gboolean next = state == PROP_STATE_CHECKED;
        te_engine_set_code_mode(self->core, next);
        te_ibus_engine_update_code_mode(self);
        return;
    }
    if (g_strcmp0(name, TE_IBUS_CODE_APP_PIN_PROPERTY) == 0) {
        char label[256];
        uint32_t action = TE_CODE_APP_PIN_INCLUDE;
        if (te_ibus_engine_pin_info(self, label, sizeof(label), &action) &&
            te_engine_pin_code_app(self->core, action)) {
            te_ibus_engine_update_mode(self);
            te_ibus_engine_update_code_mode(self);
            te_ibus_engine_update_code_app_pin(self, TRUE);
        }
        return;
    }
    if (g_strcmp0(name, TE_IBUS_MODE_PROPERTY) != 0)
        return;
    uint32_t mode = te_engine_mode(self->core) == TE_MODE_ENGLISH ? TE_MODE_SMART : TE_MODE_ENGLISH;
    te_engine_set_mode(self->core, mode);
    te_ibus_engine_update_mode(self);
}

/* The settings file is read again only if it changed (docs/adr/0023-user-settings.md). IBus
 * provides the client string via focus_in_id (when has-focus-id = TRUE) and widget content type
 * (such as IBUS_INPUT_PURPOSE_TERMINAL). */
static void te_ibus_engine_apply_settings(TeIbusEngine *self) {
    te_settings_refresh();
    te_engine_apply_settings(self->core);
}

static void te_ibus_engine_sync_focus(TeIbusEngine *self, IBusEngine *engine, const gchar *client) {
    guint purpose = IBUS_INPUT_PURPOSE_FREE_FORM;
    guint hints = IBUS_INPUT_HINT_NONE;
    ibus_engine_get_content_type(engine, &purpose, &hints);
    te_engine_set_app(self->core, client);
    te_engine_set_terminal(self->core, purpose == IBUS_INPUT_PURPOSE_TERMINAL);
    te_ibus_engine_apply_settings(self);
    te_ibus_engine_set_mode_texts(self, te_engine_mode(self->core));
    te_ibus_engine_set_punctuation_state(self, te_engine_punctuation(self->core));
    te_ibus_engine_set_code_mode_state(self, te_engine_code_mode(self->core));
    te_ibus_engine_update_code_app_pin(self, FALSE);
    ibus_engine_register_properties(engine, self->properties);
}

/* Properties belong to the focused engine, so each one registers its own on focus in. */
static void te_ibus_engine_focus_in(IBusEngine *engine) {
    TeIbusEngine *self = (TeIbusEngine *)engine;
    te_ibus_engine_sync_focus(self, engine, NULL);
    IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->focus_in(engine);
}

static void te_ibus_engine_focus_in_id(IBusEngine *engine, const gchar *object_path,
                                       const gchar *client) {
    (void)object_path;
    TeIbusEngine *self = (TeIbusEngine *)engine;
    te_ibus_engine_sync_focus(self, engine, client);
    if (IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->focus_in_id != NULL)
        IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->focus_in_id(engine, object_path, client);
}

static void te_ibus_engine_set_content_type(IBusEngine *engine, guint purpose, guint hints) {
    TeIbusEngine *self = (TeIbusEngine *)engine;
    te_engine_set_terminal(self->core, purpose == IBUS_INPUT_PURPOSE_TERMINAL);
    te_ibus_engine_apply_settings(self);
    te_ibus_engine_update_mode(self);
    te_ibus_engine_update_code_mode(self);
    te_ibus_engine_update_code_app_pin(self, TRUE);
    if (IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->set_content_type != NULL)
        IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->set_content_type(engine, purpose, hints);
}

/* The index is within the open page because the table never holds more than that page. */
static void te_ibus_engine_candidate_clicked(IBusEngine *engine, guint index, guint button,
                                             guint state) {
    (void)button;
    (void)state;
    TeIbusEngine *self = (TeIbusEngine *)engine;
    if (te_engine_choose_candidate(self->core, index))
        te_ibus_engine_sync(self);
}

/* IBus commits the visible PREEDIT_COMMIT preedit before focus_out, reset (GTK client, mutter)
 * and disable (daemon) reach the engine; committing here would be dropped or duplicated
 * (docs/research/08-focus-out-commit.md). */
static void te_ibus_engine_discard(IBusEngine *engine) {
    TeIbusEngine *self = (TeIbusEngine *)engine;
    te_engine_reset(self->core);
    te_ibus_engine_sync(self);
}

static void te_ibus_engine_focus_out(IBusEngine *engine) {
    te_ibus_engine_discard(engine);
    IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->focus_out(engine);
}

static void te_ibus_engine_focus_out_id(IBusEngine *engine, const gchar *object_path) {
    te_ibus_engine_discard(engine);
    if (IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->focus_out_id != NULL)
        IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->focus_out_id(engine, object_path);
}

static void te_ibus_engine_reset(IBusEngine *engine) {
    te_ibus_engine_discard(engine);
    IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->reset(engine);
}

static void te_ibus_engine_disable(IBusEngine *engine) {
    te_ibus_engine_discard(engine);
    IBUS_ENGINE_CLASS(te_ibus_engine_parent_class)->disable(engine);
}

static void te_ibus_engine_destroy(IBusObject *object) {
    TeIbusEngine *self = (TeIbusEngine *)object;
    g_clear_pointer(&self->core, te_engine_free);
    g_clear_object(&self->properties);
    g_clear_object(&self->mode_property);
    g_clear_object(&self->punctuation_property);
    g_clear_object(&self->code_mode_property);
    g_clear_object(&self->code_app_pin_property);
    g_clear_object(&self->setup_property);
    IBUS_OBJECT_CLASS(te_ibus_engine_parent_class)->destroy(object);
}

static void te_ibus_engine_init(TeIbusEngine *self) {
    self->core = te_engine_new();
    te_ibus_engine_apply_settings(self);
    self->mode_property = ibus_property_new(
        TE_IBUS_MODE_PROPERTY, PROP_TYPE_NORMAL, ibus_text_new_from_static_string(""), "",
        ibus_text_new_from_static_string("切換中英"), TRUE, TRUE, PROP_STATE_UNCHECKED, NULL);
    g_object_ref_sink(self->mode_property);
    te_ibus_engine_set_mode_texts(self, te_engine_mode(self->core));
    self->properties = ibus_prop_list_new();
    g_object_ref_sink(self->properties);
    ibus_prop_list_append(self->properties, self->mode_property);
    self->punctuation_property = ibus_property_new(TE_IBUS_PUNCTUATION_PROPERTY, PROP_TYPE_TOGGLE,
                                                   ibus_text_new_from_static_string("全形標點"), "",
                                                   ibus_text_new_from_static_string("全形標點"),
                                                   TRUE, TRUE, PROP_STATE_CHECKED, NULL);
    g_object_ref_sink(self->punctuation_property);
    te_ibus_engine_set_punctuation_state(self, te_engine_punctuation(self->core));
    ibus_prop_list_append(self->properties, self->punctuation_property);
    self->code_mode_property = ibus_property_new(
        TE_IBUS_CODE_MODE_PROPERTY, PROP_TYPE_TOGGLE, ibus_text_new_from_static_string("Code 模式"),
        "", ibus_text_new_from_static_string("Code 模式"), TRUE, TRUE, PROP_STATE_UNCHECKED, NULL);
    g_object_ref_sink(self->code_mode_property);
    te_ibus_engine_set_code_mode_state(self, te_engine_code_mode(self->core));
    ibus_prop_list_append(self->properties, self->code_mode_property);
    self->code_app_pin_property =
        ibus_property_new(TE_IBUS_CODE_APP_PIN_PROPERTY, PROP_TYPE_NORMAL,
                          ibus_text_new_from_static_string("在這個應用程式一律開啟 Code 模式"), "",
                          NULL, TRUE, FALSE, PROP_STATE_UNCHECKED, NULL);
    g_object_ref_sink(self->code_app_pin_property);
    ibus_prop_list_append(self->properties, self->code_app_pin_property);
    self->setup_property = ibus_property_new(
        TE_IBUS_SETUP_PROPERTY, PROP_TYPE_NORMAL, ibus_text_new_from_static_string("設定…"), "",
        ibus_text_new_from_static_string("設定…"), TRUE, TRUE, PROP_STATE_UNCHECKED, NULL);
    g_object_ref_sink(self->setup_property);
    ibus_prop_list_append(self->properties, self->setup_property);
    self->preedit_shown = FALSE;
    self->hint_shown = FALSE;
    self->candidates_shown = FALSE;
}

static GObject *te_ibus_engine_constructor(GType type, guint n_construct_properties,
                                            GObjectConstructParam *construct_properties) {
    /* Force construct-only `has-focus-id` to TRUE so IBusFactory-created engines receive client
     * names via `focus_in_id` (docs/adr/0042-code-mode.md). Because IBusEngine marks it
     * G_PARAM_CONSTRUCT_ONLY without G_PARAM_CONSTRUCT, append it if IBusFactory omitted it. */
    for (guint i = 0; i < n_construct_properties; i++) {
        if (g_strcmp0(construct_properties[i].pspec->name, "has-focus-id") == 0) {
            g_value_set_boolean(construct_properties[i].value, TRUE);
            return G_OBJECT_CLASS(te_ibus_engine_parent_class)
                ->constructor(type, n_construct_properties, construct_properties);
        }
    }
    GParamSpec *pspec = g_object_class_find_property(G_OBJECT_CLASS(te_ibus_engine_parent_class),
                                                      "has-focus-id");
    if (pspec == NULL) {
        return G_OBJECT_CLASS(te_ibus_engine_parent_class)
            ->constructor(type, n_construct_properties, construct_properties);
    }
    GObjectConstructParam *extended = g_new(GObjectConstructParam, n_construct_properties + 1);
    for (guint i = 0; i < n_construct_properties; i++)
        extended[i] = construct_properties[i];
    GValue val = G_VALUE_INIT;
    g_value_init(&val, G_TYPE_BOOLEAN);
    g_value_set_boolean(&val, TRUE);
    extended[n_construct_properties] = (GObjectConstructParam){.pspec = pspec, .value = &val};
    GObject *obj = G_OBJECT_CLASS(te_ibus_engine_parent_class)
                       ->constructor(type, n_construct_properties + 1, extended);
    g_value_unset(&val);
    g_free(extended);
    return obj;
}

static void te_ibus_engine_class_init(TeIbusEngineClass *klass) {
    GObjectClass *gobject_class = G_OBJECT_CLASS(klass);
    IBusObjectClass *object_class = IBUS_OBJECT_CLASS(klass);
    IBusEngineClass *engine_class = IBUS_ENGINE_CLASS(klass);

    gobject_class->constructor = te_ibus_engine_constructor;
    object_class->destroy = te_ibus_engine_destroy;
    engine_class->process_key_event = te_ibus_engine_process_key_event;
    engine_class->candidate_clicked = te_ibus_engine_candidate_clicked;
    engine_class->property_activate = te_ibus_engine_property_activate;
    engine_class->focus_in = te_ibus_engine_focus_in;
    engine_class->focus_in_id = te_ibus_engine_focus_in_id;
    engine_class->focus_out = te_ibus_engine_focus_out;
    engine_class->focus_out_id = te_ibus_engine_focus_out_id;
    engine_class->set_content_type = te_ibus_engine_set_content_type;
    engine_class->reset = te_ibus_engine_reset;
    engine_class->disable = te_ibus_engine_disable;
}

static void log_sink(uint32_t level, const char *target, const char *message, void *user_data) {
    (void)user_data;
    GLogLevelFlags flags;
    switch (level) {
    case TE_LOG_ERROR:
        flags = G_LOG_LEVEL_CRITICAL;
        break;
    case TE_LOG_WARN:
        flags = G_LOG_LEVEL_WARNING;
        break;
    case TE_LOG_INFO:
        flags = G_LOG_LEVEL_INFO;
        break;
    default:
        flags = G_LOG_LEVEL_DEBUG;
        break;
    }
    g_log_structured(G_LOG_DOMAIN, flags, "TEIME_CATEGORY", target, "MESSAGE", "[%s] %s", target,
                     message);
}

static uint32_t log_level_from_env(void) {
    static const struct {
        const char *name;
        uint32_t level;
    } levels[] = {
        {"off", TE_LOG_OFF},     {"error", TE_LOG_ERROR}, {"warn", TE_LOG_WARN},
        {"info", TE_LOG_INFO},   {"debug", TE_LOG_DEBUG}, {"trace", TE_LOG_TRACE},
    };
    const char *value = g_getenv("TEIME_LOG");
    for (gsize i = 0; value != NULL && i < G_N_ELEMENTS(levels); i++) {
        if (g_ascii_strcasecmp(value, levels[i].name) == 0)
            return levels[i].level;
    }
    return TE_LOG_INFO;
}

void te_ibus_install_log_sink(void) {
    te_log_set_callback(log_sink, NULL, log_level_from_env());
}
