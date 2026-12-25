//! Zero-trust ZIP extractor backed by `miniz_oxide` (ADR-0043 Phase 2).
//!
//! Defends against Zip Slip, symlinks, special Unix file modes, encrypted archives,
//! malformed headers, CRC-32 tampering, oversized files, and Zip Bombs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use te_core::plugins::{self, MAX_PROGRAM_FILE_BYTES, Plugin, valid_id};

use crate::temp::PrivateDir;

const MAX_ENTRIES: usize = 64;
const MAX_SINGLE_FILE: usize = MAX_PROGRAM_FILE_BYTES as usize;
const MAX_TOTAL_UNCOMPRESSED: usize = 80 * 1024 * 1024;
const MAX_EXPANSION_RATIO: u64 = 100;
const EXPANSION_CHECK_THRESHOLD: u64 = 1024 * 1024;

/// The extracted files live until this is dropped.
#[derive(Debug)]
pub struct ExtractedPlugin {
    _temp: PrivateDir,
    pub plugin_dir: PathBuf,
    pub plugin: Plugin,
}

pub fn extract_and_inspect(zip_bytes: &[u8]) -> Result<ExtractedPlugin, String> {
    let eocd_off = find_eocd(zip_bytes)?;
    let disk_no = le_u16(zip_bytes, eocd_off + 4)?;
    let cd_disk = le_u16(zip_bytes, eocd_off + 6)?;
    let disk_entries = le_u16(zip_bytes, eocd_off + 8)?;
    let total_entries = le_u16(zip_bytes, eocd_off + 10)?;
    let cd_size = le_u32(zip_bytes, eocd_off + 12)? as usize;
    let cd_offset = le_u32(zip_bytes, eocd_off + 16)? as usize;

    if disk_no != 0 || cd_disk != 0 || disk_entries != total_entries {
        return Err("不支援多分片 ZIP 壓縮檔".to_owned());
    }
    if disk_entries == u16::MAX || total_entries == u16::MAX {
        return Err("不支援 ZIP64 壓縮檔".to_owned());
    }
    let entry_count = total_entries as usize;
    if entry_count == 0 {
        return Err("外掛壓縮檔是空的".to_owned());
    }
    if entry_count > MAX_ENTRIES {
        return Err(format!("壓縮檔項目過多（上限 {MAX_ENTRIES} 個）"));
    }
    if cd_offset
        .checked_add(cd_size)
        .is_none_or(|end| end > eocd_off)
    {
        return Err("ZIP 中央目錄超出檔案範圍".to_owned());
    }

    let temp =
        PrivateDir::new("te-plugin-extract").map_err(|e| format!("無法建立暫存解壓資料夾：{e}"))?;
    let plugin_dir = extract_entries(
        zip_bytes,
        cd_offset,
        cd_offset + cd_size,
        entry_count,
        temp.path(),
    )?;
    let plugin = plugins::inspect_folder(&plugin_dir)
        .map_err(|err| format!("解壓後的外掛描述檔無效：{err}"))?;
    Ok(ExtractedPlugin {
        _temp: temp,
        plugin_dir,
        plugin,
    })
}

