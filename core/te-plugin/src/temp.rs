//! Private temporary folders for downloads and extraction.
//!
//! On Linux the temporary folder is shared by every account, so a name another account can guess
//! and create first would let it swap files between the SHA-256 check and the install. Each
//! folder is therefore new (`create_dir` refuses one that exists) and, on Unix, only its owner
//! can open it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const ATTEMPTS: usize = 16;

static SEQ: AtomicU64 = AtomicU64::new(0);

/// A folder removed with everything in it when dropped.
#[derive(Debug)]
pub struct PrivateDir(PathBuf);

impl PrivateDir {
    pub fn new(prefix: &str) -> io::Result<Self> {
        Self::new_in(&std::env::temp_dir(), prefix)
    }

    pub fn new_in(parent: &Path, prefix: &str) -> io::Result<Self> {
        for _ in 0..ATTEMPTS {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!("{prefix}-{}-{seq}-{nanos:x}", std::process::id()));
            match create_private(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "無法建立新的暫存資料夾（名稱一直被占用）",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Creates `path` with its missing parents; on Unix only their owner can open the new ones.
#[cfg(unix)]
pub fn create_private_all(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

#[cfg(not(unix))]
pub fn create_private_all(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

#[cfg(unix)]
fn create_private(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(unix))]
fn create_private(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_new_private_and_removed_when_dropped() {
        let parent = PrivateDir::new("te-plugin-temp-test").unwrap();
        let a = PrivateDir::new_in(parent.path(), "x").unwrap();
        let b = PrivateDir::new_in(parent.path(), "x").unwrap();
        assert_ne!(a.path(), b.path());
        assert!(a.path().is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(a.path()).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }
        let kept = a.path().to_path_buf();
        fs::write(kept.join("file"), b"x").unwrap();
        drop(a);
        assert!(!kept.exists());
    }

    #[test]
    fn an_existing_folder_is_never_reused() {
        let parent = PrivateDir::new("te-plugin-temp-test").unwrap();
        let taken = parent.path().join("someone-else");
        fs::create_dir(&taken).unwrap();
        let err = create_private(&taken).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
    }
}
