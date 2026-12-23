#include "key_rows.h"

#include "choices.h"
#include "key_event.h"
#include "window_internal.h"

#define RECORDER_KEY "te-recorder"
#define ROW_KEY "te-key-row"

/* Lives as long as the row's stack. */
typedef struct {
    char *name;
    char *label;
    GtkWidget *stack;
    GtkWidget *record;
    GtkWidget *box;
    GtkWidget *box_label;
    GtkWidget *cancel;
} KeyRow;

/* One per window: the keys held down, and the recording if a row has one. */
typedef struct {
    GtkWindow *window;
    TeHeldKeys held;
    /* NULL while nothing is being recorded; `stack` keeps it alive. */
    KeyRow *row;
    GtkWidget *stack;
    /* The key read, while the key that completed it is still down. */
    char *recorded;
    guint release_code;
    guint finish;
} Recorder;

static void row_free(gpointer data) {
    KeyRow *row = data;
    g_free(row->name);
    g_free(row->label);
    g_free(row);
}

static Recorder *recorder_of(GtkWindow *window) {
    return g_object_get_data(G_OBJECT(window), RECORDER_KEY);
}

/* A button names itself after its label unless that relation is dropped. */
static void set_accessible_name(GtkWidget *widget, const char *name) {
    gtk_accessible_reset_relation(GTK_ACCESSIBLE(widget), GTK_ACCESSIBLE_RELATION_LABELLED_BY);
    gtk_accessible_update_property(GTK_ACCESSIBLE(widget), GTK_ACCESSIBLE_PROPERTY_LABEL, name,
                                   -1);
}

static void set_box_text(KeyRow *row, const char *text) {
    if (g_strcmp0(gtk_label_get_text(GTK_LABEL(row->box_label)), text) == 0)
        return;
    gtk_label_set_text(GTK_LABEL(row->box_label), text);
    gtk_accessible_update_property(GTK_ACCESSIBLE(row->box),
                                   GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, text, -1);
#if GTK_CHECK_VERSION(4, 14, 0)
    gtk_accessible_announce(GTK_ACCESSIBLE(row->box), text,
                            GTK_ACCESSIBLE_ANNOUNCEMENT_PRIORITY_MEDIUM);
#endif
}

static void stop(Recorder *recorder, gboolean focus) {
    KeyRow *row = recorder->row;
    if (row == NULL)
        return;
    GtkWidget *stack = recorder->stack;
    recorder->row = NULL;
    recorder->stack = NULL;
    g_clear_handle_id(&recorder->finish, g_source_remove);
    g_clear_pointer(&recorder->recorded, g_free);
    /* The repeats of a key still down would press whatever gets the focus. */
    te_held_ignore_all(&recorder->held);
    /* Emptied so that the next recording announces the text again. */
    gtk_label_set_text(GTK_LABEL(row->box_label), "");
    gtk_stack_set_visible_child_name(GTK_STACK(row->stack), "idle");
    if (focus)
        gtk_widget_grab_focus(row->record);
    g_object_unref(stack);
}

static void start(Recorder *recorder, KeyRow *row) {
    if (recorder->row == row)
        return;
    stop(recorder, FALSE);
    State *state = open_state(recorder->window);
    if (state == NULL)
        return;
    te_held_ignore_all(&recorder->held);
    te_settings_editor_record_start(state->editor);
    recorder->row = row;
    recorder->stack = g_object_ref(row->stack);
    gtk_stack_set_visible_child_name(GTK_STACK(row->stack), "recording");
    gtk_widget_grab_focus(row->box);
    set_box_text(row, TE_TEXT_RECORDING);
}

static void finish_change(GtkWindow *window, gboolean changed) {
    State *state = state_of(window);
    if (changed) {
        save(window);
    } else {
        const char *reason = te_settings_editor_key_error(state->editor);
        if (reason != NULL && *reason != '\0')
            show_message(window, reason, NULL);
    }
}

typedef struct {
    GtkWindow *window;
    char *name;
    char *key;
} Question;

