//! End-to-end encryption of what te-sync uploads (docs/adr/0028-sync-plugin.md): a key derived
//! from the user's password with Argon2id, and XChaCha20-Poly1305 with a random nonce per upload,
//! so a folder or hub only ever holds ciphertext.

use std::fmt;
use std::io;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{Key, KeyInit, XChaCha20Poly1305, XNonce};

const MAGIC: &[u8; 8] = b"TESYNC1\0";
pub const SALT_LEN: usize = 16;
pub const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
/// Magic, salt, the three costs and the nonce; authenticated with the ciphertext.
const HEADER_LEN: usize = MAGIC.len() + SALT_LEN + 12 + NONCE_LEN;

/// Argon2id costs: memory in KiB, passes and lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kdf {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Kdf {
    /// About a second on a laptop, paid once per device when it joins.
    pub const DEFAULT: Kdf = Kdf {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };
    /// A group file asking for more is refused, so it cannot make a device allocate at will.
    const MAX_MEMORY_KIB: u32 = 1024 * 1024;
    const MAX_PASSES: u32 = 16;
    const MAX_LANES: u32 = 8;

    pub fn valid(&self) -> bool {
        (1..=Self::MAX_LANES).contains(&self.lanes)
            && (1..=Self::MAX_PASSES).contains(&self.passes)
            && self.memory_kib >= 8 * self.lanes
            && self.memory_kib <= Self::MAX_MEMORY_KIB
    }
}

/// The key of a sync group, derived from its password and salt.
#[derive(Clone, PartialEq, Eq)]
pub struct GroupKey {
    pub salt: [u8; SALT_LEN],
    pub kdf: Kdf,
    key: [u8; KEY_LEN],
}

impl fmt::Debug for GroupKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GroupKey")
            .field("salt", &hex(&self.salt))
            .field("kdf", &self.kdf)
            .finish_non_exhaustive()
    }
}

/// Why sealed bytes could not be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenError {
    /// Not something te-sync sealed, or a later format.
    NotSealed,
    /// Sealed for a group with another salt or cost.
    OtherGroup,
    /// The password differs or the bytes were changed.
    Rejected,
}

impl GroupKey {
    pub fn derive(password: &str, salt: [u8; SALT_LEN], kdf: Kdf) -> io::Result<Self> {
        if !kdf.valid() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "金鑰參數不正確",
            ));
        }
        let params = Params::new(kdf.memory_kib, kdf.passes, kdf.lanes, Some(KEY_LEN))
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "金鑰參數不正確"))?;
        let mut key = [0u8; KEY_LEN];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &salt, &mut key)
            .map_err(|_| io::Error::other("無法產生金鑰"))?;
        Ok(Self { salt, kdf, key })
    }

    pub fn from_parts(salt: [u8; SALT_LEN], kdf: Kdf, key: [u8; KEY_LEN]) -> Self {
        Self { salt, kdf, key }
    }

    pub fn key(&self) -> &[u8; KEY_LEN] {
        &self.key
    }

    fn header(&self, nonce: &[u8; NONCE_LEN]) -> Vec<u8> {
        let mut header = Vec::with_capacity(HEADER_LEN);
        header.extend_from_slice(MAGIC);
        header.extend_from_slice(&self.salt);
        for cost in [self.kdf.memory_kib, self.kdf.passes, self.kdf.lanes] {
            header.extend_from_slice(&cost.to_le_bytes());
        }
        header.extend_from_slice(nonce);
        header
    }

    pub fn seal(&self, plaintext: &[u8]) -> io::Result<Vec<u8>> {
        let nonce: [u8; NONCE_LEN] = random()?;
        let mut sealed = self.header(&nonce);
        let cipher = XChaCha20Poly1305::new(&Key::from(self.key));
        let ciphertext = cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: plaintext,
                    aad: &sealed,
                },
            )
            .map_err(|_| io::Error::other("無法加密"))?;
        sealed.extend_from_slice(&ciphertext);
        Ok(sealed)
    }

    pub fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, OpenError> {
        if sealed.len() < HEADER_LEN + TAG_LEN || !sealed.starts_with(MAGIC) {
            return Err(OpenError::NotSealed);
        }
        let (header, ciphertext) = sealed.split_at(HEADER_LEN);
        let nonce: [u8; NONCE_LEN] = header[HEADER_LEN - NONCE_LEN..]
            .try_into()
            .map_err(|_| OpenError::NotSealed)?;
        if header != self.header(&nonce).as_slice() {
            return Err(OpenError::OtherGroup);
        }
        let cipher = XChaCha20Poly1305::new(&Key::from(self.key));
        cipher
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: ciphertext,
                    aad: header,
                },
            )
            .map_err(|_| OpenError::Rejected)
    }
}

