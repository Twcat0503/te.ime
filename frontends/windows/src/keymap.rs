//! Windows virtual-key codes to platform-neutral key events.
//!
//! Zhuyin layouts are defined on US QWERTY key positions, and the te.ime profile is
//! registered for Traditional Chinese (Taiwan), whose keyboard layout is US. Virtual keys
//! are therefore read as US keys whatever character the active layout would produce.

use te_core::{Key, KeyEvent, Modifiers, Side};

pub mod vk {
    pub const BACK: u32 = 0x08;
    pub const TAB: u32 = 0x09;
    pub const RETURN: u32 = 0x0D;
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const MENU: u32 = 0x12;
    pub const CAPITAL: u32 = 0x14;
    pub const ESCAPE: u32 = 0x1B;
    pub const SPACE: u32 = 0x20;
    pub const PRIOR: u32 = 0x21;
    pub const NEXT: u32 = 0x22;
    pub const END: u32 = 0x23;
    pub const HOME: u32 = 0x24;
    pub const LEFT: u32 = 0x25;
    pub const UP: u32 = 0x26;
    pub const RIGHT: u32 = 0x27;
    pub const DOWN: u32 = 0x28;
    pub const INSERT: u32 = 0x2D;
    pub const DELETE: u32 = 0x2E;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const NUMPAD0: u32 = 0x60;
    pub const NUMPAD9: u32 = 0x69;
    pub const MULTIPLY: u32 = 0x6A;
    pub const ADD: u32 = 0x6B;
    pub const SUBTRACT: u32 = 0x6D;
    pub const DECIMAL: u32 = 0x6E;
    pub const DIVIDE: u32 = 0x6F;
    pub const F1: u32 = 0x70;
    pub const F24: u32 = 0x87;
    pub const LSHIFT: u32 = 0xA0;
    pub const RSHIFT: u32 = 0xA1;
    pub const LCONTROL: u32 = 0xA2;
    pub const RCONTROL: u32 = 0xA3;
    pub const LMENU: u32 = 0xA4;
    pub const RMENU: u32 = 0xA5;
}

/// Scan code of the right Shift key (set 1). Window messages report both Shift keys as
/// `VK_SHIFT`, so the side comes from the scan code.
const SCAN_RIGHT_SHIFT: u32 = 0x36;

/// Modifier keys held and the Caps Lock toggle, read when the key arrives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyState {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub win: bool,
    pub caps_lock: bool,
}

/// Scan code in bits 16..24 of a keystroke's `LPARAM`.
pub const fn scan_code(lparam: isize) -> u32 {
    ((lparam >> 16) & 0xFF) as u32
}

/// Bit 24 of a keystroke's `LPARAM`: window messages report both Control keys as
/// `VK_CONTROL` and both Alt keys as `VK_MENU`, the right one with this bit.
pub const fn extended(lparam: isize) -> bool {
    (lparam >> 24) & 1 != 0
}

