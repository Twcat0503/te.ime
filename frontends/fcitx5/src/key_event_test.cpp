#include "fcitx_key.h"

#include <cstdio>
#include <string>

namespace {

int failures = 0;

// Through a fcitx::KeyEvent, which holds both the normalized and the raw key.
TeKeyEvent converted(fcitx::KeySym sym, fcitx::KeyStates states) {
    const fcitx::KeyEvent event(nullptr, fcitx::Key(sym, states), false, 0);
    return teime::toTeKey(event, 0);
}

void expect(const char *what, fcitx::KeySym sym, fcitx::KeyStates states, uint32_t kind,
            uint32_t codepoint, uint32_t modifiers) {
    const TeKeyEvent te = converted(sym, states);
    if (te.kind != kind || te.codepoint != codepoint || te.modifiers != modifiers) {
        std::fprintf(stderr, "%s: kind %u codepoint %#x modifiers %#x, want %u %#x %#x\n", what,
                     te.kind, te.codepoint, te.modifiers, kind, codepoint, modifiers);
        failures++;
    }
}

void typingKeepsTheCapital() {
    TeEngine *engine = te_engine_new();
    te_engine_set_mode(engine, TE_MODE_SMART);
    te_engine_process_key(engine, converted(FcitxKey_H, fcitx::KeyState::Shift));
    te_engine_process_key(engine, converted(FcitxKey_i, fcitx::KeyState::NoState));
    const std::string preedit = te_engine_preedit(engine);
    if (preedit != "Hi") {
        std::fprintf(stderr, "Shift+H, i: preedit %s, want Hi\n", preedit.c_str());
        failures++;
    }
    te_engine_free(engine);
}

} // namespace

int main() {
    using fcitx::KeyState;
    expect("Shift+H", FcitxKey_H, KeyState::Shift, TE_KEY_CHAR, 'H', TE_MOD_SHIFT);
    expect("Shift+1", FcitxKey_exclam, KeyState::Shift, TE_KEY_CHAR, '!', TE_MOD_SHIFT);
    expect("Caps Lock A", FcitxKey_A, KeyState::CapsLock, TE_KEY_CHAR, 'A', TE_MOD_CAPS_LOCK);
    expect("Ctrl+a", FcitxKey_a, KeyState::Ctrl, TE_KEY_CHAR, 'a', TE_MOD_CONTROL);
    expect("Ctrl+Shift+period", FcitxKey_greater, KeyState::Ctrl_Shift, TE_KEY_CHAR, '>',
           TE_MOD_CONTROL | TE_MOD_SHIFT);
    expect("Shift+Tab", FcitxKey_ISO_Left_Tab, KeyState::Shift, TE_KEY_TAB, 0, TE_MOD_SHIFT);
    expect("Super2 (virtual Super)", FcitxKey_a, KeyState::Super2, TE_KEY_CHAR, 'a', TE_MOD_SUPER);
    typingKeepsTheCapital();
    return failures == 0 ? 0 : 1;
}
