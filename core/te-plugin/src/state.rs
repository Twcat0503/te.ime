//! What this device remembers about updates, in `updates.ini` of the te.ime folder. It is
//! deliberately not settings.ini, which te-sync copies to other devices: the channel followed
//! and the indexes already read belong to this device alone.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::update::Channel;

const FILE: &str = "updates.ini";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct State {
    pub channel: Channel,
    release_serial: Option<u64>,
    dev_serial: Option<u64>,
}

impl State {
    /// A missing file or unusable values mean the release channel and no index read yet.
    pub fn load(ime_dir: &Path) -> Self {
        let mut state = Self::default();
        let text = fs::read_to_string(ime_dir.join(FILE)).unwrap_or_default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "channel" => state.channel = Channel::parse(value).unwrap_or_default(),
                "serial.release" => state.release_serial = value.parse().ok(),
                "serial.dev" => state.dev_serial = value.parse().ok(),
                _ => {}
            }
        }
        state
    }

    pub fn save(&self, ime_dir: &Path) -> Result<(), String> {
        let mut text = format!("channel = {}\n", self.channel.as_str());
        for (channel, serial) in [("release", self.release_serial), ("dev", self.dev_serial)] {
            if let Some(serial) = serial {
                let _ = writeln!(text, "serial.{channel} = {serial}");
            }
        }
        let temporary = ime_dir.join(format!("{FILE}.{}.tmp", std::process::id()));
        fs::create_dir_all(ime_dir)
            .and_then(|()| fs::write(&temporary, text))
            .and_then(|()| fs::rename(&temporary, ime_dir.join(FILE)))
            .map_err(|err| {
                let _ = fs::remove_file(&temporary);
                format!("無法儲存更新狀態：{err}")
            })
    }
}

/// Remembers the serial of an index just read from `channel`, and refuses one older than
/// what was read before: whoever serves it could be holding a newer release back.
pub fn accept_serial(ime_dir: &Path, channel: Channel, serial: u64) -> Result<(), String> {
    let mut state = State::load(ime_dir);
    let seen = match channel {
        Channel::Release => &mut state.release_serial,
        Channel::Dev => &mut state.dev_serial,
    };
    if seen.is_some_and(|seen| serial < seen) {
        return Err("更新資訊比上次讀到的舊，請稍後再試".to_owned());
    }
    if *seen == Some(serial) {
        return Ok(());
    }
    *seen = Some(serial);
    state.save(ime_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp::PrivateDir;

    #[test]
    fn keeps_the_channel_and_both_serials() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let ime_dir = dir.path().join("te.ime");
        assert_eq!(State::load(&ime_dir), State::default());
        assert_eq!(State::default().channel, Channel::Release);

        accept_serial(&ime_dir, Channel::Release, 5).unwrap();
        accept_serial(&ime_dir, Channel::Dev, 2).unwrap();
        let mut state = State::load(&ime_dir);
        state.channel = Channel::Dev;
        state.save(&ime_dir).unwrap();
        assert_eq!(
            fs::read_to_string(ime_dir.join(FILE)).unwrap(),
            "channel = dev\nserial.release = 5\nserial.dev = 2\n"
        );
        assert_eq!(State::load(&ime_dir), state);
        assert_eq!(fs::read_dir(&ime_dir).unwrap().count(), 1);
    }

    #[test]
    fn a_serial_may_stay_or_grow_but_not_go_down() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let accept = |serial| accept_serial(dir.path(), Channel::Release, serial);
        for serial in [5, 5, 7] {
            accept(serial).unwrap();
        }
        assert!(accept(6).unwrap_err().contains("比上次讀到的舊"));
        assert_eq!(State::load(dir.path()).release_serial, Some(7));
        accept_serial(dir.path(), Channel::Dev, 1).unwrap();
    }

    #[test]
    fn damaged_contents_mean_the_defaults() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        for text in [
            "",
            "\u{0}\u{1}",
            "channel = beta\nserial.release = -1\nserial.dev = x\n",
        ] {
            fs::write(dir.path().join(FILE), text).unwrap();
            assert_eq!(State::load(dir.path()), State::default(), "{text:?}");
        }
        fs::write(dir.path().join(FILE), b"channel = dev\n\xff").unwrap();
        assert_eq!(State::load(dir.path()), State::default());
    }

    #[test]
    fn failing_to_store_a_serial_is_an_error() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let taken = dir.path().join("file");
        fs::write(&taken, b"x").unwrap();
        assert!(accept_serial(&taken, Channel::Release, 1).is_err());
    }
}
