//! What one device uploads, before encryption: its synced files, each with the version that
//! decides which device's copy wins, and its learned words (docs/adr/0028-sync-plugin.md).

use te_core::user_dict::LATEST_TIME;
use te_core::zhuyin::{KEYMAPS_DIR, MAX_KEYMAP_BYTES, valid_custom_name};

const HEADER: &str = "te-sync snapshot 1";
/// Fixed files of the te.ime folder that are synced, and the size te.ime itself reads them up to.
pub const SYNCED_FILES: [(&str, usize); 3] = [
    ("settings.ini", 64 * 1024),
    ("user-phrases.txt", 1 << 20),
    ("user-english.txt", 1 << 20),
];
/// Maximum custom Zhuyin keymap files synced in one snapshot (`keymaps/<name>.ini`).
pub const MAX_KEYMAPS: usize = 64;
/// The learned words of a full user dictionary take well under this.
pub const MAX_LEARNED_BYTES: usize = 8 << 20;

/// Whether `name` is a valid synced custom Zhuyin keymap path (`keymaps/<valid_name>.ini`).
pub fn is_keymap_file(name: &str) -> bool {
    let prefix = format!("{KEYMAPS_DIR}/");
    let Some(stem) = name
        .strip_prefix(&prefix)
        .and_then(|rest| rest.strip_suffix(".ini"))
    else {
        return false;
    };
    valid_custom_name(stem)
}

/// Returns the byte limit for a synced file path (`settings.ini`, custom word lists, or
/// `keymaps/<name>.ini`), or `None` when `name` is not a recognized synced path.
pub fn file_size_limit(name: &str) -> Option<usize> {
    if let Some((_, max)) = SYNCED_FILES.iter().find(|(n, _)| *n == name) {
        return Some(*max);
    }
    is_keymap_file(name).then_some(MAX_KEYMAP_BYTES as usize)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub device: String,
    /// Seconds since 1970 when it was made.
    pub time: u64,
    /// Learned words used up to this were forgotten on the device.
    pub cleared: u64,
    pub files: Vec<FileEntry>,
    /// The device's learned Chinese words, in the learned words file format.
    pub learned: String,
    /// The device's learned English words, in the learned English file format (empty when none).
    pub learned_english: String,
}

/// A synced file as one device has it. The copy with the larger `(version, author)` wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub version: u64,
    pub author: String,
    /// `None`: the file was deleted.
    pub content: Option<Vec<u8>>,
}

impl FileEntry {
    pub fn beats(&self, version: u64, author: &str) -> bool {
        (self.version, self.author.as_str()) > (version, author)
    }
}