fn extract_entries(
    data: &[u8],
    cd_start: usize,
    cd_end: usize,
    expected_count: usize,
    dest_root: &Path,
) -> Result<PathBuf, String> {
    let mut cursor = cd_start;
    let mut seen_paths = BTreeSet::new();
    let mut spelled: BTreeMap<String, String> = BTreeMap::new();
    let mut total_uncompressed: usize = 0;
    let mut file_entries: Vec<(String, Vec<u8>, bool)> = Vec::new();
    let mut root_folders: BTreeSet<String> = BTreeSet::new();
    let mut has_root_file = false;

    for _ in 0..expected_count {
        if cursor + 46 > cd_end || le_u32(data, cursor)? != 0x0201_4b50 {
            return Err("ZIP 中央目錄結構損毀".to_owned());
        }
        let version_made = le_u16(data, cursor + 4)?;
        let flags = le_u16(data, cursor + 8)?;
        let method = le_u16(data, cursor + 10)?;
        let expected_crc = le_u32(data, cursor + 16)?;
        let compressed_size = le_u32(data, cursor + 20)? as usize;
        let uncompressed_size = le_u32(data, cursor + 24)? as usize;
        let name_len = le_u16(data, cursor + 28)? as usize;
        let extra_len = le_u16(data, cursor + 30)? as usize;
        let comment_len = le_u16(data, cursor + 32)? as usize;
        let ext_attr = le_u32(data, cursor + 38)?;
        let local_offset = le_u32(data, cursor + 42)? as usize;

        let name_start = cursor + 46;
        let next_cursor = name_start
            .checked_add(name_len)
            .and_then(|v| v.checked_add(extra_len))
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| "ZIP 項目長度溢位".to_owned())?;
        if next_cursor > cd_end {
            return Err("ZIP 中央目錄項目超出範圍".to_owned());
        }
        let raw_name = &data[name_start..name_start + name_len];
        let name =
            std::str::from_utf8(raw_name).map_err(|_| "ZIP 檔名不是有效的 UTF-8".to_owned())?;
        cursor = next_cursor;

        if flags & 0x0001 != 0 {
            return Err(format!("不支援加密的 ZIP 項目：{name}"));
        }

        // Check symlink / special Unix file mode bits when created on Unix (create_system == 3)
        // or whenever upper 16 bits declare a file type.
        let unix_mode = (ext_attr >> 16) & 0o170_000;
        if unix_mode == 0o120_000 {
            return Err(format!("禁止壓縮檔包含符號連結：{name}"));
        }
        if (version_made >> 8) == 3
            && unix_mode != 0
            && unix_mode != 0o100_000
            && unix_mode != 0o040_000
        {
            return Err(format!("壓縮檔包含不允許的特殊檔案類型：{name}"));
        }

        let is_dir = name.ends_with('/');
        let rel_parts = validate_archive_path(name, is_dir)?;
        if !seen_paths.insert(name.to_owned()) {
            return Err(format!("ZIP 包含重複項目：{name}"));
        }
        // Windows and macOS would put both into one file or folder.
        for depth in 1..=rel_parts.len() {
            let path = rel_parts[..depth].join("/");
            let first = spelled
                .entry(path.to_lowercase())
                .or_insert_with(|| path.clone());
            if *first != path {
                return Err(format!("ZIP 包含只有大小寫不同的檔名：{first}、{path}"));
            }
        }

        if is_dir {
            if let Some(first) = rel_parts.first() {
                root_folders.insert((*first).to_owned());
            }
            continue;
        }

        if rel_parts.len() == 1 {
            has_root_file = true;
        } else if rel_parts.len() == 2 {
            root_folders.insert(rel_parts[0].to_owned());
        }

        if uncompressed_size > MAX_SINGLE_FILE {
            return Err(format!("單一檔案超過大小上限：{name}"));
        }
        total_uncompressed = total_uncompressed
            .checked_add(uncompressed_size)
            .ok_or_else(|| "壓縮檔解壓後總大小溢位".to_owned())?;
        if total_uncompressed > MAX_TOTAL_UNCOMPRESSED {
            return Err("壓縮檔解壓後總大小超過安全上限".to_owned());
        }
        if compressed_size == 0 && uncompressed_size > 0 {
            return Err(format!("壓縮檔比例異常：{name}"));
        }
        if (uncompressed_size as u64) > EXPANSION_CHECK_THRESHOLD
            && (uncompressed_size as u64) / (compressed_size as u64) > MAX_EXPANSION_RATIO
        {
            return Err(format!("壓縮比異常過高（疑似 Zip Bomb）：{name}"));
        }

        let payload = read_local_payload(data, local_offset, compressed_size, cd_start)?;
        let out_bytes = match method {
            0 => {
                if payload.len() != uncompressed_size {
                    return Err(format!("ZIP Stored 檔案長度不符：{name}"));
                }
                payload.to_vec()
            }
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(payload, uncompressed_size)
                .map_err(|_| format!("ZIP Deflate 解壓失敗或超出宣告大小：{name}"))?,
            other => return Err(format!("不支援的 ZIP 壓縮演算法 ({other})：{name}")),
        };
        if out_bytes.len() != uncompressed_size {
            return Err(format!("ZIP 解壓後長度與宣告不符：{name}"));
        }
        if crc32(&out_bytes) != expected_crc {
            return Err(format!("ZIP 檔案 CRC-32 校驗失敗：{name}"));
        }

        let executable = ((ext_attr >> 16) & 0o111) != 0;
        file_entries.push((rel_parts.join("/"), out_bytes, executable));
    }

    if cursor != cd_end {
        return Err("ZIP 中央目錄尾端有多餘資料".to_owned());
    }

    let plugin_rel_root = if has_root_file && root_folders.is_empty() {
        None
    } else if !has_root_file && root_folders.len() == 1 {
        let folder = root_folders.into_iter().next().unwrap();
        if !valid_id(&folder) {
            return Err(format!("壓縮檔根目錄不是有效的外掛 ID：{folder}"));
        }
        Some(folder)
    } else {
        return Err("壓縮檔必須只包含單一 <id>/ 根資料夾，或直接放置外掛檔案".to_owned());
    };

    for (rel, bytes, executable) in &file_entries {
        let dest = dest_root.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗：{e}"))?;
        }
        fs::write(&dest, bytes).map_err(|e| format!("寫入解壓檔案失敗：{e}"))?;
        set_executable(&dest, *executable).map_err(|e| format!("設定權限失敗：{e}"))?;
    }

    Ok(match plugin_rel_root {
        Some(folder) => dest_root.join(folder),
        None => dest_root.to_path_buf(),
    })
}