/// Bytes from the operating system's random number generator.
pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0u8; N];
    fill_random(&mut bytes)?;
    Ok(bytes)
}

#[cfg(windows)]
fn fill_random(bytes: &mut [u8]) -> io::Result<()> {
    use windows::Win32::Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    // SAFETY: a writable buffer of the given length and no algorithm handle, as the system
    // preferred generator takes.
    unsafe { BCryptGenRandom(None, bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(|_| io::Error::other("無法取得亂數"))
}

#[cfg(not(windows))]
fn fill_random(bytes: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(bytes)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex_vec(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for i in (0..text.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&text[i..i + 2], 16).ok()?);
    }
    Some(bytes)
}

pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0u8; N];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
pub const TEST_KDF: Kdf = Kdf {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_bytes_open_with_the_same_password_only() {
        let salt = random().unwrap();
        let key = GroupKey::derive("correct horse", salt, TEST_KDF).unwrap();
        let sealed = key.seal(b"snapshot").unwrap();
        assert_eq!(key.open(&sealed).unwrap(), b"snapshot");
        // A new nonce each time
        assert_ne!(key.seal(b"snapshot").unwrap(), sealed);
        let wrong = GroupKey::derive("wrong horse", salt, TEST_KDF).unwrap();
        assert_eq!(wrong.open(&sealed), Err(OpenError::Rejected));
        let other = GroupKey::derive("correct horse", random().unwrap(), TEST_KDF).unwrap();
        assert_eq!(other.open(&sealed), Err(OpenError::OtherGroup));
    }

    #[test]
    fn changed_or_foreign_bytes_are_refused() {
        let key = GroupKey::derive("pw", [7; SALT_LEN], TEST_KDF).unwrap();
        let mut sealed = key.seal(b"snapshot").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert_eq!(key.open(&sealed), Err(OpenError::Rejected));
        assert_eq!(key.open(b"plain text"), Err(OpenError::NotSealed));
        let mut header_changed = key.seal(b"x").unwrap();
        header_changed[MAGIC.len()] ^= 1;
        assert_eq!(key.open(&header_changed), Err(OpenError::OtherGroup));
    }

    #[test]
    fn costs_are_bounded_and_the_key_never_printed() {
        assert!(Kdf::DEFAULT.valid() && TEST_KDF.valid());
        let huge = Kdf {
            memory_kib: u32::MAX,
            ..Kdf::DEFAULT
        };
        assert!(!huge.valid());
        assert!(GroupKey::derive("pw", [0; SALT_LEN], huge).is_err());
        let key = GroupKey::from_parts([1; SALT_LEN], TEST_KDF, [0xab; KEY_LEN]);
        assert!(!format!("{key:?}").contains("abab"));
    }

    #[test]
    fn hex_reads_back() {
        let bytes: [u8; 4] = [0, 1, 0xfe, 0xff];
        assert_eq!(hex(&bytes), "0001feff");
        assert_eq!(unhex::<4>("0001feff"), Some(bytes));
        assert_eq!(unhex::<4>("0001fe"), None);
        assert_eq!(unhex::<2>("zz00"), None);
        assert_eq!(unhex_vec("0001feff"), Some(bytes.to_vec()));
        assert_eq!(unhex_vec(""), Some(Vec::new()));
        assert_eq!(unhex_vec("001"), None);
        assert_eq!(unhex_vec("zz"), None);
    }
}
