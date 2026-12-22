/* X keysyms to core key events, shared by every Linux program that reads keys, so that a key is
 * the same event wherever it is typed. */
#pragma once

#include <te_ime.h>

#ifdef __cplusplus
extern "C" {
#endif

/* `keysym` is an X keysym (IBus, GDK and Fcitx5 share the numbers), as typed: with its case and
 * not normalized by the toolkit. `character` is the toolkit's Unicode character for it, or 0.
 * `modifiers` is a set of TE_MOD_* bits; TE_MOD_KEYPAD is added here. */
TeKeyEvent te_linux_key_event(uint32_t keysym, uint32_t character, uint32_t modifiers,
                              bool released, uint32_t time_ms);

#ifdef __cplusplus
}
#endif