fn find_eocd(data: &[u8]) -> Result<usize, String> {
    if data.len() < 22 {
        return Err("檔案過小，不是有效的 ZIP 壓縮檔".to_owned());
    }
    let min_off = data.len().saturating_sub(22 + 65_535);
    for off in (min_off..=data.len() - 22).rev() {
        if data[off..off + 4] == [0x50, 0x4b, 0x05, 0x06] {
            let comment_len = le_u16(data, off + 20)? as usize;
            if off + 22 + comment_len == data.len() {
                return Ok(off);
            }
        }
    }
    Err("找不到 ZIP End of Central Directory 標記".to_owned())
}

fn validate_archive_path(raw: &str, is_dir: bool) -> Result<Vec<&str>, String> {
    if raw.is_empty()
        || raw.contains('\\')
        || raw.starts_with('/')
        || raw.contains(':')
        || raw.contains('\0')
    {
        return Err(format!("壓縮檔路徑不安全：{raw}"));
    }
    let trimmed = if is_dir {
        raw.strip_suffix('/').unwrap_or(raw)
    } else {
        raw
    };
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.is_empty() || parts.len() > 2 {
        return Err(format!("壓縮檔層級不支援（只允許單層外掛目錄）：{raw}"));
    }
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." {
            return Err(format!("壓縮檔路徑含有無效或越權元件：{raw}"));
        }
        if means_another_file_on_windows(part) {
            return Err(format!("壓縮檔含有 Windows 不能使用的檔名：{raw}"));
        }
    }
    Ok(parts)
}

/// Windows opens a device for names such as `CON` and `nul.txt`, and drops a dot or a space at
/// the end. Refused everywhere, so a plugin that installs on one system does on the others.
fn means_another_file_on_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end_matches(' ').to_ascii_uppercase();
    let port = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .and_then(|number| {
            number
                .chars()
                .next()
                .filter(|c| number.len() == c.len_utf8())
        });
    name.ends_with(['.', ' '])
        || matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || matches!(port, Some('1'..='9' | '¹' | '²' | '³'))
}

fn read_local_payload(
    data: &[u8],
    local_offset: usize,
    compressed_size: usize,
    cd_start: usize,
) -> Result<&[u8], String> {
    if local_offset + 30 > cd_start || le_u32(data, local_offset)? != 0x0403_4b50 {
        return Err("ZIP 區域檔頭損毀".to_owned());
    }
    let lfh_name_len = le_u16(data, local_offset + 26)? as usize;
    let lfh_extra_len = le_u16(data, local_offset + 28)? as usize;
    let start = local_offset
        .checked_add(30)
        .and_then(|v| v.checked_add(lfh_name_len))
        .and_then(|v| v.checked_add(lfh_extra_len))
        .ok_or_else(|| "ZIP 資料偏移溢位".to_owned())?;
    let end = start
        .checked_add(compressed_size)
        .ok_or_else(|| "ZIP 資料結尾溢位".to_owned())?;
    if end > cd_start {
        return Err("ZIP 項目資料超出中央目錄起點".to_owned());
    }
    Ok(&data[start..end])
}