pub fn key_event(
    vk: u32,
    scan: u32,
    extended: bool,
    state: KeyState,
    released: bool,
    time_ms: u32,
) -> KeyEvent {
    let mut modifiers = Modifiers::NONE;
    for (held, flag) in [
        (state.shift, Modifiers::SHIFT),
        (state.control, Modifiers::CONTROL),
        (state.alt, Modifiers::ALT),
        (state.win, Modifiers::SUPER),
        (state.caps_lock, Modifiers::CAPS_LOCK),
    ] {
        if held {
            modifiers = modifiers | flag;
        }
    }
    let key = match vk {
        vk::SPACE => Key::Space,
        vk::RETURN => Key::Enter,
        vk::BACK => Key::Backspace,
        vk::ESCAPE => Key::Escape,
        vk::TAB => Key::Tab,
        vk::PRIOR => Key::PageUp,
        vk::NEXT => Key::PageDown,
        vk::END => Key::End,
        vk::HOME => Key::Home,
        vk::LEFT => Key::Left,
        vk::RIGHT => Key::Right,
        vk::UP => Key::Up,
        vk::DOWN => Key::Down,
        vk::DELETE => Key::Delete,
        vk::INSERT => Key::Insert,
        vk::F1..=vk::F24 => Key::Function((vk - vk::F1 + 1) as u8),
        vk::LSHIFT => Key::Shift(Side::Left),
        vk::RSHIFT => Key::Shift(Side::Right),
        vk::SHIFT if scan == SCAN_RIGHT_SHIFT => Key::Shift(Side::Right),
        vk::SHIFT => Key::Shift(Side::Left),
        vk::CONTROL if extended => Key::Control(Side::Right),
        vk::CONTROL | vk::LCONTROL => Key::Control(Side::Left),
        vk::RCONTROL => Key::Control(Side::Right),
        vk::MENU if extended => Key::Alt(Side::Right),
        vk::MENU | vk::LMENU => Key::Alt(Side::Left),
        vk::RMENU => Key::Alt(Side::Right),
        vk::LWIN => Key::Super(Side::Left),
        vk::RWIN => Key::Super(Side::Right),
        vk::CAPITAL => Key::CapsLock,
        _ => match keypad_char(vk) {
            Some(c) => {
                modifiers = modifiers | Modifiers::KEYPAD;
                Key::Char(c)
            }
            None => us_char(vk, state).map_or(Key::Other, Key::Char),
        },
    };
    KeyEvent {
        key,
        modifiers,
        released,
        time_ms,
    }
}

/// Numeric keypad keys with Num Lock on; with it off they arrive as navigation keys.
fn keypad_char(vk: u32) -> Option<char> {
    let c = match vk {
        vk::NUMPAD0..=vk::NUMPAD9 => char::from(b'0' + (vk - vk::NUMPAD0) as u8),
        vk::MULTIPLY => '*',
        vk::ADD => '+',
        vk::SUBTRACT => '-',
        vk::DECIMAL => '.',
        vk::DIVIDE => '/',
        _ => return None,
    };
    Some(c)
}

