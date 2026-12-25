//! What the system's scheduler runs: checks at most once a day, and only for someone who chose
//! so (docs/adr/0051-automatic-updates.md). Showing the notification is up to the caller.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use crate::fetch::FetchPolicy;
use crate::state::{AutoUpdate, State};
use crate::update::{Channel, Source};
use crate::{Updates, check_updates, installer, json_opt, plugin_update};

/// Less than a day, or a scheduler running a little early would skip every other day.
const MIN_INTERVAL_SECONDS: u64 = 20 * 60 * 60;
/// No plugin can have this ID: a dot is not allowed in one.
const TE_IME: &str = "te.ime";
/// How long the program of a plugin, such as a sync, may take to end.
pub const PATIENCE: Duration = Duration::from_secs(60);

pub struct Job<'a> {
    pub ime_dir: &'a Path,
    pub downloads: &'a Path,
    pub source: &'a Source,
    pub catalog_url: &'a str,
    pub policy: &'a FetchPolicy,
    pub target: &'a str,
    pub current: &'a str,
    /// Whether `catalog_url` is the official catalog, whose plugins may be replaced.
    pub official_catalog: bool,
    /// The connection is paid for by volume, so nothing is downloaded but the two indexes.
    pub metered: bool,
    /// Seconds since 1970.
    pub now: u64,
    pub patience: Duration,
}

pub struct Outcome {
    updates: Updates,
    /// Something here is new since the user was last told.
    announce: bool,
    /// The version that is ready to install, or why it is not; `None` when none was wanted.
    download: Option<Result<String, String>>,
    plugins: Vec<Replaced>,
}

/// A plugin that was replaced by a newer version, or why it was not.
struct Replaced {
    id: String,
    name: String,
    version: String,
    result: Result<(), String>,
}

/// `None` when nothing was to be done, in which case the network was not used.
pub fn run(job: &Job) -> Result<Option<Outcome>, String> {
    let state = State::load(job.ime_dir);
    if !wanted(&state) || !due(state.checked, job.now) {
        return Ok(None);
    }
    let mut updates = check_updates(
        job.ime_dir,
        job.source,
        job.catalog_url,
        job.policy,
        job.target,
        job.current,
    )?;
    let Some(auto) = record_check(job.ime_dir, job.source.channel, &updates, job.now)? else {
        return Ok(None);
    };
    let may_download = auto == AutoUpdate::Download && !job.metered;
    let download = (may_download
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
    let plugins = if may_download && job.official_catalog {
        replace_plugins(job, &mut updates)
    } else {
        Vec::new()
    };
    let announce = record_announced(job.ime_dir, job.source.channel, &updates)?;
    Ok(Some(Outcome {
        updates,
        announce,
        download,
        plugins,
    }))
}

/// Takes the plugins that were replaced out of `updates`; the rest is still on offer.
fn replace_plugins(job: &Job, updates: &mut Updates) -> Vec<Replaced> {
    let mut replaced = Vec::new();
    let Ok(plugins) = &mut updates.plugins else {
        return replaced;
    };
    plugins.retain(|update| {
        let entry = &update.entry;
        let Some(installed) = plugin_update::replaceable(job.ime_dir, entry) else {
            return true;
        };
        let result = plugin_update::replace(
            job.ime_dir,
            &installed,
            entry,
            job.policy,
            job.target,
            job.patience,
        );
        let on_offer = result.is_err();
        replaced.push(Replaced {
            id: entry.id.clone(),
            name: entry.name.clone(),
            version: entry.version.clone(),
            result,
        });
        on_offer
    });
    replaced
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

/// `None` when the user switched checking off or chose the other channel in the meantime.
fn still_wanted(state: &State, channel: Channel) -> Option<AutoUpdate> {
    state
        .auto
        .filter(|_| wanted(state) && state.channel == channel)
}

/// Stores that the check was made, unless the user no longer wants it.
fn record_check(
    ime_dir: &Path,
    channel: Channel,
    updates: &Updates,
    now: u64,
) -> Result<Option<AutoUpdate>, String> {
    State::change(ime_dir, |state| {
        let auto = still_wanted(state, channel);
        // An index that could not be read is tried again the next time, not a day later.
        if auto.is_some() && updates.te_ime.is_ok() {
            state.checked = Some(now);
        }
        Ok(auto)
    })
}

/// Stores what is on offer and says whether any of it is new to the user.
fn record_announced(ime_dir: &Path, channel: Channel, updates: &Updates) -> Result<bool, String> {
    State::change(ime_dir, |state| {
        if still_wanted(state, channel).is_none() {
            return Ok(false);
        }
        let found = announceable(updates, &state.announced);
        let announce = found
            .iter()
            .any(|(name, version)| state.announced.get(name) != Some(version));
        state.announced = found;
        Ok(announce)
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
            found.extend(
                plugins
                    .iter()
                    .map(|p| (p.entry.id.clone(), p.entry.version.clone())),
            );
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
        for plugin in &self.plugins {
            let (name, version) = (&plugin.name, &plugin.version);
            match &plugin.result {
                Ok(()) => out.push_str(&format!("\n已更新「{name}」到 {version}")),
                Err(err) => out.push_str(&format!("\n無法更新「{name}」：{err}")),
            }
        }
        out
    }

    fn plugins_json(&self) -> String {
        let plugins: Vec<String> = self
            .plugins
            .iter()
            .map(|p| {
                format!(
                    "{{\"id\":{},\"name\":{},\"version\":{},\"error\":{}}}",
                    json_opt(Some(&p.id)),
                    json_opt(Some(&p.name)),
                    json_opt(Some(&p.version)),
                    json_opt(p.result.as_ref().err().map(String::as_str)),
                )
            })
            .collect();
        plugins.join(",")
    }

    pub fn to_json(&self) -> String {
        let downloaded = self.download.as_ref().and_then(|d| d.as_ref().ok());
        let error = self.download.as_ref().and_then(|d| d.as_ref().err());
        format!(
            "{{\"ok\":true,\"checked\":true,\"announce\":{},\"downloaded\":{},\
             \"download_error\":{},\"plugin_updates\":[{}],\"updates\":{}}}",
            self.announce,
            json_opt(downloaded.map(String::as_str)),
            json_opt(error.map(String::as_str)),
            self.plugins_json(),
            self.updates.to_json(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp::PrivateDir;
    use crate::update::Release;

    #[test]
    fn a_choice_made_during_the_check_wins() {
        let dir = PrivateDir::new("te-plugin-background").unwrap();
        let updates = Updates {
            current: "0.1.0-beta.12".to_owned(),
            channel: Channel::Release,
            te_ime: Ok(Some(Release {
                version: "0.1.0-beta.13".to_owned(),
                date: None,
                page: String::new(),
                paused: false,
                assets: BTreeMap::new(),
            })),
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
        let record = || record_check(dir.path(), Channel::Release, &updates, 5).unwrap();
        let announce = || record_announced(dir.path(), Channel::Release, &updates).unwrap();
        for (auto, channel) in [
            (Some(AutoUpdate::Off), Channel::Release),
            (None, Channel::Release),
            (Some(AutoUpdate::Download), Channel::Dev),
        ] {
            store(auto, channel);
            assert_eq!(record(), None);
            assert!(!announce());
            let state = State::load(dir.path());
            assert_eq!(state.checked, None);
            assert!(state.announced.is_empty());
        }
        store(Some(AutoUpdate::Notify), Channel::Release);
        assert_eq!(record(), Some(AutoUpdate::Notify));
        assert_eq!(State::load(dir.path()).checked, Some(5));
        assert!(announce());
        assert!(!announce());
    }
}