static void on_add_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    Question *question = user_data;
    /* The editor may have been replaced while the dialog was open. */
    State *state = open_state(question->window);
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1 &&
        state != NULL)
        finish_change(question->window, te_settings_editor_add_key(state->editor, question->name,
                                                                   question->key));
    g_object_unref(question->window);
    g_free(question->name);
    g_free(question->key);
    g_free(question);
}

/* Gives the action the key after the core's checks and, where they ask, the user agree. */
static void propose(GtkWindow *window, const char *name, const char *key) {
    State *state = open_state(window);
    TeKeyAdding adding;
    if (state == NULL || !te_settings_editor_adding_key(state->editor, name, key, &adding))
        return;
    switch (adding.result) {
    case TE_ADDING_ADD:
        finish_change(window, te_settings_editor_add_key(state->editor, name, key));
        break;
    case TE_ADDING_ASK: {
        Question *question = g_new0(Question, 1);
        question->window = g_object_ref(window);
        question->name = g_strdup(name);
        question->key = g_strdup(key);
        ask_with(window, adding.message, adding.detail, "取消", "加入", on_add_chosen, question);
        break;
    }
    case TE_ADDING_REFUSED:
        show_message(window, adding.message, NULL);
        break;
    default:
        break;
    }
}

static gboolean on_finish(gpointer user_data) {
    Recorder *recorder = user_data;
    recorder->finish = 0;
    char *name = g_strdup(recorder->row->name);
    char *key = g_steal_pointer(&recorder->recorded);
    stop(recorder, TRUE);
    propose(recorder->window, name, key);
    g_free(name);
    g_free(key);
    return G_SOURCE_REMOVE;
}

/* Outside the event handler, as a question may open. */
static void finish_later(Recorder *recorder) {
    if (recorder->finish == 0)
        recorder->finish = g_idle_add(on_finish, recorder);
}

static uint32_t modifiers_of(GdkModifierType state) {
    uint32_t modifiers = 0;
    if (state & GDK_SHIFT_MASK)
        modifiers |= TE_MOD_SHIFT;
    if (state & GDK_CONTROL_MASK)
        modifiers |= TE_MOD_CONTROL;
    if (state & GDK_ALT_MASK)
        modifiers |= TE_MOD_ALT;
    if (state & GDK_SUPER_MASK)
        modifiers |= TE_MOD_SUPER;
    if (state & GDK_LOCK_MASK)
        modifiers |= TE_MOD_CAPS_LOCK;
    return modifiers;
}

static void feed(Recorder *recorder, GtkEventController *controller, guint keyval, guint keycode,
                 GdkModifierType modifiers, gboolean released) {
    State *state = open_state(recorder->window);
    if (state == NULL)
        return;
    TeKeyEvent event = te_linux_key_event(keyval, gdk_keyval_to_unicode(keyval),
                                          modifiers_of(modifiers), released,
                                          gtk_event_controller_get_current_event_time(controller));
    uint32_t result = te_settings_editor_record_key(state->editor, event);
    /* A key such as Meta only tells the core that a Shift held with it is no lone tap. */
    if (event.kind == TE_KEY_MODIFIER)
        return;
    if (result == TE_RECORDED_UNNAMED) {
        set_box_text(recorder->row, TE_TEXT_UNNAMED_KEY);
    } else if (result == TE_RECORDED_KEY) {
        recorder->recorded = g_strdup(te_settings_editor_recorded(state->editor));
        recorder->release_code = keycode;
        /* A lone tap is read at its release. */
        if (released)
            finish_later(recorder);
    }
}

/* In the capture phase on the window, ahead of focus moves, mnemonics and shortcuts. */
static gboolean on_key_pressed(GtkEventControllerKey *controller, guint keyval, guint keycode,
                               GdkModifierType state, gpointer user_data) {
    Recorder *recorder = user_data;
    if (te_held_press(&recorder->held, keycode))
        return TRUE;
    if (recorder->row == NULL)
        return FALSE;
    if (recorder->recorded == NULL)
        feed(recorder, GTK_EVENT_CONTROLLER(controller), keyval, keycode, state, FALSE);
    return TRUE;
}