impl Snapshot {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = format!(
            "{HEADER}\ndevice {}\ntime {}\ncleared {}\n",
            self.device, self.time, self.cleared
        )
        .into_bytes();
        for file in &self.files {
            match &file.content {
                Some(content) => {
                    out.extend(
                        format!(
                            "file {} {} {} {}\n",
                            file.name,
                            file.version,
                            file.author,
                            content.len()
                        )
                        .bytes(),
                    );
                    out.extend_from_slice(content);
                    out.push(b'\n');
                }
                None => out.extend(
                    format!("file {} {} {} -\n", file.name, file.version, file.author).bytes(),
                ),
            }
        }
        out.extend(format!("learned {}\n", self.learned.len()).bytes());
        out.extend_from_slice(self.learned.as_bytes());
        out.push(b'\n');
        if !self.learned_english.is_empty() {
            out.extend(format!("learned_en {}\n", self.learned_english.len()).bytes());
            out.extend_from_slice(self.learned_english.as_bytes());
            out.push(b'\n');
        }
        out.extend_from_slice(b"end\n");
        out
    }

    /// `None` for bytes that are not a snapshot of this format, or that break its limits.
    pub fn parse(bytes: &[u8]) -> Option<Snapshot> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.line()? != HEADER {
            return None;
        }
        let mut snapshot = Snapshot {
            device: String::new(),
            time: 0,
            cleared: 0,
            files: Vec::new(),
            learned: String::new(),
            learned_english: String::new(),
        };
        let mut keymap_count = 0usize;
        loop {
            let line = reader.line()?;
            let fields: Vec<&str> = line.split(' ').collect();
            match fields.as_slice() {
                ["device", id] if valid_device(id) => snapshot.device = (*id).to_owned(),
                ["time", time] => snapshot.time = time.parse().ok()?,
                ["cleared", through] => snapshot.cleared = counted(through)?,
                ["file", name, version, author, len] => {
                    let max = file_size_limit(name);
                    let content = match *len {
                        "-" => None,
                        len => {
                            let limit = max.unwrap_or(MAX_LEARNED_BYTES);
                            Some(reader.body(len.parse().ok()?, limit)?.to_vec())
                        }
                    };
                    // Files a later version syncs are skipped, not refused.
                    if max.is_some() && valid_device(author) {
                        if is_keymap_file(name) {
                            if keymap_count >= MAX_KEYMAPS {
                                continue;
                            }
                            keymap_count += 1;
                        }
                        snapshot.files.push(FileEntry {
                            name: (*name).to_owned(),
                            version: counted(version)?,
                            author: (*author).to_owned(),
                            content,
                        });
                    }
                }
                ["learned", len] => {
                    let body = reader.body(len.parse().ok()?, MAX_LEARNED_BYTES)?;
                    snapshot.learned = String::from_utf8(body.to_vec()).ok()?;
                }
                ["learned_en", len] => {
                    let body = reader.body(len.parse().ok()?, MAX_LEARNED_BYTES)?;
                    snapshot.learned_english = String::from_utf8(body.to_vec()).ok()?;
                }
                ["end"] => break,
                _ => return None,
            }
        }
        (!snapshot.device.is_empty()).then_some(snapshot)
    }
}

/// Versions and times go up by one at a time: one further than [`LATEST_TIME`] is damage, and
/// nothing on any device could come after it.
fn counted(text: &str) -> Option<u64> {
    text.parse().ok().filter(|n| *n <= LATEST_TIME)
}

