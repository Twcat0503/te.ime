//! The files of a [`UserDictionary`](crate::UserDictionary) in the te.ime folder: the custom
//! words the user writes; the learned words, which each process appends to a journal of its own
//! and one process at a time merges into a base file
//! (docs/adr/0025-user-dictionary-and-learning.md); the reset marker that tells every process the
//! learned words were forgotten (docs/adr/0026-forgetting-and-the-shared-folder.md); and the files
//! of plugins (docs/adr/0027-plugin-descriptor-and-data-packs.md).

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::log_target;
use crate::plugins::PLUGINS_DIR;
use crate::user_dict::{
    ENGLISH_LEARNED_HEADER, LATEST_TIME, LEARNED_HEADER, MAX_FILE_BYTES, MAX_LEARNED_FILE_BYTES,
};

pub const CUSTOM_FILE: &str = "user-phrases.txt";
pub const CUSTOM_ENGLISH_FILE: &str = "user-english.txt";
pub const LEARNED_DIR: &str = "learned";
pub const BASE_FILE: &str = "words.txt";
pub const ENGLISH_BASE_FILE: &str = "en-words.txt";
/// Rewritten whenever learned words are forgotten, so that every process drops its copies.
pub const RESET_FILE: &str = "reset";
const RESET_HEADER: &str = "# te.ime reset 1";
const MAX_RESET_BYTES: usize = 4096;
const LOCK_FILE: &str = "lock";
const JOURNAL_PREFIX: &str = "journal-";
const ENGLISH_JOURNAL_PREFIX: &str = "en-journal-";
const JOURNAL_EXTENSION: &str = "txt";
/// Past either, the next refresh merges the journals into the base file.
const COMPACT_JOURNALS: usize = 16;
const COMPACT_JOURNAL_BYTES: u64 = 64 * 1024;
/// Lines kept while the journal cannot be written; older ones stay in memory only.
const MAX_PENDING: usize = 1000;
/// Another process holds the lock for an append (well under a millisecond) or a merge; past
/// this the work waits for the next attempt, so typing never stalls for long.
const LOCK_ATTEMPTS: u32 = 50;
const LOCK_RETRY: Duration = Duration::from_millis(2);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
}

/// The reset marker: a new `id` each time learned words are forgotten, and the latest use (on
/// the dictionaries' clock) they were forgotten up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reset {
    pub id: u64,
    pub through: u64,
}

/// The files as [`Files::read_if_changed`] found them; missing and unreadable ones are left out.
#[derive(Debug, Default)]
pub struct Contents {
    pub custom: Option<String>,
    pub custom_english: Option<String>,
    /// The base file, if any, first.
    pub learned: Vec<(PathBuf, String)>,
    /// The English base file, if any, first.
    pub learned_english: Vec<(PathBuf, String)>,
    pub reset: Option<Reset>,
    /// The reset marker was rewritten or removed since the last read: the learned words were
    /// forgotten, or the folder deleted.
    pub forgotten: bool,
    /// A file of a plugin appeared, disappeared or changed since the last read.
    pub plugins_changed: bool,
}

/// The exclusive hold on the lock file, released when dropped.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

#[derive(Debug)]
pub struct Files {
    dir: PathBuf,
    learned: PathBuf,
    journal: PathBuf,
    english_journal: PathBuf,
    save: bool,
    /// Every file as last read, sorted by path; `None` before the first read.
    seen: Option<Vec<Stamp>>,
    /// The reset marker's ID as last read, `Some(None)` while there was none; `None` before
    /// the first read.
    reset_id: Option<Option<u64>>,
    /// Learned-word lines not yet in the journal.
    pending: Vec<String>,
    /// Learned English word lines not yet in the English journal.
    pending_english: Vec<String>,
    /// A write failed and was logged; the next failure is not.
    failed: bool,
}

impl Files {
    pub fn new(dir: &Path, save: bool) -> Self {
        let pid = std::process::id();
        let name = format!("{JOURNAL_PREFIX}{pid}.{JOURNAL_EXTENSION}");
        let en_name = format!("{ENGLISH_JOURNAL_PREFIX}{pid}.{JOURNAL_EXTENSION}");
        Self::with_journals(dir, save, &name, &en_name)
    }

