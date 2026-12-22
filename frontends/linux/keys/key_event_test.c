#include "key_event.h"

#include <stdio.h>

#include <xkbcommon/xkbcommon-keysyms.h>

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

static void expect(uint32_t keysym, uint32_t character, uint32_t modifiers, uint32_t kind,
                   uint32_t codepoint, uint32_t expected_modifiers) {
    const TeKeyEvent event = te_linux_key_event(keysym, character, modifiers, false, 7);
    CHECK(event.kind == kind && event.codepoint == codepoint &&
              event.modifiers == expected_modifiers,
          "keysym %#x: kind %u codepoint %#x modifiers %#x, want %u %#x %#x", keysym, event.kind,
          event.codepoint, event.modifiers, kind, codepoint, expected_modifiers);
}

static void named_keys(void) {
    static const struct {
        uint32_t keysym;
        uint32_t kind;
    } keys[] = {
        {XKB_KEY_space, TE_KEY_SPACE},
        {XKB_KEY_Return, TE_KEY_ENTER},
        {XKB_KEY_BackSpace, TE_KEY_BACKSPACE},
        {XKB_KEY_Delete, TE_KEY_DELETE},
        {XKB_KEY_Escape, TE_KEY_ESCAPE},
        {XKB_KEY_Tab, TE_KEY_TAB},
        {XKB_KEY_ISO_Left_Tab, TE_KEY_TAB},
        {XKB_KEY_Home, TE_KEY_HOME},
        {XKB_KEY_End, TE_KEY_END},
        {XKB_KEY_Page_Up, TE_KEY_PAGE_UP},
        {XKB_KEY_Page_Down, TE_KEY_PAGE_DOWN},
        {XKB_KEY_Left, TE_KEY_LEFT},
        {XKB_KEY_Right, TE_KEY_RIGHT},
        {XKB_KEY_Up, TE_KEY_UP},
        {XKB_KEY_Down, TE_KEY_DOWN},
        {XKB_KEY_Shift_L, TE_KEY_SHIFT_LEFT},
        {XKB_KEY_Shift_R, TE_KEY_SHIFT_RIGHT},
        {XKB_KEY_Insert, TE_KEY_INSERT},
        {XKB_KEY_Control_L, TE_KEY_CONTROL_LEFT},
        {XKB_KEY_Control_R, TE_KEY_CONTROL_RIGHT},
        {XKB_KEY_Alt_L, TE_KEY_ALT_LEFT},
        {XKB_KEY_Alt_R, TE_KEY_ALT_RIGHT},
        {XKB_KEY_Super_L, TE_KEY_SUPER_LEFT},
        {XKB_KEY_Super_R, TE_KEY_SUPER_RIGHT},
        {XKB_KEY_Caps_Lock, TE_KEY_CAPS_LOCK},
        {XKB_KEY_Meta_L, TE_KEY_MODIFIER},
        {XKB_KEY_Meta_R, TE_KEY_MODIFIER},
        {XKB_KEY_Hyper_L, TE_KEY_MODIFIER},
        {XKB_KEY_Hyper_R, TE_KEY_MODIFIER},
        {XKB_KEY_Shift_Lock, TE_KEY_MODIFIER},
        {XKB_KEY_ISO_Level3_Shift, TE_KEY_MODIFIER},
        {XKB_KEY_ISO_Level5_Shift, TE_KEY_MODIFIER},
        {XKB_KEY_Mode_switch, TE_KEY_MODIFIER},
        {XKB_KEY_Num_Lock, TE_KEY_OTHER},
        {XKB_KEY_F25, TE_KEY_OTHER},
    };
    for (size_t i = 0; i < sizeof(keys) / sizeof(keys[0]); i++)
        expect(keys[i].keysym, 0, TE_MOD_SHIFT, keys[i].kind, 0, TE_MOD_SHIFT);
    /* A named key stays named although toolkits give it a character. */
    expect(XKB_KEY_space, ' ', 0, TE_KEY_SPACE, 0, 0);
    expect(XKB_KEY_Return, '\r', 0, TE_KEY_ENTER, 0, 0);
    expect(XKB_KEY_ISO_Left_Tab, 0, TE_MOD_SHIFT, TE_KEY_TAB, 0, TE_MOD_SHIFT);
}

static void function_and_keypad_keys(void) {
    expect(XKB_KEY_F1, 0, 0, TE_KEY_FUNCTION, 1, 0);
    expect(XKB_KEY_F24, 0, 0, TE_KEY_FUNCTION, 24, 0);
    expect(XKB_KEY_F25, 0, 0, TE_KEY_OTHER, 0, 0);
    expect(XKB_KEY_KP_1, '1', 0, TE_KEY_CHAR, '1', TE_MOD_KEYPAD);
    expect(XKB_KEY_KP_Enter, '\r', 0, TE_KEY_ENTER, 0, TE_MOD_KEYPAD);
    expect(XKB_KEY_KP_Space, ' ', 0, TE_KEY_CHAR, ' ', TE_MOD_KEYPAD);
    expect(XKB_KEY_KP_Equal, '=', 0, TE_KEY_CHAR, '=', TE_MOD_KEYPAD);
    expect(XKB_KEY_KP_Home, 0, 0, TE_KEY_OTHER, 0, TE_MOD_KEYPAD);
}

static void characters(void) {
    expect(XKB_KEY_a, 'a', TE_MOD_CONTROL, TE_KEY_CHAR, 'a', TE_MOD_CONTROL);
    expect(XKB_KEY_H, 'H', TE_MOD_SHIFT, TE_KEY_CHAR, 'H', TE_MOD_SHIFT);
    expect(XKB_KEY_A, 'A', TE_MOD_CAPS_LOCK, TE_KEY_CHAR, 'A', TE_MOD_CAPS_LOCK);
    expect(XKB_KEY_greater, '>', TE_MOD_SHIFT | TE_MOD_CONTROL, TE_KEY_CHAR, '>',
           TE_MOD_SHIFT | TE_MOD_CONTROL);
    expect(XKB_KEY_nobreakspace, 0xa0, 0, TE_KEY_CHAR, 0xa0, 0);
    expect(XKB_KEY_Linefeed, '\n', 0, TE_KEY_OTHER, 0, 0);
    expect(XKB_KEY_Clear, 0x1f, 0, TE_KEY_OTHER, 0, 0);
    expect(XKB_KEY_VoidSymbol, 0x7f, 0, TE_KEY_OTHER, 0, 0);
    expect(XKB_KEY_VoidSymbol, 0x9f, 0, TE_KEY_OTHER, 0, 0);
    expect(XKB_KEY_dead_acute, 0, 0, TE_KEY_OTHER, 0, 0);
}

static void release_and_time_pass_through(void) {
    const TeKeyEvent press = te_linux_key_event(XKB_KEY_Shift_L, 0, 0, false, 5);
    const TeKeyEvent release =
        te_linux_key_event(XKB_KEY_Shift_L, 0, TE_MOD_SHIFT, true, UINT32_MAX);
    CHECK(!press.released && press.time_ms == 5, "press %d %u", press.released, press.time_ms);
    CHECK(release.released && release.time_ms == UINT32_MAX, "release %d %u", release.released,
          release.time_ms);
}

int main(void) {
    named_keys();
    function_and_keypad_keys();
    characters();
    release_and_time_pass_through();
    if (failures > 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    puts("key events: OK");
    return 0;
}