static void on_key_released(GtkEventControllerKey *controller, guint keyval, guint keycode,
                            GdkModifierType state, gpointer user_data) {
    Recorder *recorder = user_data;
    if (te_held_release(&recorder->held, keycode) || recorder->row == NULL)
        return;
    if (recorder->recorded == NULL)
        feed(recorder, GTK_EVENT_CONTROLLER(controller), keyval, keycode, state, TRUE);
    else if (keycode == recorder->release_code)
        finish_later(recorder);
}

/* Focusing a row scrolled partly away would move what is under the pointer. */
static gboolean in_view(KeyRow *row) {
    GtkWidget *scrolled = gtk_widget_get_ancestor(row->stack, GTK_TYPE_SCROLLED_WINDOW);
    graphene_rect_t bounds;
    return scrolled != NULL && gtk_widget_compute_bounds(row->stack, scrolled, &bounds) &&
           bounds.origin.y >= 0 &&
           bounds.origin.y + bounds.size.height <= gtk_widget_get_height(scrolled);
}

/* The click is not claimed, so it still does what it would. */
static void on_pointer_pressed(GtkGestureClick *gesture, int n_press, double x, double y,
                               gpointer user_data) {
    (void)gesture;
    (void)n_press;
    Recorder *recorder = user_data;
    KeyRow *row = recorder->row;
    if (row == NULL)
        return;
    GtkWidget *target = gtk_widget_pick(GTK_WIDGET(recorder->window), x, y, GTK_PICK_DEFAULT);
    if (target != NULL && (target == row->box || gtk_widget_is_ancestor(target, row->box) ||
                           target == row->cancel || gtk_widget_is_ancestor(target, row->cancel)))
        return;
    stop(recorder, in_view(row));
}

static void on_active_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    Recorder *recorder = user_data;
    if (gtk_window_is_active(GTK_WINDOW(object)))
        return;
    /* Releases may go elsewhere from now on. */
    te_held_clear(&recorder->held);
    if (recorder->recorded != NULL)
        finish_later(recorder);
    else
        stop(recorder, TRUE);
}

static gboolean on_close_request(GtkWindow *window, gpointer user_data) {
    (void)window;
    stop(user_data, FALSE);
    return FALSE;
}

static void on_remove_activated(GSimpleAction *action, GVariant *parameter, gpointer user_data) {
    (void)action;
    GtkWindow *window = user_data;
    State *state = open_state(window);
    const char *name = NULL;
    const char *key = NULL;
    g_variant_get(parameter, "(&s&s)", &name, &key);
    if (state != NULL)
        finish_change(window, te_settings_editor_remove_key(state->editor, name,
                                                            *key != '\0' ? key : NULL));
}

static void on_add_activated(GSimpleAction *action, GVariant *parameter, gpointer user_data) {
    (void)action;
    const char *name = NULL;
    const char *key = NULL;
    g_variant_get(parameter, "(&s&s)", &name, &key);
    propose(user_data, name, key);
}

static void recorder_free(gpointer data) {
    Recorder *recorder = data;
    g_clear_handle_id(&recorder->finish, g_source_remove);
    g_free(recorder->recorded);
    g_clear_object(&recorder->stack);
    g_free(recorder);
}

void te_key_rows_attach(GtkWindow *window) {
    Recorder *recorder = g_new0(Recorder, 1);
    recorder->window = window;
    g_object_set_data_full(G_OBJECT(window), RECORDER_KEY, recorder, recorder_free);

    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(on_key_pressed), recorder);
    g_signal_connect(keys, "key-released", G_CALLBACK(on_key_released), recorder);
    gtk_widget_add_controller(GTK_WIDGET(window), keys);

    GtkGesture *click = gtk_gesture_click_new();
    gtk_gesture_single_set_button(GTK_GESTURE_SINGLE(click), 0);
    gtk_event_controller_set_propagation_phase(GTK_EVENT_CONTROLLER(click), GTK_PHASE_CAPTURE);
    g_signal_connect(click, "pressed", G_CALLBACK(on_pointer_pressed), recorder);
    gtk_widget_add_controller(GTK_WIDGET(window), GTK_EVENT_CONTROLLER(click));

    g_signal_connect(window, "notify::is-active", G_CALLBACK(on_active_changed), recorder);
    g_signal_connect(window, "close-request", G_CALLBACK(on_close_request), recorder);

    GSimpleActionGroup *group = g_simple_action_group_new();
    GSimpleAction *remove = g_simple_action_new("remove", G_VARIANT_TYPE("(ss)"));
    g_signal_connect(remove, "activate", G_CALLBACK(on_remove_activated), window);
    g_action_map_add_action(G_ACTION_MAP(group), G_ACTION(remove));
    GSimpleAction *add = g_simple_action_new("add", G_VARIANT_TYPE("(ss)"));
    g_signal_connect(add, "activate", G_CALLBACK(on_add_activated), window);
    g_action_map_add_action(G_ACTION_MAP(group), G_ACTION(add));
    /* For the menu items that cannot be chosen. */
    GSimpleAction *disabled = g_simple_action_new("disabled", NULL);
    g_simple_action_set_enabled(disabled, FALSE);
    g_action_map_add_action(G_ACTION_MAP(group), G_ACTION(disabled));
    gtk_widget_insert_action_group(GTK_WIDGET(window), "keys", G_ACTION_GROUP(group));
    g_object_unref(remove);
    g_object_unref(add);
    g_object_unref(disabled);
    g_object_unref(group);
}