    /// Files written through a journal of the given name, for a writer that is not a text
    /// service, such as the sync plugin.
    pub fn with_journal(dir: &Path, save: bool, name: &str) -> Self {
        let en_name = format!(
            "{ENGLISH_JOURNAL_PREFIX}{}.{JOURNAL_EXTENSION}",
            std::process::id()
        );
        Self::with_journals(dir, save, name, &en_name)
    }

    pub fn with_english_journal(dir: &Path, save: bool, name: &str) -> Self {
        let zh_name = format!("{JOURNAL_PREFIX}{}.{JOURNAL_EXTENSION}", std::process::id());
        Self::with_journals(dir, save, &zh_name, name)
    }

    fn with_journals(dir: &Path, save: bool, name: &str, english_name: &str) -> Self {
        let learned = dir.join(LEARNED_DIR);
        Self {
            dir: dir.to_path_buf(),
            journal: learned.join(name),
            english_journal: learned.join(english_name),
            learned,
            save,
            seen: None,
            reset_id: None,
            pending: Vec::new(),
            pending_english: Vec::new(),
            failed: false,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn base(&self) -> PathBuf {
        self.learned.join(BASE_FILE)
    }

    pub fn english_base(&self) -> PathBuf {
        self.learned.join(ENGLISH_BASE_FILE)
    }

    /// Writes `line` (one learned word, with its line end) to this process's journal, or keeps
    /// it for the next attempt while another process holds the lock.
    pub fn record(&mut self, line: String) {
        if !self.save {
            return;
        }
        if self.pending.len() >= MAX_PENDING {
            self.pending.remove(0);
        }
        self.pending.push(line);
        self.save_pending();
    }

    /// Writes `line` (one learned English word, with its line end) to this process's English
    /// journal, or keeps it for the next attempt while another process holds the lock.
    pub fn record_english(&mut self, line: String) {
        if !self.save {
            return;
        }
        if self.pending_english.len() >= MAX_PENDING {
            self.pending_english.remove(0);
        }
        self.pending_english.push(line);
        self.save_pending();
    }

    /// Lines learned before the words were forgotten elsewhere are dropped with them.
    pub fn clear_pending(&mut self) {
        self.pending.clear();
        self.pending_english.clear();
    }

    pub fn save_pending(&mut self) {
        if !self.save || (self.pending.is_empty() && self.pending_english.is_empty()) {
            return;
        }
        let Ok(lock) = self.lock_exclusive().map_err(|error| match error.kind() {
            io::ErrorKind::WouldBlock => {}
            // The folder or the lock file in it: this process may not write there.
            io::ErrorKind::PermissionDenied => {
                log::warn!(target: log_target::DICT, "learned words kept in memory: folder not writable");
                self.save = false;
                self.pending.clear();
                self.pending_english.clear();
            }
            kind => self.report(kind),
        }) else {
            return;
        };
        let mut ok = true;
        if !self.pending.is_empty() {
            let journal = self.journal.clone();
            let lines = std::mem::take(&mut self.pending);
            match self.append_to(&journal, LEARNED_HEADER, &lines) {
                Ok(()) => {}
                Err(error) => {
                    self.pending = lines;
                    self.report(error.kind());
                    ok = false;
                }
            }
        }
        if !self.pending_english.is_empty() {
            let journal = self.english_journal.clone();
            let lines = std::mem::take(&mut self.pending_english);
            match self.append_to(&journal, ENGLISH_LEARNED_HEADER, &lines) {
                Ok(()) => {}
                Err(error) => {
                    self.pending_english = lines;
                    self.report(error.kind());
                    ok = false;
                }
            }
        }
        if ok {
            self.failed = false;
        }
        drop(lock);
    }

    fn report(&mut self, kind: io::ErrorKind) {
        if !self.failed {
            log::warn!(target: log_target::DICT, "learned words not saved: {kind}");
        }
        self.failed = true;
    }

    /// Appends `lines` to `journal`; the caller holds the lock.
    fn append_to(&mut self, journal: &Path, header: &str, lines: &[String]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(journal)?;
        let len = file.metadata()?.len();
        let mut text = String::new();
        if len == 0 {
            text.push_str(header);
            text.push('\n');
        } else if !ends_with_newline(&mut file, len)? {
            // A line cut short by a crash must not swallow the next one.
            text.push('\n');
        }
        for line in lines {
            text.push_str(line);
        }
        file.write_all(text.as_bytes())?;
        drop(file);
        log::debug!(target: log_target::DICT, "learned words saved count={}", lines.len());
        // The words are already in memory: only other processes' changes need a reread.
        self.mark_seen(journal);
        Ok(())
    }

    /// The files' contents if any of them appeared, disappeared or changed size or
    /// modification time since the last read; a few stats otherwise. No lock is taken, so
    /// readers never hold up a process saving a word: the stamps are taken before the files
    /// are read, and anything written or merged meanwhile makes them differ at the next call,
    /// which reads again. A read that missed words drops none, as the caller keeps the words it
    /// already has.
    pub fn read_if_changed(&mut self) -> Option<Contents> {
        let stamps = self.stamps();
        if self.seen.as_ref() == Some(&stamps) {
            return None;
        }
        let plugins = self.dir.join(PLUGINS_DIR);
        let in_plugins = |s: &&Stamp| s.path.starts_with(&plugins);
        let plugins_changed = self.seen.as_ref().is_none_or(|seen| {
            !seen
                .iter()
                .filter(in_plugins)
                .eq(stamps.iter().filter(in_plugins))
        });
        let custom_path = self.dir.join(CUSTOM_FILE);
        let custom_english_path = self.dir.join(CUSTOM_ENGLISH_FILE);
        let reset = self.reset();
        let id = reset.map(|r| r.id);
        // A marker changed or removed is forgetting. One appearing is the first save, unless
        // it forgets words, as in a folder an earlier version made without a marker.
        let forgotten = match (self.reset_id, reset) {
            (Some(Some(old)), _) => id != Some(old),
            (Some(None), Some(reset)) => reset.through > 0,
            _ => false,
        };
        self.reset_id = Some(id);
        let mut contents = Contents {
            plugins_changed,
            reset,
            forgotten,
            ..Contents::default()
        };
        if stamps.iter().any(|stamp| stamp.path == custom_path) {
            contents.custom = read(&custom_path, MAX_FILE_BYTES);
        }
        if stamps.iter().any(|stamp| stamp.path == custom_english_path) {
            contents.custom_english = read(&custom_english_path, MAX_FILE_BYTES);
        }
        contents.learned = self.read_learned_files(&stamps);
        contents.learned_english = self.read_learned_english_files(&stamps);
        self.seen = Some(stamps);
        Some(contents)
    }

    /// Makes the next [`Files::read_if_changed`] read everything, as when plugins are turned
    /// on or off.
    pub fn forget_seen(&mut self) {
        self.seen = None;
    }

    /// Takes the stamp of a file this process just wrote as read, so that the write is not a
    /// change to read again.
    fn mark_seen(&mut self, path: &Path) {
        if let (Some(seen), Some(stamp)) = (self.seen.as_mut(), stamp(path)) {
            seen.retain(|s| s.path != path);
            seen.push(stamp);
            seen.sort_by(|a, b| a.path.cmp(&b.path));
        }
    }

    /// Every learned file, the base first, read now; for a merge under the exclusive lock.
    pub fn read_learned(&self) -> Vec<(PathBuf, String)> {
        self.read_learned_files(&self.stamps())
    }

    /// Every learned English file, the base first, read now; for a merge under the exclusive lock.
    pub fn read_learned_english(&self) -> Vec<(PathBuf, String)> {
        self.read_learned_english_files(&self.stamps())
    }

    fn read_learned_files(&self, stamps: &[Stamp]) -> Vec<(PathBuf, String)> {
        let base = self.base();
        let mut learned: Vec<(PathBuf, String)> = stamps
            .iter()
            .filter(|s| {
                s.path == base || (s.path.starts_with(&self.learned) && is_journal(&s.path))
            })
            .filter_map(|s| Some((s.path.clone(), read(&s.path, MAX_LEARNED_FILE_BYTES)?)))
            .collect();
        learned.sort_by_key(|(path, _)| *path != base);
        learned
    }

    fn read_learned_english_files(&self, stamps: &[Stamp]) -> Vec<(PathBuf, String)> {
        let base = self.english_base();
        let mut learned: Vec<(PathBuf, String)> = stamps
            .iter()
            .filter(|s| {
                s.path == base || (s.path.starts_with(&self.learned) && is_english_journal(&s.path))
            })
            .filter_map(|s| Some((s.path.clone(), read(&s.path, MAX_LEARNED_FILE_BYTES)?)))
            .collect();
        learned.sort_by_key(|(path, _)| *path != base);
        learned
    }

    /// Whether the journals have grown enough to be merged into the base file.
    pub fn wants_compaction(&self) -> bool {
        let Some(seen) = &self.seen else {
            return false;
        };
        let journals: Vec<&Stamp> = seen.iter().filter(|s| is_journal(&s.path)).collect();
        self.save
            && (journals.len() > COMPACT_JOURNALS
                || journals.iter().map(|s| s.len).sum::<u64>() > COMPACT_JOURNAL_BYTES)
    }

    /// Whether the English journals have grown enough to be merged into the English base file.
    pub fn wants_english_compaction(&self) -> bool {
        let Some(seen) = &self.seen else {
            return false;
        };
        let journals: Vec<&Stamp> = seen
            .iter()
            .filter(|s| is_english_journal(&s.path))
            .collect();
        self.save
            && (journals.len() > COMPACT_JOURNALS
                || journals.iter().map(|s| s.len).sum::<u64>() > COMPACT_JOURNAL_BYTES)
    }

    /// Held while appending to a journal, merging and forgetting, so a merge never removes a
    /// journal with lines it did not read. The first holder also writes the reset marker, so
    /// that deleting the folder later reads as forgetting everything.
    pub fn lock_exclusive(&mut self) -> io::Result<Lock> {
        fs::create_dir_all(&self.learned)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.learned.join(LOCK_FILE))?;
        let lock = hold(file)?;
        let path = self.learned.join(RESET_FILE);
        if !path.exists() {
            let first = Reset {
                id: new_reset_id(),
                through: 0,
            };
            match self.write_reset(first) {
                Ok(()) => {
                    if self.reset_id.is_some() {
                        self.reset_id = Some(Some(first.id));
                    }
                    self.mark_seen(&path);
                }
                Err(error) => {
                    log::debug!(target: log_target::DICT, "reset marker not written: {}", error.kind());
                }
            }
        }
        Ok(lock)
    }

    /// The reset marker as it is now.
    pub fn reset(&self) -> Option<Reset> {
        read(&self.learned.join(RESET_FILE), MAX_RESET_BYTES).and_then(|text| parse_reset(&text))
    }

    /// Writes the reset marker whole; the caller holds the lock.
    pub fn write_reset(&self, reset: Reset) -> io::Result<()> {
        let path = self.learned.join(RESET_FILE);
        replace(
            &path,
            &format!("{RESET_HEADER}\n{}\t{}\n", reset.id, reset.through),
        )
    }

    /// Writes the base file whole: beside it first, then moved over it.
    pub fn replace_base(&self, text: &str) -> io::Result<()> {
        replace(&self.base(), text)
    }

    /// Writes the English base file whole: beside it first, then moved over it.
    pub fn replace_english_base(&self, text: &str) -> io::Result<()> {
        replace(&self.english_base(), text)
    }

    /// Appends one custom-phrase line (`text<Tab>reading\n`) to `user-phrases.txt` under the lock.
    pub fn append_custom(&mut self, line: &str) -> io::Result<()> {
        if !self.save {
            return Ok(());
        }
        let lock = match self.lock_exclusive() {
            Ok(lock) => lock,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                log::warn!(
                    target: log_target::DICT,
                    "custom words kept in memory: folder not writable"
                );
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        let path = self.dir.join(CUSTOM_FILE);
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&path)?;
        let len = file.metadata()?.len();
        let mut text = String::new();
        if len > 0 && !ends_with_newline(&mut file, len)? {
            text.push('\n');
        }
        text.push_str(line);
        file.write_all(text.as_bytes())?;
        drop(file);
        self.mark_seen(&path);
        drop(lock);
        Ok(())
    }

    /// Appends `lines` (learned-word lines) to this writer's journal at once, under the lock.
    pub fn append_now(&mut self, lines: Vec<String>) -> io::Result<()> {
        let _lock = self.lock_exclusive()?;
        let journal = self.journal.clone();
        self.append_to(&journal, LEARNED_HEADER, &lines)
    }

    /// Appends `lines` (learned English word lines) to this writer's English journal at once,
    /// under the lock.
    pub fn append_english_now(&mut self, lines: Vec<String>) -> io::Result<()> {
        let _lock = self.lock_exclusive()?;
        let journal = self.english_journal.clone();
        self.append_to(&journal, ENGLISH_LEARNED_HEADER, &lines)
    }

    pub fn remove(&self, paths: &[PathBuf]) {
        for path in paths {
            if let Err(error) = fs::remove_file(path)
                && error.kind() != io::ErrorKind::NotFound
            {
                log::debug!(target: log_target::DICT, "learned file not removed: {}", error.kind());
            }
        }
    }

    fn stamps(&self) -> Vec<Stamp> {
        let mut stamps: Vec<Stamp> = [
            self.dir.join(CUSTOM_FILE),
            self.dir.join(CUSTOM_ENGLISH_FILE),
            self.base(),
            self.english_base(),
            self.learned.join(RESET_FILE),
        ]
        .iter()
        .filter_map(|path| stamp(path))
        .collect();
        if let Ok(entries) = fs::read_dir(&self.learned) {
            stamps.extend(
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| is_journal(path) || is_english_journal(path))
                    .filter_map(|path| stamp(&path)),
            );
        }
        // The files directly in each plugin's folder: descriptors and data.
        if let Ok(plugins) = fs::read_dir(self.dir.join(PLUGINS_DIR)) {
            for plugin in plugins.filter_map(Result::ok) {
                if let Ok(files) = fs::read_dir(plugin.path()) {
                    stamps.extend(
                        files
                            .filter_map(Result::ok)
                            .filter_map(|entry| stamp(&entry.path())),
                    );
                }
            }
        }
        stamps.sort_by(|a, b| a.path.cmp(&b.path));
        stamps
    }
}

