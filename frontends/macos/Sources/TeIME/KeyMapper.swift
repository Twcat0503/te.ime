import AppKit
import CTeIME
import KeyMapping
import Carbon.HIToolbox

/// NSEvent → TeKeyEvent. The controller forces the US keyboard layout on the client, so
/// characters correspond to US QWERTY positions as the core expects.
enum KeyMapper {
    static func map(_ event: NSEvent) -> TeKeyEvent? {
        let modifiers = modifierBits(event.modifierFlags)
        let time = UInt32(truncatingIfNeeded: Int64(event.timestamp * 1000))
        switch event.type {
        case .flagsChanged:
            // No public API reports a lone Shift tap; the core detects it from press/release
            // pairs. Other modifiers are reported too: the system swallows the middle key of
            // shortcuts such as Cmd+Shift+4, so a Shift held across them must not look lone.
            guard let modifier = modifierKey(Int(event.keyCode)) else { return nil }
            let released = !event.modifierFlags.contains(modifier.flag)
            return TeKeyEvent(
                kind: UInt32(modifier.kind), codepoint: 0, modifiers: modifiers, released: released,
                time_ms: time)
        case .keyDown:
            let keypad = keypadKeyCodes.contains(Int(event.keyCode)) ? UInt32(TE_MOD_KEYPAD) : 0
            return TeKeyEvent(
                kind: kind(for: event),
                codepoint: functionKeys[Int(event.keyCode)] ?? codepoint(for: event),
                modifiers: modifiers | keypad, released: false, time_ms: time)
        default:
            return nil
        }
    }

    /// Not `.numericPad`: macOS sets that flag on the arrow keys too.
    private static let keypadKeyCodes: Set<Int> = [
        kVK_ANSI_Keypad0, kVK_ANSI_Keypad1, kVK_ANSI_Keypad2, kVK_ANSI_Keypad3, kVK_ANSI_Keypad4,
        kVK_ANSI_Keypad5, kVK_ANSI_Keypad6, kVK_ANSI_Keypad7, kVK_ANSI_Keypad8, kVK_ANSI_Keypad9,
        kVK_ANSI_KeypadDecimal, kVK_ANSI_KeypadMultiply, kVK_ANSI_KeypadPlus, kVK_ANSI_KeypadClear,
        kVK_ANSI_KeypadDivide, kVK_ANSI_KeypadEnter, kVK_ANSI_KeypadMinus, kVK_ANSI_KeypadEquals,
    ]

    /// The core takes the function key's number as its codepoint.
    private static let functionKeys: [Int: UInt32] = [
        kVK_F1: 1, kVK_F2: 2, kVK_F3: 3, kVK_F4: 4, kVK_F5: 5, kVK_F6: 6, kVK_F7: 7, kVK_F8: 8,
        kVK_F9: 9, kVK_F10: 10, kVK_F11: 11, kVK_F12: 12, kVK_F13: 13, kVK_F14: 14, kVK_F15: 15,
        kVK_F16: 16, kVK_F17: 17, kVK_F18: 18, kVK_F19: 19, kVK_F20: 20,
    ]

    private static func modifierKey(_ keyCode: Int) -> (kind: Int32, flag: NSEvent.ModifierFlags)? {
        switch keyCode {
        case kVK_Shift: return (TE_KEY_SHIFT_LEFT, .shift)
        case kVK_RightShift: return (TE_KEY_SHIFT_RIGHT, .shift)
        case kVK_Control: return (TE_KEY_CONTROL_LEFT, .control)
        case kVK_RightControl: return (TE_KEY_CONTROL_RIGHT, .control)
        case kVK_Option: return (TE_KEY_ALT_LEFT, .option)
        case kVK_RightOption: return (TE_KEY_ALT_RIGHT, .option)
        case kVK_Command: return (TE_KEY_SUPER_LEFT, .command)
        case kVK_RightCommand: return (TE_KEY_SUPER_RIGHT, .command)
        case kVK_CapsLock: return (TE_KEY_CAPS_LOCK, .capsLock)
        case kVK_Function: return (TE_KEY_MODIFIER, .function)
        default: return nil
        }
    }

    private static func kind(for event: NSEvent) -> UInt32 {
        if functionKeys[Int(event.keyCode)] != nil { return UInt32(TE_KEY_FUNCTION) }
        switch Int(event.keyCode) {
        // A PC keyboard's Insert key arrives as Help.
        case kVK_Help: return UInt32(TE_KEY_INSERT)
        case kVK_Space: return UInt32(TE_KEY_SPACE)
        case kVK_Return, kVK_ANSI_KeypadEnter: return UInt32(TE_KEY_ENTER)
        case kVK_Delete: return UInt32(TE_KEY_BACKSPACE)
        case kVK_ForwardDelete: return UInt32(TE_KEY_DELETE)
        case kVK_Escape: return UInt32(TE_KEY_ESCAPE)
        case kVK_Tab: return UInt32(TE_KEY_TAB)
        case kVK_Home: return UInt32(TE_KEY_HOME)
        case kVK_End: return UInt32(TE_KEY_END)
        case kVK_PageUp: return UInt32(TE_KEY_PAGE_UP)
        case kVK_PageDown: return UInt32(TE_KEY_PAGE_DOWN)
        case kVK_LeftArrow: return UInt32(TE_KEY_LEFT)
        case kVK_RightArrow: return UInt32(TE_KEY_RIGHT)
        case kVK_UpArrow: return UInt32(TE_KEY_UP)
        case kVK_DownArrow: return UInt32(TE_KEY_DOWN)
        default: return codepoint(for: event) == 0 ? UInt32(TE_KEY_OTHER) : UInt32(TE_KEY_CHAR)
        }
    }

    /// The core expects the character the key types, Shift included (`S`, `!`), but in an input
    /// method `charactersIgnoringModifiers` drops Shift too. Shortcuts keep it, as `characters`
    /// holds control characters with ⌃ and other symbols with ⌥.
    private static func codepoint(for event: NSEvent) -> UInt32 {
        let shortcut = !event.modifierFlags.isDisjoint(with: [.control, .option, .command])
        if !keypadKeyCodes.contains(Int(event.keyCode)),
           let scalar = AnsiKeyMap.scalar(
               keyCode: event.keyCode,
               shifted: !shortcut && event.modifierFlags.contains(.shift)
           ) {
            return scalar.value
        }
        let text = shortcut ? event.charactersIgnoringModifiers : event.characters
        guard let scalar = text?.unicodeScalars.first,
              scalar.properties.generalCategory != .control
        else { return 0 }
        return scalar.value
    }

    private static func modifierBits(_ flags: NSEvent.ModifierFlags) -> UInt32 {
        var bits: UInt32 = 0
        if flags.contains(.shift) { bits |= UInt32(TE_MOD_SHIFT) }
        if flags.contains(.control) { bits |= UInt32(TE_MOD_CONTROL) }
        if flags.contains(.option) { bits |= UInt32(TE_MOD_ALT) }
        if flags.contains(.command) { bits |= UInt32(TE_MOD_SUPER) }
        if flags.contains(.capsLock) { bits |= UInt32(TE_MOD_CAPS_LOCK) }
        return bits
    }
}
