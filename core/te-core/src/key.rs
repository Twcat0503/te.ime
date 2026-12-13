use std::ops::BitOr;

/// Platform-neutral key. Frontends report characters as produced by a US QWERTY layout,
/// because Zhuyin keyboard layouts are defined on those key positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Space,
    Enter,
    Backspace,
    Delete,
    Escape,
    Tab,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    /// Shift on its own; frontends must report both press and release so a lone tap can
    /// toggle the input mode.
    Shift(ShiftSide),
    /// Any other modifier key on its own (Ctrl, Alt/Option, Super/Command, Caps Lock, Fn).
    /// Never consumed; it tells the engine that a held Shift is part of a combination.
    Modifier,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers(u32);

impl Modifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 0);
    pub const CONTROL: Self = Self(1 << 1);
    pub const ALT: Self = Self(1 << 2);
    pub const SUPER: Self = Self(1 << 3);
    pub const CAPS_LOCK: Self = Self(1 << 4);
    /// The key is on the numeric keypad: it always types its own character.
    pub const KEYPAD: Self = Self(1 << 5);

    const KNOWN: u32 = 0b11_1111;

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::KNOWN)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Control, Alt or Super/Command held: the key is a shortcut, not text input.
    pub const fn has_shortcut_modifier(self) -> bool {
        self.0 & (Self::CONTROL.0 | Self::ALT.0 | Self::SUPER.0) != 0
    }
}

impl BitOr for Modifiers {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub modifiers: Modifiers,
    pub released: bool,
    /// Monotonic milliseconds, allowed to wrap around. The engine only compares events with
    /// each other (how long Shift was held), so tests stay deterministic.
    pub time_ms: u32,
}

impl KeyEvent {
    pub const fn press(key: Key) -> Self {
        Self {
            key,
            modifiers: Modifiers::NONE,
            released: false,
            time_ms: 0,
        }
    }

    pub const fn release(key: Key) -> Self {
        Self {
            released: true,
            ..Self::press(key)
        }
    }

    pub const fn with_modifiers(mut self, modifiers: Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }

    pub const fn at(mut self, time_ms: u32) -> Self {
        self.time_ms = time_ms;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_truncate_unknown_bits() {
        let m = Modifiers::from_bits_truncate(0xFFFF_FFFF);
        assert_eq!(m.bits(), 0b11_1111);
        assert!(m.contains(Modifiers::SHIFT | Modifiers::CAPS_LOCK));
    }

    #[test]
    fn events_default_to_time_zero() {
        let event = KeyEvent::press(Key::Enter).with_modifiers(Modifiers::SHIFT);
        assert_eq!(event.time_ms, 0);
        assert_eq!(event.at(42).time_ms, 42);
        assert_eq!(KeyEvent::release(Key::Enter).time_ms, 0);
    }

    #[test]
    fn shortcut_modifiers() {
        assert!(!Modifiers::SHIFT.has_shortcut_modifier());
        assert!(!Modifiers::CAPS_LOCK.has_shortcut_modifier());
        assert!(Modifiers::CONTROL.has_shortcut_modifier());
        assert!((Modifiers::SHIFT | Modifiers::SUPER).has_shortcut_modifier());
    }
}