void te_key_rows_stop(GtkWindow *window) {
    Recorder *recorder = recorder_of(window);
    if (recorder != NULL)
        stop(recorder, FALSE);
}

static void on_record_clicked(GtkButton *button, gpointer user_data) {
    start(recorder_of(GTK_WINDOW(gtk_widget_get_root(GTK_WIDGET(button)))), user_data);
}

static void on_cancel_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    stop(recorder_of(GTK_WINDOW(gtk_widget_get_root(GTK_WIDGET(button)))), TRUE);
}

static void on_restore_clicked(GtkButton *button, gpointer user_data) {
    KeyRow *row = user_data;
    GtkWindow *window = GTK_WINDOW(gtk_widget_get_root(GTK_WIDGET(button)));
    State *state = open_state(window);
    if (state == NULL || !te_settings_editor_reset(state->editor, row->name))
        return;
    /* The button goes away, which would drop the focus. */
    gtk_widget_grab_focus(row->record);
    save(window);
}

static void menu_add(GMenu *menu, const char *label, const char *action, const char *name,
                     const char *key) {
    GMenuItem *item = g_menu_item_new(label, NULL);
    if (action != NULL)
        g_menu_item_set_action_and_target(item, action, "(ss)", name, key);
    else
        g_menu_item_set_detailed_action(item, "keys.disabled");
    g_menu_append_item(menu, item);
    g_object_unref(item);
}

/* Made when the menu opens, from the keys the editor holds then. */
static void make_menu(GtkMenuButton *button, gpointer user_data) {
    KeyRow *row = user_data;
    State *state = open_state(GTK_WINDOW(gtk_widget_get_root(GTK_WIDGET(button))));
    if (state == NULL)
        return;
    TeSettingsEditor *editor = state->editor;
    GMenu *menu = g_menu_new();

    /* The editor's strings last until its next call, so each is copied. */
    GPtrArray *keys = g_ptr_array_new_with_free_func(g_free);
    const char *key;
    for (size_t i = 0; (key = te_settings_editor_action_key(editor, row->name, i)) != NULL; i++)
        g_ptr_array_add(keys, g_strdup(key));
    GMenu *removals = g_menu_new();
    for (guint i = 0; i < keys->len; i++) {
        const char *text = g_ptr_array_index(keys, i);
        const char *label = te_settings_editor_key_label(editor, text);
        char item[256];
        te_remove_key_text(label != NULL ? label : text, item, sizeof(item));
        menu_add(removals, item, "keys.remove", row->name, text);
    }
    menu_add(removals, "全部清除", keys->len > 0 ? "keys.remove" : NULL, row->name, "");
    g_menu_append_section(menu, NULL, G_MENU_MODEL(removals));
    g_object_unref(removals);
    g_ptr_array_unref(keys);

    GMenu *taps = g_menu_new();
    const char *tap;
    for (size_t i = 0; (tap = te_settings_editor_action_tap(editor, row->name, i)) != NULL; i++) {
        char *text = g_strdup(tap);
        TeKeyAdding adding;
        gboolean addable = te_settings_editor_adding_key(editor, row->name, text, &adding) &&
                           adding.result != TE_ADDING_NOTHING;
        const char *label = te_settings_editor_key_label(editor, text);
        char item[256];
        te_add_key_text(label != NULL ? label : text, item, sizeof(item));
        menu_add(taps, item, addable ? "keys.add" : NULL, row->name, text);
        g_free(text);
    }
    if (g_menu_model_get_n_items(G_MENU_MODEL(taps)) > 0)
        g_menu_append_section(menu, NULL, G_MENU_MODEL(taps));
    g_object_unref(taps);

    gtk_menu_button_set_menu_model(button, G_MENU_MODEL(menu));
    g_object_unref(menu);
}

