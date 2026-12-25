//! What the system's scheduler runs: checks at most once a day, and only for someone who chose
//! so (docs/adr/0051-automatic-updates.md). Showing the notification is up to the caller.

use std::collections::BTreeMap;
use std::path::Path;

use crate::fetch::FetchPolicy;
use crate::state::{AutoUpdate, State};
use crate::update::{Channel, Source};
use crate::{Updates, check_updates, installer, json_opt};

/// Less than a day, or a scheduler running a little early would skip every other day.
const MIN_INTERVAL_SECONDS: u64 = 20 * 60 * 60;
/// No plugin can have this ID: a dot is not allowed in one.
const TE_IME: &str = "te.ime";

pub struct Job<'a> {
    pub ime_dir: &'a Path,
    pub downloads: &'a Path,
    pub source: &'a Source,
    pub catalog_url: &'a str,
    pub policy: &'a FetchPolicy,
    pub target: &'a str,
    pub current: &'a str,
    /// The connection is paid for by volume, so nothing large is downloaded.
    pub metered: bool,
    /// Seconds since 1970.
    pub now: u64,
}

pub struct Outcome {
    updates: Updates,
    /// Something here is new since the user was last told.
    announce: bool,
    /// The version that is ready to install, or why it is not; `None` when none was wanted.
    download: Option<Result<String, String>>,
}

/// `None` when nothing was to be done, in which case the network was not used.
pub fn run(job: &Job) -> Result<Option<Outcome>, String> {
    let state = State::load(job.ime_dir);
    if !wanted(&state) || !due(state.checked, job.now) {
        return Ok(None);
    }
    let updates = check_updates(
        job.ime_dir,
        job.source,
        job.catalog_url,
        job.policy,
        job.target,
        job.current,
    )?;
    let Some((auto, announce)) = record(job.ime_dir, job.source.channel, &updates, job.now)? else {
        return Ok(None);
    };
    let download = (auto == AutoUpdate::Download
        && !job.metered
        && matches!(updates.te_ime, Ok(Some(_)))
        && installer::has_package(job.target))
    .then(|| {
        installer::download(
            job.ime_dir,
            job.downloads,
            job.source,
            job.policy,
            job.target,
            job.current,
        )
        .map(|found| found.version)
    });
    Ok(Some(Outcome {
        updates,
        announce,
        download,
    }))
}

fn wanted(state: &State) -> bool {
    !matches!(state.auto, None | Some(AutoUpdate::Off))
}

/// A time in the future comes from a clock that was wrong, so it does not count.
fn due(checked: Option<u64>, now: u64) -> bool {
    checked.is_none_or(|checked| {
        now.checked_sub(checked)
            .is_none_or(|passed| passed >= MIN_INTERVAL_SECONDS)
    })
}

/// Stores what was found and says whether to tell the user. `None` when the user switched
/// checking off or chose the other channel in the meantime.
fn record(
    ime_dir: &Path,
    channel: Channel,
    updates: &Updates,
    now: u64,
) -> Result<Option<(AutoUpdate, bool)>, String> {
    State::change(ime_dir, |state| {
        let Some(auto) = state.auto.filter(|_| wanted(state)) else {
            return Ok(None);
        };
        if state.channel != channel {
            return Ok(None);
        }
        // An index that could not be read is tried again the next time, not a day later.
        if updates.te_ime.is_ok() {
            state.checked = Some(now);
        }
        let found = announceable(updates, &state.announced);
        let announce = found
            .iter()
            .any(|(name, version)| state.announced.get(name) != Some(version));
        state.announced = found;
        Ok(Some((auto, announce)))
    })
}

/// The versions on offer. The half that could not be checked stays as it was, so that a server
/// coming back does not repeat an old notification.
fn announceable(
    updates: &Updates,
    announced: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    match &updates.te_ime {
        Ok(release) => {
            found.extend(
                release
                    .iter()
                    .map(|release| (TE_IME.to_owned(), release.version.clone())),
            );
        }
        Err(_) => found.extend(announced.get_key_value(TE_IME).map(owned)),
    }
    match &updates.plugins {
        Ok(plugins) => {
            found.extend(plugins.iter().map(|p| (p.id.clone(), p.version.clone())));
        }
        Err(_) => {
            found.extend(
                announced
                    .iter()
                    .filter(|(name, _)| *name != TE_IME)
                    .map(owned),
            );
        }
    }
    found
}

fn owned((name, version): (&String, &String)) -> (String, String) {
    (name.clone(), version.clone())
}

impl Outcome {
    pub fn to_text(&self) -> String {
        let mut out = self.updates.to_text();
        match &self.download {
            Some(Ok(version)) => out.push_str(&format!("\n已下載 te.ime {version}")),
            Some(Err(err)) => out.push_str(&format!("\n無法下載：{err}")),
            None => {}
        }
        out
    }

    pub fn to_json(&self) -> String {
        let downloaded = self.download.as_ref().and_then(|d| d.as_ref().ok());
        let error = self.download.as_ref().and_then(|d| d.as_ref().err());
        format!(
            "{{\"ok\":true,\"checked\":true,\"announce\":{},\"downloaded\":{},\
             \"download_error\":{},\"updates\":{}}}",
            self.announce,
            json_opt(downloaded.map(String::as_str)),
            json_opt(error.map(String::as_str)),
            self.updates.to_json(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp::PrivateDir;

    #[test]
    fn a_choice_made_during_the_check_wins() {
        let dir = PrivateDir::new("te-plugin-background").unwrap();
        let updates = Updates {
            current: "0.1.0-beta.12".to_owned(),
            channel: Channel::Release,
            te_ime: Ok(None),
            plugins: Ok(Vec::new()),
        };
        let store = |auto, channel| {
            State::change(dir.path(), |state| {
                state.auto = auto;
                state.channel = channel;
                Ok(())
            })
            .unwrap();
        };
        let record = || record(dir.path(), Channel::Release, &updates, 5).unwrap();
        for (auto, channel) in [
            (Some(AutoUpdate::Off), Channel::Release),
            (None, Channel::Release),
            (Some(AutoUpdate::Download), Channel::Dev),
        ] {
            store(auto, channel);
            assert_eq!(record(), None);
            assert_eq!(State::load(dir.path()).checked, None);
        }
        store(Some(AutoUpdate::Notify), Channel::Release);
        assert_eq!(record(), Some((AutoUpdate::Notify, false)));
        assert_eq!(State::load(dir.path()).checked, Some(5));
    }
}
