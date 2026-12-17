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
    Insert,
    /// F1 to F24.
    Function(u8),
    /// Shift on its own; frontends must report both press and release so a lone tap can
    /// toggle the input mode.
    Shift(Side),
    /// Control on its own, pressed and released like Shift: a lone tap can be bound to an
    /// action (docs/adr/0035-keymap-actions-and-presets.md).
    Control(Side),
    Alt(Side),
    Super(Side),
    CapsLock,
    /// Any other modifier key on its own, such as Fn, or one the frontend cannot tell apart.
    Modifier,
    Other,
}

impl Key {
    /// A modifier key other than Shift: never consumed, and it tells the engine that a held
    /// Shift is part of a combination.
    pub const fn is_modifier(self) -> bool {
        matches!(
            self,
            Key::Control(_) | Key::Alt(_) | Key::Super(_) | Key::CapsLock | Key::Modifier
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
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

/// The modifiers a [`Hotkey`] is made of.
pub(crate) const HOTKEY_MODIFIERS: u32 =
    Modifiers::SHIFT.0 | Modifiers::CONTROL.0 | Modifiers::ALT.0 | Modifiers::SUPER.0;

/// The unshifted key of a US layout that types `c`, and whether that takes Shift. Frontends
/// report the shifted character (`>`), except macOS with Control held (`.`).
pub(crate) const fn us_key(c: char) -> (char, bool) {
    let base = match c {
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        '~' => '`',
        _ => return (c, false),
    };
    (base, true)
}

/// The key of a [`Hotkey`]: Space, or a character key by its unshifted US character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HotkeyKey {
    Space,
    Char(char),
}

/// A key combination the user binds to an action, such as Ctrl+. for switching the width of
/// punctuation (docs/adr/0034-punctuation-width.md). It always has a modifier, so typing alone
/// never triggers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub(crate) key: HotkeyKey,
    pub(crate) modifiers: Modifiers,
}

impl Hotkey {
    /// Modifiers joined to a key by `+`, any case: `ctrl` (`control`), `alt` (`option`),
    /// `shift`, `super` (`win`, `cmd`, `command`), then `space` or one printable ASCII
    /// character. A shifted symbol takes Shift (`ctrl+>` is `ctrl+shift+.`); a letter is one
    /// key in either case. `None` for anything else, or without a modifier.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let mut rest = text.as_str();
        let mut modifiers = Modifiers::NONE;
        while let Some((name, after)) = rest.split_once('+')
            && !after.is_empty()
        {
            let modifier = match name.trim() {
                "ctrl" | "control" => Modifiers::CONTROL,
                "alt" | "option" => Modifiers::ALT,
                "shift" => Modifiers::SHIFT,
                "super" | "win" | "cmd" | "command" => Modifiers::SUPER,
                _ => break,
            };
            modifiers = modifiers | modifier;
            rest = after;
        }
        let rest = rest.trim();
        let key = if rest == "space" {
            HotkeyKey::Space
        } else {
            let mut chars = rest.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return None;
            };
            if !c.is_ascii_graphic() {
                return None;
            }
            let (base, shifted) = us_key(c);
            if shifted {
                modifiers = modifiers | Modifiers::SHIFT;
            }
            HotkeyKey::Char(base)
        };
        (modifiers.0 != 0).then_some(Self { key, modifiers })
    }

    /// As the settings file writes it, e.g. `ctrl+shift+.`.
    pub fn to_text(self) -> String {
        let mut parts: Vec<String> = [
            (Modifiers::CONTROL, "ctrl"),
            (Modifiers::ALT, "alt"),
            (Modifiers::SHIFT, "shift"),
            (Modifiers::SUPER, "super"),
        ]
        .iter()
        .filter(|(modifier, _)| self.modifiers.contains(*modifier))
        .map(|(_, name)| (*name).to_owned())
        .collect();
        parts.push(match self.key {
            HotkeyKey::Space => "space".to_owned(),
            HotkeyKey::Char(c) => c.to_string(),
        });
        parts.join("+")
    }

    /// Whether `event` presses this combination, whichever character the frontend reported
    /// for it. Caps Lock does not matter; keypad keys never match.
    pub fn matches(self, event: KeyEvent) -> bool {
        if event.released || event.modifiers.contains(Modifiers::KEYPAD) {
            return false;
        }
        let mut modifiers = Modifiers(event.modifiers.0 & HOTKEY_MODIFIERS);
        let key = match event.key {
            Key::Space => HotkeyKey::Space,
            Key::Char(c) if c.is_ascii_alphabetic() => HotkeyKey::Char(c.to_ascii_lowercase()),
            Key::Char(c) => {
                let (base, shifted) = us_key(c);
                if shifted {
                    modifiers = modifiers | Modifiers::SHIFT;
                }
                HotkeyKey::Char(base)
            }
            _ => return false,
        };
        key == self.key && modifiers == self.modifiers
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
    fn hotkeys_read_and_write_one_form() {
        let cases = [
            ("ctrl+.", "ctrl+."),
            (" Control + Shift + . ", "ctrl+shift+."),
            ("ctrl+>", "ctrl+shift+."),
            ("SHIFT+SPACE", "shift+space"),
            ("cmd+alt+p", "alt+super+p"),
            ("ctrl+A", "ctrl+a"),
            ("ctrl++", "ctrl+shift+="),
            ("ctrl+=", "ctrl+="),
            ("win+;", "super+;"),
        ];
        for (text, written) in cases {
            let hotkey = Hotkey::parse(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(hotkey.to_text(), written);
            assert_eq!(Hotkey::parse(written), Some(hotkey));
        }
        // No modifier, no key, two keys, an unknown name, or a key outside printable ASCII
        for text in [
            "", ".", "space", "ctrl", "ctrl+", "ctrl+ab", "hyper+.", "ctrl+，", "ctrl+\t",
        ] {
            assert_eq!(Hotkey::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn hotkeys_match_what_each_platform_reports() {
        let press = |c: char, modifiers| KeyEvent::press(Key::Char(c)).with_modifiers(modifiers);
        let ctrl_shift = Modifiers::CONTROL | Modifiers::SHIFT;
        let period = Hotkey::parse("ctrl+shift+.").unwrap();
        // Windows and Linux report Shift's character, macOS with Control does not
        assert!(period.matches(press('>', ctrl_shift)));
        assert!(period.matches(press('.', ctrl_shift)));
        assert!(period.matches(press('>', ctrl_shift | Modifiers::CAPS_LOCK)));
        assert!(!period.matches(press('.', Modifiers::CONTROL)));
        assert!(!period.matches(press('>', ctrl_shift | Modifiers::ALT)));
        assert!(!period.matches(press('.', ctrl_shift | Modifiers::KEYPAD)));
        assert!(!period.matches(KeyEvent::release(Key::Char('>')).with_modifiers(ctrl_shift)));
        let letter = Hotkey::parse("ctrl+p").unwrap();
        assert!(letter.matches(press('p', Modifiers::CONTROL)));
        assert!(letter.matches(press('P', Modifiers::CONTROL | Modifiers::CAPS_LOCK)));
        assert!(!letter.matches(press('P', ctrl_shift)));
        let space = Hotkey::parse("shift+space").unwrap();
        assert!(space.matches(KeyEvent::press(Key::Space).with_modifiers(Modifiers::SHIFT)));
        assert!(!space.matches(KeyEvent::press(Key::Space)));
        assert!(!space.matches(KeyEvent::press(Key::Enter).with_modifiers(Modifiers::SHIFT)));
    }

    #[test]
    fn shortcut_modifiers() {
        assert!(!Modifiers::SHIFT.has_shortcut_modifier());
        assert!(!Modifiers::CAPS_LOCK.has_shortcut_modifier());
        assert!(Modifiers::CONTROL.has_shortcut_modifier());
        assert!((Modifiers::SHIFT | Modifiers::SUPER).has_shortcut_modifier());
    }
}
