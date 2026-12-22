#include "key_event.h"

#include <xkbcommon/xkbcommon-keysyms.h>

static uint32_t key_kind(uint32_t keysym) {
    switch (keysym) {
    case XKB_KEY_space:
        return TE_KEY_SPACE;
    case XKB_KEY_Return:
    case XKB_KEY_KP_Enter:
        return TE_KEY_ENTER;
    case XKB_KEY_BackSpace:
        return TE_KEY_BACKSPACE;
    case XKB_KEY_Delete:
        return TE_KEY_DELETE;
    case XKB_KEY_Escape:
        return TE_KEY_ESCAPE;
    case XKB_KEY_Tab:
    /* What X layouts give for Shift+Tab. */
    case XKB_KEY_ISO_Left_Tab:
        return TE_KEY_TAB;
    case XKB_KEY_Home:
        return TE_KEY_HOME;
    case XKB_KEY_End:
        return TE_KEY_END;
    case XKB_KEY_Page_Up:
        return TE_KEY_PAGE_UP;
    case XKB_KEY_Page_Down:
        return TE_KEY_PAGE_DOWN;
    case XKB_KEY_Left:
        return TE_KEY_LEFT;
    case XKB_KEY_Right:
        return TE_KEY_RIGHT;
    case XKB_KEY_Up:
        return TE_KEY_UP;
    case XKB_KEY_Down:
        return TE_KEY_DOWN;
    case XKB_KEY_Shift_L:
        return TE_KEY_SHIFT_LEFT;
    case XKB_KEY_Shift_R:
        return TE_KEY_SHIFT_RIGHT;
    case XKB_KEY_Insert:
        return TE_KEY_INSERT;
    case XKB_KEY_Control_L:
        return TE_KEY_CONTROL_LEFT;
    case XKB_KEY_Control_R:
        return TE_KEY_CONTROL_RIGHT;
    case XKB_KEY_Alt_L:
        return TE_KEY_ALT_LEFT;
    case XKB_KEY_Alt_R:
        return TE_KEY_ALT_RIGHT;
    case XKB_KEY_Super_L:
        return TE_KEY_SUPER_LEFT;
    case XKB_KEY_Super_R:
        return TE_KEY_SUPER_RIGHT;
    case XKB_KEY_Caps_Lock:
        return TE_KEY_CAPS_LOCK;
    case XKB_KEY_Meta_L:
    case XKB_KEY_Meta_R:
    case XKB_KEY_Hyper_L:
    case XKB_KEY_Hyper_R:
    case XKB_KEY_Shift_Lock:
    case XKB_KEY_ISO_Level3_Shift:
    case XKB_KEY_ISO_Level5_Shift:
    case XKB_KEY_Mode_switch:
        return TE_KEY_MODIFIER;
    default:
        return TE_KEY_OTHER;
    }
}

TeKeyEvent te_linux_key_event(uint32_t keysym, uint32_t character, uint32_t modifiers,
                              bool released, uint32_t time_ms) {
    TeKeyEvent event = {
        .kind = key_kind(keysym),
        .codepoint = 0,
        .modifiers = modifiers,
        .released = released,
        .time_ms = time_ms,
    };
    if (keysym >= XKB_KEY_KP_Space && keysym <= XKB_KEY_KP_Equal)
        event.modifiers |= TE_MOD_KEYPAD;
    if (event.kind != TE_KEY_OTHER)
        return event;

    if (keysym >= XKB_KEY_F1 && keysym <= XKB_KEY_F24) {
        event.kind = TE_KEY_FUNCTION;
        event.codepoint = keysym - XKB_KEY_F1 + 1;
    } else if (character >= 0x20 && !(character >= 0x7f && character <= 0x9f)) {
        /* Toolkits give control characters for keys such as Linefeed; they type nothing. */
        event.kind = TE_KEY_CHAR;
        event.codepoint = character;
    }
    return event;
}