/// An ID unlike any earlier one: the time with the process ID, never 0.
pub fn new_reset_id() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    (nanos ^ (u64::from(std::process::id()) << 32)).max(1)
}

fn parse_reset(text: &str) -> Option<Reset> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next() != Some(RESET_HEADER) {
        return None;
    }
    let (id, through) = lines.find(|l| !l.trim().is_empty())?.split_once('\t')?;
    Some(Reset {
        id: id.parse().ok()?,
        through: through.parse().ok().filter(|t| *t <= LATEST_TIME)?,
    })
}

/// Writes `path` whole: beside it first, then moved over it.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("new");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

pub(crate) fn hold(file: File) -> io::Result<Lock> {
    let mut attempts = 0;
    loop {
        attempts += 1;
        match file.try_lock() {
            Ok(()) => return Ok(Lock { _file: file }),
            Err(TryLockError::WouldBlock) if attempts < LOCK_ATTEMPTS => {
                std::thread::sleep(LOCK_RETRY);
            }
            Err(TryLockError::WouldBlock) => return Err(io::ErrorKind::WouldBlock.into()),
            Err(TryLockError::Error(error)) => return Err(error),
        }
    }
}

fn is_journal(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    name.starts_with(JOURNAL_PREFIX)
        && path.extension().and_then(|e| e.to_str()) == Some(JOURNAL_EXTENSION)
}