/// The character a US layout types. Letters follow Caps Lock like X11 keysyms do (the
/// core looks Zhuyin keys up case-insensitively and decides the English case itself).
fn us_char(vk: u32, state: KeyState) -> Option<char> {
    if (0x41..=0x5A).contains(&vk) {
        let upper = char::from(vk as u8);
        return Some(if state.shift != state.caps_lock {
            upper
        } else {
            upper.to_ascii_lowercase()
        });
    }
    let (plain, shifted) = match vk {
        0x30..=0x39 => {
            let digit = (vk - 0x30) as usize;
            (b'0' + digit as u8, b")!@#$%^&*("[digit])
        }
        0xBA => (b';', b':'),
        0xBB => (b'=', b'+'),
        0xBC => (b',', b'<'),
        0xBD => (b'-', b'_'),
        0xBE => (b'.', b'>'),
        0xBF => (b'/', b'?'),
        0xC0 => (b'`', b'~'),
        0xDB => (b'[', b'{'),
        0xDC => (b'\\', b'|'),
        0xDD => (b']', b'}'),
        0xDE => (b'\'', b'"'),
        _ => return None,
    };
    Some(char::from(if state.shift { shifted } else { plain }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: KeyState = KeyState {
        shift: true,
        control: false,
        alt: false,
        win: false,
        caps_lock: false,
    };

    fn key(vk: u32, state: KeyState) -> Key {
        key_event(vk, 0, false, state, false, 0).key
    }

    #[test]
    fn letters_follow_shift_and_caps_lock() {
        let caps = KeyState {
            caps_lock: true,
            ..KeyState::default()
        };
        let both = KeyState {
            caps_lock: true,
            ..SHIFT
        };
        assert_eq!(key(0x4A, KeyState::default()), Key::Char('j'));
        assert_eq!(key(0x4A, SHIFT), Key::Char('J'));
        assert_eq!(key(0x4A, caps), Key::Char('J'));
        assert_eq!(key(0x4A, both), Key::Char('j'));
    }

    #[test]
    fn digits_and_punctuation_use_us_positions() {
        assert_eq!(key(0x33, KeyState::default()), Key::Char('3'));
        assert_eq!(key(0x33, SHIFT), Key::Char('#'));
        assert_eq!(key(0xBD, KeyState::default()), Key::Char('-'));
        assert_eq!(key(0xBA, SHIFT), Key::Char(':'));
        assert_eq!(key(0xDE, SHIFT), Key::Char('"'));
        assert_eq!(key(0xC0, KeyState::default()), Key::Char('`'));
    }

    #[test]
    fn shift_side_comes_from_the_scan_code() {
        let lparam_right: isize = 0x0036_0001;
        let scan = scan_code(lparam_right);
        assert_eq!(scan, SCAN_RIGHT_SHIFT);
        let right = key_event(vk::SHIFT, scan, false, SHIFT, true, 7);
        assert_eq!(right.key, Key::Shift(Side::Right));
        assert!(right.released);
        assert_eq!(right.time_ms, 7);
        assert_eq!(
            key_event(vk::SHIFT, 0x2A, false, SHIFT, false, 0).key,
            Key::Shift(Side::Left)
        );
        assert_eq!(key(vk::RSHIFT, SHIFT), Key::Shift(Side::Right));
    }

    #[test]
    fn keypad_types_digits_with_the_keypad_flag() {
        let event = key_event(vk::NUMPAD0 + 7, 0, false, KeyState::default(), false, 0);
        assert_eq!(event.key, Key::Char('7'));
        assert!(event.modifiers.contains(Modifiers::KEYPAD));
        assert_eq!(key(vk::DIVIDE, KeyState::default()), Key::Char('/'));
    }

    #[test]
    fn modifier_keys_come_with_their_side() {
        let none = KeyState::default();
        let lparam_right_control: isize = 0x011D_0001;
        assert!(extended(lparam_right_control));
        assert!(!extended(0x001D_0001));
        let side = |vk, extended| key_event(vk, 0x1D, extended, none, false, 0).key;
        assert_eq!(side(vk::CONTROL, false), Key::Control(Side::Left));
        assert_eq!(side(vk::CONTROL, true), Key::Control(Side::Right));
        assert_eq!(side(vk::MENU, false), Key::Alt(Side::Left));
        assert_eq!(side(vk::MENU, true), Key::Alt(Side::Right));
        assert_eq!(key(vk::LCONTROL, none), Key::Control(Side::Left));
        assert_eq!(key(vk::RCONTROL, none), Key::Control(Side::Right));
        assert_eq!(key(vk::LMENU, none), Key::Alt(Side::Left));
        assert_eq!(key(vk::RMENU, none), Key::Alt(Side::Right));
        assert_eq!(key(vk::LWIN, none), Key::Super(Side::Left));
        assert_eq!(key(vk::RWIN, none), Key::Super(Side::Right));
        assert_eq!(key(vk::CAPITAL, none), Key::CapsLock);
    }

    #[test]
    fn function_keys_and_unknown_keys() {
        assert_eq!(key(vk::F1, KeyState::default()), Key::Function(1));
        assert_eq!(key(vk::F24, KeyState::default()), Key::Function(24));
        assert_eq!(key(vk::INSERT, KeyState::default()), Key::Insert);
        assert_eq!(key(vk::F24 + 1, KeyState::default()), Key::Other);
        let state = KeyState {
            control: true,
            win: true,
            caps_lock: true,
            ..KeyState::default()
        };
        let modifiers = key_event(0x43, 0, false, state, false, 0).modifiers;
        assert!(modifiers.contains(Modifiers::CONTROL | Modifiers::SUPER | Modifiers::CAPS_LOCK));
        assert!(!modifiers.contains(Modifiers::SHIFT));
    }

    #[test]
    fn editing_and_navigation_keys_map_directly() {
        assert_eq!(key(vk::DELETE, KeyState::default()), Key::Delete);
        assert_eq!(key(vk::HOME, KeyState::default()), Key::Home);
        assert_eq!(key(vk::END, KeyState::default()), Key::End);
        assert_eq!(key(vk::PRIOR, KeyState::default()), Key::PageUp);
        assert_eq!(key(vk::NEXT, KeyState::default()), Key::PageDown);
    }
}