/// Device IDs are lowercase hexadecimal, as te-sync makes them.
pub fn valid_device(id: &str) -> bool {
    (8..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn line(&mut self) -> Option<&'a str> {
        let rest = &self.bytes[self.at..];
        let end = rest.iter().position(|&b| b == b'\n')?;
        self.at += end + 1;
        std::str::from_utf8(&rest[..end]).ok()
    }

    /// `len` bytes and the line end after them.
    fn body(&mut self, len: usize, max: usize) -> Option<&'a [u8]> {
        if len > max || self.bytes.len() - self.at < len + 1 {
            return None;
        }
        let body = &self.bytes[self.at..self.at + len];
        if self.bytes[self.at + len] != b'\n' {
            return None;
        }
        self.at += len + 1;
        Some(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Snapshot {
        Snapshot {
            device: "0123456789abcdef".to_owned(),
            time: 1_800_000_000,
            cleared: 12,
            files: vec![
                FileEntry {
                    name: "settings.ini".to_owned(),
                    version: 3,
                    author: "0123456789abcdef".to_owned(),
                    content: Some(b"font_scale = 125\nend\n\n".to_vec()),
                },
                FileEntry {
                    name: "user-phrases.txt".to_owned(),
                    version: 1,
                    author: "fedcba9876543210".to_owned(),
                    content: None,
                },
            ],
            learned: "# te.ime user dictionary 1\nw\tㄊㄚ\t1\t1\n".to_owned(),
            learned_english: "# te.ime user english 1\napple\t1\t2\n".to_owned(),
        }
    }

    #[test]
    fn snapshots_read_back() {
        let snapshot = sample();
        assert_eq!(Snapshot::parse(&snapshot.to_bytes()), Some(snapshot));
    }

    #[test]
    fn damaged_snapshots_are_refused_or_read_back() {
        crate::damage::over_damaged(&[&sample().to_bytes()], |bytes| {
            if let Some(snapshot) = Snapshot::parse(bytes) {
                assert_eq!(Snapshot::parse(&snapshot.to_bytes()), Some(snapshot));
            }
        });
    }

    #[test]
    fn numbers_nothing_counts_up_to_are_refused() {
        let end = u64::MAX;
        for line in [
            format!("cleared {end}"),
            format!("file settings.ini {end} 0123456789abcdef -"),
        ] {
            let text = format!("{HEADER}\ndevice 0123456789abcdef\n{line}\nend\n");
            assert_eq!(Snapshot::parse(text.as_bytes()), None, "{line}");
        }
    }

    #[test]
    fn broken_or_oversized_snapshots_are_refused() {
        let bytes = sample().to_bytes();
        assert_eq!(Snapshot::parse(&bytes[..bytes.len() - 4]), None);
        assert_eq!(Snapshot::parse(b"te-sync snapshot 2\nend\n"), None);
        let huge = format!(
            "{HEADER}\ndevice 0123456789abcdef\nfile settings.ini 1 0123456789abcdef 999999\n"
        );
        assert_eq!(Snapshot::parse(huge.as_bytes()), None);
        let no_device = format!("{HEADER}\nend\n");
        assert_eq!(Snapshot::parse(no_device.as_bytes()), None);
    }

    #[test]
    fn files_a_later_version_syncs_are_skipped() {
        let text = format!(
            "{HEADER}\ndevice 0123456789abcdef\nfile other.txt 1 0123456789abcdef 3\nabc\nend\n"
        );
        let snapshot = Snapshot::parse(text.as_bytes()).unwrap();
        assert!(snapshot.files.is_empty());
    }

    #[test]
    fn custom_keymap_files_are_validated_and_round_tripped() {
        assert!(is_keymap_file("keymaps/my-layout_1.ini"));
        assert_eq!(
            file_size_limit("keymaps/my-layout_1.ini"),
            Some(MAX_KEYMAP_BYTES as usize)
        );
        for bad in [
            "keymaps/.ini",
            "keymaps/../settings.ini",
            "keymaps/sub/a.ini",
            "keymaps/bad name.ini",
            "keymaps/a.txt",
            "other/a.ini",
        ] {
            assert!(!is_keymap_file(bad), "{bad}");
            assert_eq!(file_size_limit(bad), None, "{bad}");
        }

        let mut snapshot = sample();
        snapshot.files.push(FileEntry {
            name: "keymaps/dvorak_bpmf.ini".to_owned(),
            version: 2,
            author: "0123456789abcdef".to_owned(),
            content: Some(b"# te.ime keymap 1\n".to_vec()),
        });
        assert_eq!(Snapshot::parse(&snapshot.to_bytes()), Some(snapshot));

        // Path traversal entries in a snapshot are ignored, never accepted.
        let bad_snap = format!(
            "{HEADER}\ndevice 0123456789abcdef\nfile keymaps/../evil.ini 1 0123456789abcdef 3\nabc\nend\n"
        );
        assert!(
            Snapshot::parse(bad_snap.as_bytes())
                .unwrap()
                .files
                .is_empty()
        );
    }

    #[test]
    fn the_larger_version_wins_then_the_larger_device() {
        let entry = &sample().files[0];
        assert!(entry.beats(2, "ffffffffffffffff"));
        assert!(entry.beats(3, "0000000000000000"));
        assert!(!entry.beats(3, "0123456789abcdef"));
        assert!(!entry.beats(4, "0000000000000000"));
        assert!(
            valid_device("0123456789abcdef")
                && !valid_device("0123")
                && !valid_device("ABCDEF0123")
        );
    }
}
