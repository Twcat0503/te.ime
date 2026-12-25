//! What this device remembers about updates, in `updates.ini` of the te.ime folder. It is
//! deliberately not settings.ini, which te-sync copies to other devices: the channel followed,
//! what may happen in the background and the indexes already read belong to this device alone.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, io};

use te_core::settings;

use crate::update::Channel;

const FILE: &str = "updates.ini";
const ANNOUNCED: &str = "announced.";
const CATALOG: &str = "catalog.";
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// What may happen without the user asking for it each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoUpdate {
    Off,
    Notify,
    Download,
}

impl AutoUpdate {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "notify" => Some(Self::Notify),
            "download" => Some(Self::Download),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Notify => "notify",
            Self::Download => "download",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub channel: Channel,
    /// `None` until the user has answered, which counts as off.
    pub auto: Option<AutoUpdate>,
    /// When the last background check read the index, in seconds since 1970.
    pub checked: Option<u64>,
    /// The versions the user has been told about, by plugin or `te.ime`.
    pub announced: BTreeMap<String, String>,
    /// The plugins installed from the official catalog, with what their files held.
    pub catalog_plugins: BTreeMap<String, String>,
    serials: Serials,
}

/// The newest index read of each channel; their numbers have nothing to do with each other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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

    /// One older than what was read before is refused: whoever serves it could be holding a
    /// newer release back.
    fn accept(&mut self, channel: Channel, serial: u64) -> Result<(), String> {
        let seen = match channel {
            Channel::Release => &mut self.release,
            Channel::Dev => &mut self.dev,
        };
        if seen.is_some_and(|seen| serial < seen) {
            return Err("更新資訊比上次讀到的舊，請稍後再試".to_owned());
        }
        *seen = Some(serial);
        Ok(())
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
            match key {
                "channel" => state.channel = Channel::parse(value).unwrap_or_default(),
                "auto" => state.auto = AutoUpdate::parse(value),
                "checked" => state.checked = value.parse().ok(),
                _ => {
                    if let Some(name) = key.strip_prefix(ANNOUNCED) {
                        state.announced.insert(name.to_owned(), value.to_owned());
                    } else if let Some(id) = key.strip_prefix(CATALOG) {
                        state
                            .catalog_plugins
                            .insert(id.to_owned(), value.to_owned());
                    }
                }
            }
            state.serials.read_line(key, value);
        }
        state
    }

    /// Changes what is stored while no other `te-plugin` can: a background check that ends
    /// just as the user switches it off must not put the old choice back.
    pub fn change<T>(
        ime_dir: &Path,
        change: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let _lock = lock(ime_dir).map_err(|err| format!("無法儲存更新狀態：{err}"))?;
        let before = Self::load(ime_dir);
        let mut state = before.clone();
        let result = change(&mut state)?;
        if state != before {
            state.save(ime_dir)?;
        }
        Ok(result)
    }

    fn save(&self, ime_dir: &Path) -> Result<(), String> {
        let mut text = format!("channel = {}\n", self.channel.as_str());
        if let Some(auto) = self.auto {
            let _ = writeln!(text, "auto = {}", auto.as_str());
        }
        if let Some(checked) = self.checked {
            let _ = writeln!(text, "checked = {checked}");
        }
        for (name, version) in &self.announced {
            let _ = writeln!(text, "{ANNOUNCED}{name} = {version}");
        }
        for (id, contents) in &self.catalog_plugins {
            let _ = writeln!(text, "{CATALOG}{id} = {contents}");
        }
        self.serials.write_to(&mut text);
        let temporary = ime_dir.join(format!("{FILE}.{}.tmp", std::process::id()));
        fs::write(&temporary, text)
            .and_then(|()| fs::rename(&temporary, ime_dir.join(FILE)))
            .map_err(|err| {
                let _ = fs::remove_file(&temporary);
                format!("無法儲存更新狀態：{err}")
            })
    }
}

/// `hold_lock` gives up as soon as someone typing would notice. Nobody types here, and a choice
/// just made must not be lost to a check that is storing its result.
fn lock(ime_dir: &Path) -> io::Result<impl Sized + use<>> {
    let started = Instant::now();
    loop {
        match settings::hold_lock(&ime_dir.join(FILE)) {
            Err(err)
                if err.kind() == io::ErrorKind::WouldBlock && started.elapsed() < LOCK_WAIT => {}
            held => return held,
        }
    }
}

/// Remembers the serial of an index just read from `channel`, and refuses one older than
/// what was read before.
pub fn accept_serial(ime_dir: &Path, channel: Channel, serial: u64) -> Result<(), String> {
    State::change(ime_dir, |state| state.serials.accept(channel, serial))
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
        let set = |change: &dyn Fn(&mut State)| {
            State::change(&ime_dir, |state| {
                change(state);
                Ok(state.clone())
            })
            .unwrap()
        };
        let text = || fs::read_to_string(ime_dir.join(FILE)).unwrap();
        set(&|state| state.channel = Channel::Dev);
        assert_eq!(
            text(),
            "channel = dev\nserial.release = 5\nserial.dev = 2\n"
        );

        let stored = set(&|state| {
            state.auto = Some(AutoUpdate::Notify);
            state.checked = Some(1_798_000_000);
            state.announced = BTreeMap::from([
                ("te.ime".to_owned(), "0.1.0-beta.13".to_owned()),
                ("tech-terms".to_owned(), "1.2.0".to_owned()),
            ]);
            state.catalog_plugins = BTreeMap::from([("tech-terms".to_owned(), "0f".to_owned())]);
        });
        assert_eq!(
            text(),
            "channel = dev\nauto = notify\nchecked = 1798000000\n\
             announced.te.ime = 0.1.0-beta.13\nannounced.tech-terms = 1.2.0\n\
             catalog.tech-terms = 0f\n\
             serial.release = 5\nserial.dev = 2\n"
        );
        assert_eq!(State::load(&ime_dir), stored);
        let mut names: Vec<_> = fs::read_dir(&ime_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["updates.ini", "updates.lock"]);
    }

    #[test]
    fn changes_made_at_the_same_time_all_stay() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let dir = dir.path();
                scope.spawn(move || {
                    for step in 0..10 {
                        State::change(dir, |state| {
                            let name = format!("plugin-{writer}-{step}");
                            state.announced.insert(name, "1.0.0".to_owned());
                            Ok(())
                        })
                        .unwrap();
                    }
                });
            }
        });
        assert_eq!(State::load(dir.path()).announced.len(), 40);
    }

    #[test]
    fn a_change_waits_for_another_one_to_end() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let held = lock(dir.path()).unwrap();
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| accept_serial(dir.path(), Channel::Release, 4));
            std::thread::sleep(Duration::from_millis(400));
            assert_eq!(State::load(dir.path()), State::default());
            drop(held);
            waiting.join().unwrap().unwrap();
        });
        assert_eq!(State::load(dir.path()).serials.release, Some(4));
    }

    #[test]
    fn a_refused_change_stores_nothing() {
        let dir = PrivateDir::new("te-plugin-state-test").unwrap();
        let refused = State::change(dir.path(), |state| {
            state.auto = Some(AutoUpdate::Download);
            Err::<(), _>("no".to_owned())
        });
        assert!(refused.is_err());
        assert_eq!(State::load(dir.path()), State::default());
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
            "auto = always\nchecked = yesterday\n",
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
