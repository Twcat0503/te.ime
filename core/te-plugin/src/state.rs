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
    serials: Serials,
}

/// The newest index read of each channel; their numbers have nothing to do with each other.
#[derive(Debug, Default, PartialEq, Eq)]
struct Serials {
    release: Option<u64>,
    dev: Option<u64>,
}

impl Serials {
    fn read_line(&mut self, key: &str, value: &str) {
        match key {
            "serial.release" => self.release = value.parse().ok(),
            "serial.dev" => self.dev = value.parse().ok(),
            _ => {}
        }
    }

    fn write_to(&self, text: &mut String) {
        for (channel, serial) in [("release", self.release), ("dev", self.dev)] {
            if let Some(serial) = serial {
                let _ = writeln!(text, "serial.{channel} = {serial}");
            }
        }
    }

    /// Whether `serial` is new. One older than what was read before is refused: whoever serves
    /// it could be holding a newer release back.
    fn accept(&mut self, channel: Channel, serial: u64) -> Result<bool, String> {
        let seen = match channel {
            Channel::Release => &mut self.release,
            Channel::Dev => &mut self.dev,
        };
        if seen.is_some_and(|seen| serial < seen) {
            return Err("更新資訊比上次讀到的舊，請稍後再試".to_owned());
        }
        Ok(seen.replace(serial) != Some(serial))
    }
}

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
}

impl State {
    /// A missing file or unusable values mean the release channel and no index read yet.
    pub fn load(ime_dir: &Path) -> Self {
        let mut state = Self::default();
        let text = fs::read_to_string(ime_dir.join(FILE)).unwrap_or_default();
        for (key, value) in lines(&text) {
            if key == "channel" {
                state.channel = Channel::parse(value).unwrap_or_default();
            }
            state.serials.read_line(key, value);
        }
        state
    }

    pub fn save(&self, ime_dir: &Path) -> Result<(), String> {
        let mut text = format!("channel = {}\n", self.channel.as_str());
        self.serials.write_to(&mut text);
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
/// what was read before.
pub fn accept_serial(ime_dir: &Path, channel: Channel, serial: u64) -> Result<(), String> {
    let mut state = State::load(ime_dir);
    if state.serials.accept(channel, serial)? {
        state.save(ime_dir)?;
    }
    Ok(())
}

/// The same for the step that installs, which has a file of its own beside what it installed.
/// Returns what that file has to hold once an index with `serial` has been installed from.
pub fn serials_after_install(file: &Path, channel: Channel, serial: u64) -> Result<String, String> {
    let known = match fs::read(file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("無法讀取更新紀錄：{err}")),
    };
    let mut serials = Serials::default();
    for (key, value) in lines(&known) {
        serials.read_line(key, value);
    }
    serials.accept(channel, serial)?;
    let mut text = String::new();
    serials.write_to(&mut text);
    Ok(text)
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
        assert_eq!(State::load(dir.path()).serials.release, Some(7));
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
    fn the_installing_step_keeps_both_serials_and_takes_no_older_one() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let file = dir.path().join("serials.ini");
        let after = |channel, serial| serials_after_install(&file, channel, serial);
        assert_eq!(after(Channel::Dev, 3).unwrap(), "serial.dev = 3\n");
        // Asking changes nothing: the install may still fail.
        assert!(!file.exists());

        fs::write(&file, "serial.release = 5\nserial.dev = 3\n").unwrap();
        for (serial, text) in [
            (5, "serial.release = 5\nserial.dev = 3\n"),
            (6, "serial.release = 6\nserial.dev = 3\n"),
        ] {
            assert_eq!(after(Channel::Release, serial).unwrap(), text);
        }
        let older = after(Channel::Release, 4).unwrap_err();
        assert!(older.contains("比上次讀到的舊"), "{older}");
        assert!(after(Channel::Dev, 2).is_err());

        // Damage must not stop every update from now on; not being able to look must.
        fs::write(&file, b"serial.release = \xff\n").unwrap();
        assert!(after(Channel::Release, 1).is_ok());
        assert!(serials_after_install(dir.path(), Channel::Release, 9).is_err());
    }

    #[test]
    fn failing_to_store_a_serial_is_an_error() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let taken = dir.path().join("file");
        fs::write(&taken, b"x").unwrap();
        assert!(accept_serial(&taken, Channel::Release, 1).is_err());
    }
}
