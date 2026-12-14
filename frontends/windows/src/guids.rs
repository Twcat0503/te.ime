use windows::core::GUID;

/// COM class of the text service. Changing it orphans existing installs.
pub const CLSID_TEXT_SERVICE: GUID = GUID::from_u128(0x972603ef_ab30_49cd_a4c8_989217204b0d);

/// The input profile shown in Windows settings.
pub const GUID_PROFILE: GUID = GUID::from_u128(0xd908fed2_36aa_4663_a498_150e3f99c3f4);

/// Global compartment holding the shared input mode, so every application switches together
/// (`te_core::Mode`: 0 = Smart, 1 = English).
pub const GUID_MODE_COMPARTMENT: GUID = GUID::from_u128(0xaf0cc9b6_1166_423b_a929_0a5e911ce0b0);

/// Global compartment holding the shared width of punctuation, so the toggle key switches every
/// application (bits in `tip.rs`; docs/adr/0034-punctuation-width.md).
pub const GUID_PUNCTUATION_COMPARTMENT: GUID =
    GUID::from_u128(0xae9346c4_c84f_4fdb_879a_4c45164b15a3);

/// Display attribute of the composition text (dotted underline).
pub const GUID_DISPLAY_ATTRIBUTE_INPUT: GUID =
    GUID::from_u128(0x6ee50891_ea9a_4dec_9f81_9474d9e88033);

/// Display attribute of the phrase marked inside the composition (bold solid underline).
pub const GUID_DISPLAY_ATTRIBUTE_MARKED: GUID =
    GUID::from_u128(0xa1505094_365c_4a52_ade4_945bf408dedf);

/// Traditional Chinese (Taiwan).
pub const LANGID_ZH_TW: u16 = 0x0404;

pub const DISPLAY_NAME: &str = "te.ime";