fn le_u16(data: &[u8], off: usize) -> Result<u16, String> {
    let slice = data
        .get(off..off + 2)
        .ok_or_else(|| "ZIP 檔頭意外結束".to_owned())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn le_u32(data: &[u8], off: usize) -> Result<u32, String> {
    let slice = data
        .get(off..off + 4)
        .ok_or_else(|| "ZIP 檔頭意外結束".to_owned())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

#[cfg(unix)]
fn set_executable(path: &Path, executable: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if executable { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_executable(_path: &Path, _executable: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_zip(entries: &[(&str, &[u8], u32, bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();

        for &(name, raw, ext_attr, deflate) in entries {
            let local_off = out.len() as u32;
            let crc = crc32(raw);
            let (method, payload): (u16, Vec<u8>) = if deflate {
                (8, miniz_oxide::deflate::compress_to_vec(raw, 6))
            } else {
                (0, raw.to_vec())
            };
            let name_bytes = name.as_bytes();

            // Local file header
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&payload);

            // Central directory header
            cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            cd.extend_from_slice(&((3u16 << 8) | 20u16).to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&ext_attr.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }

        let cd_off = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);

        // EOCD
        let count = entries.len() as u16;
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn extracts_valid_deflated_data_pack_and_verifies_crc() {
        let ini = b"format = 1\nid = demo\nname = Demo\nversion = 1.0\nkind = data\nlicense = MIT\nphrases = words.txt\n";
        let words = "台灣\tㄊㄞˊ ㄨㄢ\n".as_bytes();
        let zip = make_zip(&[
            ("demo/plugin.ini", ini, 0o100_644 << 16, true),
            ("demo/words.txt", words, 0o100_644 << 16, true),
        ]);
        let extracted = extract_and_inspect(&zip).unwrap();
        assert_eq!(extracted.plugin.id, "demo");
        assert_eq!(extracted.plugin.kind, plugins::Kind::Data);
        let root_copy = extracted._temp.path().to_path_buf();
        drop(extracted);
        assert!(!root_copy.exists());
    }

    #[test]
    fn damaged_archives_are_refused_or_hold_the_same_files() {
        let ini: &[u8] = b"format = 1\nid = demo\nname = Demo\nversion = 1.0\nkind = data\nlicense = MIT\nphrases = words.txt\n";
        let words = "台灣\tㄊㄞˊ ㄨㄢ\n".repeat(20);
        let zip = make_zip(&[
            ("demo/plugin.ini", ini, 0o100_644 << 16, true),
            ("demo/words.txt", words.as_bytes(), 0o100_644 << 16, false),
        ]);
        crate::damage::over_damaged(&[&zip], |bytes| {
            if let Ok(extracted) = extract_and_inspect(bytes) {
                assert!(extracted.plugin_dir.starts_with(extracted._temp.path()));
                assert_eq!(
                    fs::read(extracted.plugin_dir.join("plugin.ini")).unwrap(),
                    ini
                );
                let read = fs::read(extracted.plugin_dir.join("words.txt"));
                assert_eq!(read.unwrap(), words.as_bytes());
            }
        });
    }

    #[test]
    fn rejects_zip_slip_symlinks_and_tampered_crc() {
        let slip = make_zip(&[("../evil", b"x", 0o100_644 << 16, false)]);
        assert!(extract_and_inspect(&slip).is_err());

        let symlink = make_zip(&[("demo/link", b"/etc/passwd", 0o120_777 << 16, false)]);
        assert!(extract_and_inspect(&symlink).is_err());

        let mut bad_crc = make_zip(&[("demo/plugin.ini", b"format = 1\n", 0o100_644 << 16, false)]);
        let last = bad_crc.len() - 1;
        bad_crc[last] ^= 0xff;
        assert!(extract_and_inspect(&bad_crc).is_err());
    }

    #[test]
    fn rejects_names_that_are_one_file_or_none_on_windows() {
        let ini: &[u8] = b"format = 1\nid = demo\nname = Demo\nversion = 1.0\nkind = data\nlicense = MIT\nphrases = words.txt\n";
        let words = "台灣\tㄊㄞˊ ㄨㄢ\n".as_bytes();
        let with = |names: &[&str]| {
            let mut entries = vec![
                ("demo/plugin.ini", ini, 0o100_644 << 16, false),
                ("demo/words.txt", words, 0o100_644 << 16, false),
            ];
            entries.extend(
                names
                    .iter()
                    .map(|name| (*name, &b"x"[..], 0o100_644 << 16, false)),
            );
            extract_and_inspect(&make_zip(&entries)).map(|_| ())
        };
        with(&[
            "demo/console.txt",
            "demo/com.txt",
            "demo/com10",
            "demo/.nul",
            "demo/ı",
        ])
        .unwrap();
        for names in [
            &["demo/Words.txt"][..],
            &["demo/Ä.txt", "demo/ä.txt"],
            &["Demo/a"],
        ] {
            let error = with(names).unwrap_err();
            assert!(error.contains("大小寫"), "{names:?}: {error}");
        }
        for name in [
            "demo/CON",
            "demo/nul.txt",
            "demo/Aux .a",
            "demo/com1",
            "demo/LPT9.x",
            "demo/COM²",
            "demo/conin$",
            "demo/words.txt.",
            "demo/a ",
        ] {
            let error = with(&[name]).unwrap_err();
            assert!(error.contains("Windows"), "{name}: {error}");
        }
    }

    #[test]
    fn rejects_zip_bomb_expansion_ratio() {
        let big = vec![b'A'; 2 * 1024 * 1024];
        let ini = b"format = 1\nid = demo\nname = Demo\nversion = 1.0\nkind = data\nlicense = MIT\nphrases = big.txt\n";
        let zip = make_zip(&[
            ("demo/plugin.ini", ini, 0o100_644 << 16, true),
            ("demo/big.txt", &big, 0o100_644 << 16, true),
        ]);
        let err = extract_and_inspect(&zip).unwrap_err();
        assert!(err.contains("Zip Bomb") || err.contains("壓縮比"), "{err}");
    }
}
