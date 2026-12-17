/// Physical US ANSI mapping for Apple's 47 `kVK_ANSI_*` virtual key codes.
///
/// On non-ANSI keyboards (e.g. JIS), Carbon's `UCKeyTranslate` shifts symbol keys even when
/// overriding with `com.apple.keylayout.US` (docs/adr/0041). Mapping the hardware `keyCode`
/// directly keeps Zhuyin and punctuation positions consistent across ANSI, ISO, and JIS Macs.
public enum AnsiKeyMap {
    private static let table: [UInt16: (unshifted: UnicodeScalar, shifted: UnicodeScalar)] = [
        // Letters
        0x00: ("a", "A"), // kVK_ANSI_A
        0x0B: ("b", "B"), // kVK_ANSI_B
        0x08: ("c", "C"), // kVK_ANSI_C
        0x02: ("d", "D"), // kVK_ANSI_D
        0x0E: ("e", "E"), // kVK_ANSI_E
        0x03: ("f", "F"), // kVK_ANSI_F
        0x05: ("g", "G"), // kVK_ANSI_G
        0x04: ("h", "H"), // kVK_ANSI_H
        0x22: ("i", "I"), // kVK_ANSI_I
        0x26: ("j", "J"), // kVK_ANSI_J
        0x28: ("k", "K"), // kVK_ANSI_K
        0x25: ("l", "L"), // kVK_ANSI_L
        0x2E: ("m", "M"), // kVK_ANSI_M
        0x2D: ("n", "N"), // kVK_ANSI_N
        0x1F: ("o", "O"), // kVK_ANSI_O
        0x23: ("p", "P"), // kVK_ANSI_P
        0x0C: ("q", "Q"), // kVK_ANSI_Q
        0x0F: ("r", "R"), // kVK_ANSI_R
        0x01: ("s", "S"), // kVK_ANSI_S
        0x11: ("t", "T"), // kVK_ANSI_T
        0x20: ("u", "U"), // kVK_ANSI_U
        0x09: ("v", "V"), // kVK_ANSI_V
        0x0D: ("w", "W"), // kVK_ANSI_W
        0x07: ("x", "X"), // kVK_ANSI_X
        0x10: ("y", "Y"), // kVK_ANSI_Y
        0x06: ("z", "Z"), // kVK_ANSI_Z
        // Digits
        0x1D: ("0", ")"), // kVK_ANSI_0
        0x12: ("1", "!"), // kVK_ANSI_1
        0x13: ("2", "@"), // kVK_ANSI_2
        0x14: ("3", "#"), // kVK_ANSI_3
        0x15: ("4", "$"), // kVK_ANSI_4
        0x17: ("5", "%"), // kVK_ANSI_5
        0x16: ("6", "^"), // kVK_ANSI_6
        0x1A: ("7", "&"), // kVK_ANSI_7
        0x1C: ("8", "*"), // kVK_ANSI_8
        0x19: ("9", "("), // kVK_ANSI_9
        // Symbols
        0x18: ("=", "+"),  // kVK_ANSI_Equal
        0x1B: ("-", "_"),  // kVK_ANSI_Minus
        0x1E: ("]", "}"),  // kVK_ANSI_RightBracket
        0x21: ("[", "{"),  // kVK_ANSI_LeftBracket
        0x27: ("'", "\""), // kVK_ANSI_Quote
        0x29: (";", ":"),  // kVK_ANSI_Semicolon
        0x2A: ("\\", "|"), // kVK_ANSI_Backslash
        0x2B: (",", "<"),  // kVK_ANSI_Comma
        0x2C: ("/", "?"),  // kVK_ANSI_Slash
        0x2F: (".", ">"),  // kVK_ANSI_Period
        0x32: ("`", "~"),  // kVK_ANSI_Grave
    ]

    public static func scalar(keyCode: UInt16, shifted: Bool) -> UnicodeScalar? {
        guard let pair = table[keyCode] else {
            return nil
        }
        return shifted ? pair.shifted : pair.unshifted
    }

    public static var count: Int { table.count }
}