fn is_english_journal(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    name.starts_with(ENGLISH_JOURNAL_PREFIX)
        && path.extension().and_then(|e| e.to_str()) == Some(JOURNAL_EXTENSION)
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some(Stamp {
        path: path.to_path_buf(),
        len: metadata.len(),
        modified: metadata.modified().ok(),
    })
}

pub fn read(path: &Path, max_bytes: usize) -> Option<String> {
    match fs::read(path) {
        Ok(bytes) if bytes.len() > max_bytes => {
            log::warn!(target: log_target::DICT, "user words file ignored bytes={}", bytes.len());
            None
        }
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!(target: log_target::DICT, "user words file unreadable: {}", error.kind());
            }
            None
        }
    }
}

fn ends_with_newline(file: &mut File, len: u64) -> io::Result<bool> {
    file.seek(SeekFrom::Start(len - 1))?;
    let mut last = [0u8];
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_markers_read_back() {
        let reset = Reset { id: 42, through: 7 };
        let text = format!("{RESET_HEADER}\n{}\t{}\n", reset.id, reset.through);
        assert_eq!(parse_reset(&text), Some(reset));
        assert_eq!(parse_reset("# te.ime reset 2\n1\t2\n"), None);
        assert_eq!(parse_reset(&format!("{RESET_HEADER}\nx\t2\n")), None);
        assert_ne!(new_reset_id(), 0);
    }
}