GtkWidget *te_key_row_new(const TeAction *action) {
    KeyRow *row = g_new0(KeyRow, 1);
    row->name = g_strdup(action->name);
    row->label = g_strdup(action->label);
    char name[256];

    GtkWidget *keys = gtk_label_new(NULL);
    gtk_label_set_xalign(GTK_LABEL(keys), 1);
    gtk_label_set_selectable(GTK_LABEL(keys), TRUE);
    gtk_label_set_justify(GTK_LABEL(keys), GTK_JUSTIFY_RIGHT);
    gtk_label_set_wrap(GTK_LABEL(keys), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(keys), PANGO_WRAP_WORD_CHAR);
    /* Without these a long finding beside it squeezes a short key into pieces. */
    gtk_label_set_natural_wrap_mode(GTK_LABEL(keys), GTK_NATURAL_WRAP_NONE);
    gtk_widget_set_size_request(keys, 96, -1);
    gtk_label_set_max_width_chars(GTK_LABEL(keys), 16);
    PangoAttrList *attributes = pango_attr_list_new();
    pango_attr_list_insert(attributes, pango_attr_insert_hyphens_new(FALSE));
    gtk_label_set_attributes(GTK_LABEL(keys), attributes);
    pango_attr_list_unref(attributes);
    g_object_set_data_full(G_OBJECT(keys), "te-keys", g_strdup(action->name), g_free);

    row->record = gtk_button_new_with_label("錄製");
    te_record_name(row->label, name, sizeof(name));
    set_accessible_name(row->record, name);
    g_signal_connect(row->record, "clicked", G_CALLBACK(on_record_clicked), row);

    GtkWidget *more = gtk_menu_button_new();
    gtk_menu_button_set_label(GTK_MENU_BUTTON(more), "其他…");
    gtk_menu_button_set_create_popup_func(GTK_MENU_BUTTON(more), make_menu, row, NULL);
    te_more_name(row->label, name, sizeof(name));
    /* The focus goes to the button inside. */
    set_accessible_name(gtk_widget_get_first_child(more), name);

    GtkWidget *restore = gtk_button_new_with_label("還原");
    te_restore_name(row->label, name, sizeof(name));
    set_accessible_name(restore, name);
    g_object_set_data_full(G_OBJECT(restore), "te-restore", g_strdup(action->name), g_free);
    g_signal_connect(restore, "clicked", G_CALLBACK(on_restore_clicked), row);
    /* Its room stays, so that the buttons before it line up in every row. */
    GtkWidget *restore_slot = gtk_stack_new();
    gtk_stack_add_child(GTK_STACK(restore_slot), gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0));
    gtk_stack_add_child(GTK_STACK(restore_slot), restore);

    GtkWidget *idle = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_halign(idle, GTK_ALIGN_END);
    gtk_box_append(GTK_BOX(idle), keys);
    GtkWidget *buttons[] = {row->record, more, restore_slot};
    for (size_t i = 0; i < G_N_ELEMENTS(buttons); i++) {
        gtk_widget_set_valign(buttons[i], GTK_ALIGN_CENTER);
        gtk_box_append(GTK_BOX(idle), buttons[i]);
    }

    /* A button, so that no input method composes in it; its keys never reach it. */
    row->box = gtk_button_new();
    row->box_label = gtk_label_new(NULL);
    gtk_button_set_child(GTK_BUTTON(row->box), row->box_label);
    gtk_widget_set_size_request(row->box, 160, -1);
    gtk_widget_add_css_class(row->box, "suggested-action");
    te_record_name(row->label, name, sizeof(name));
    set_accessible_name(row->box, name);
    row->cancel = gtk_button_new_with_label("取消");
    te_cancel_recording_name(row->label, name, sizeof(name));
    set_accessible_name(row->cancel, name);
    g_signal_connect(row->cancel, "clicked", G_CALLBACK(on_cancel_clicked), NULL);

    GtkWidget *recording = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_halign(recording, GTK_ALIGN_END);
    gtk_widget_set_valign(row->box, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(row->cancel, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(recording), row->box);
    gtk_box_append(GTK_BOX(recording), row->cancel);

    /* Both states take the same room, so starting and stopping moves nothing else. */
    row->stack = gtk_stack_new();
    gtk_stack_add_named(GTK_STACK(row->stack), idle, "idle");
    gtk_stack_add_named(GTK_STACK(row->stack), recording, "recording");
    g_object_set_data_full(G_OBJECT(row->stack), ROW_KEY, row, row_free);

    GtkWidget *line = row_new(action->label, NULL, row->stack);
    GtkWidget *findings = wrapped_label(NULL);
    gtk_widget_set_visible(findings, FALSE);
    g_object_set_data_full(G_OBJECT(findings), "te-findings", g_strdup(action->name), g_free);
    GtkWidget *texts = gtk_widget_get_first_child(line);
    /* An action's name is short, and the keys beside it must not break it. */
    gtk_label_set_wrap(GTK_LABEL(gtk_widget_get_first_child(texts)), FALSE);
    gtk_box_append(GTK_BOX(texts), findings);
    return line;
}

