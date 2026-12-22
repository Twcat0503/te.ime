#pragma once

#include <fcitx-utils/key.h>
#include <fcitx/event.h>

#include <key_event.h>

namespace teime {

inline TeKeyEvent toTeKey(const fcitx::KeyEvent &event, uint32_t timeMs) {
    // Not key(): Fcitx5 normalizes it for hotkey matching, which drops Caps Lock and the Shift of
    // letters and symbols, and makes Ctrl+a into Ctrl+A.
    const fcitx::Key &key = event.rawKey();

    uint32_t modifiers = 0;
    const fcitx::KeyStates states = key.states();
    if (states.test(fcitx::KeyState::Shift))
        modifiers |= TE_MOD_SHIFT;
    if (states.test(fcitx::KeyState::Ctrl))
        modifiers |= TE_MOD_CONTROL;
    if (states.test(fcitx::KeyState::Alt))
        modifiers |= TE_MOD_ALT;
    // Super2 is GTK's virtual Super, which only key() folds into Super.
    if (states.testAny(fcitx::KeyStates{fcitx::KeyState::Super, fcitx::KeyState::Super2}))
        modifiers |= TE_MOD_SUPER;
    if (states.test(fcitx::KeyState::CapsLock))
        modifiers |= TE_MOD_CAPS_LOCK;

    return te_linux_key_event(key.sym(), fcitx::Key::keySymToUnicode(key.sym()), modifiers,
                              event.isRelease(), timeMs);
}

} // namespace teime