/* The findings of the last check about `action`; notes dimmed, as the Windows window shows
 * them. */
static void show_findings(GtkWidget *label, TeSettingsEditor *editor, const char *action) {
    GString *text = g_string_new(NULL);
    gboolean serious = FALSE;
    TeKeyFinding finding;
    for (size_t i = 0; te_settings_editor_finding(editor, i, &finding); i++) {
        if (g_strcmp0(finding.action, action) != 0)
            continue;
        char line[512];
        te_finding_text(&finding, line, sizeof(line));
        g_string_append_printf(text, "%s%s", text->len > 0 ? "\n" : "", line);
        serious = serious || finding.level <= TE_FINDING_CONFLICT;
    }
    gtk_label_set_text(GTK_LABEL(label), text->str);
    gtk_widget_set_visible(label, text->len > 0);
    if (serious)
        gtk_widget_remove_css_class(label, "dim-label");
    else
        gtk_widget_add_css_class(label, "dim-label");
    g_string_free(text, TRUE);
}

void te_key_rows_show(GtkWidget *widget, TeSettingsEditor *editor) {
    GObject *object = G_OBJECT(widget);
    const char *keys_of = g_object_get_data(object, "te-keys");
    const char *findings_of = g_object_get_data(object, "te-findings");
    const char *restore_of = g_object_get_data(object, "te-restore");
    const char *setting = g_object_get_data(object, "te-name");
    if (keys_of != NULL) {
        /* A copy: labelling the keys replaces the editor's string. */
        char *keys = g_strdup(te_settings_editor_get(editor, keys_of));
        const char *label = keys != NULL ? te_settings_editor_key_label(editor, keys) : NULL;
        gtk_label_set_text(GTK_LABEL(widget), label != NULL ? label : "");
        g_free(keys);
    } else if (findings_of != NULL) {
        show_findings(widget, editor, findings_of);
    } else if (restore_of != NULL) {
        GtkWidget *slot = gtk_widget_get_parent(widget);
        gboolean custom = te_settings_editor_action_is_custom(editor, restore_of);
        gtk_stack_set_visible_child(GTK_STACK(slot),
                                    custom ? widget : gtk_widget_get_first_child(slot));
    } else if (setting != NULL) {
        /* The row, so its label greys out too. */
        gtk_widget_set_sensitive(gtk_widget_get_parent(widget),
                                 te_settings_editor_applies(editor, setting));
    } else {
        for (GtkWidget *child = gtk_widget_get_first_child(widget); child != NULL;
             child = gtk_widget_get_next_sibling(child))
            te_key_rows_show(child, editor);
    }
}
