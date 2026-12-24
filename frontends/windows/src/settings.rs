//! The user's settings file (docs/adr/0023-user-settings.md), words
//! (docs/adr/0025-user-dictionary-and-learning.md) and data packs
//! (docs/adr/0027-plugin-descriptor-and-data-packs.md), shared by the text services of every
//! thread in the process and read again only when they changed.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use te_core::code_mode::CodeAppRuleAction;
use te_core::game_mode::GameAppRuleAction;
use te_core::settings::{self, DIR_NAME, FILE_NAME};
use te_core::user_dict::LEARNED_DIR;
use te_core::{Platform, Settings, SettingsFile, UserDictionary};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_RoamingAppData, KF_FLAG_NO_PACKAGE_REDIRECTION, SHGetKnownFolderPath,
};

use crate::acl::allow_app_containers;
use crate::launch::in_app_container;
use crate::logger::APP;

static FILE: Mutex<Option<SettingsFile>> = Mutex::new(None);
static USER: OnceLock<Arc<UserDictionary>> = OnceLock::new();

/// The settings, read again first if the file appeared, disappeared or changed; then the
/// user's words likewise, since other applications may have learned some, with the data packs
/// the settings leave on.
pub fn current() -> Settings {
    let settings = without_words();
    if let Some(user) = USER.get() {
        user.set_disabled_plugins(&settings.disabled_plugins);
        user.refresh();
    }
    settings
}

/// [`current`] without the user's words. While a composition is open, new words would change
/// what Enter sends but not what the document shows (ISSUE-0031).
pub fn without_words() -> Settings {
    with_file(|file| {
        file.refresh();
        file.settings().clone()
    })
}

fn with_file<T>(body: impl FnOnce(&mut SettingsFile) -> T) -> T {
    let mut file = FILE.lock().unwrap_or_else(|e| e.into_inner());
    body(file.get_or_insert_with(|| SettingsFile::new(path(), Platform::Windows)))
}

/// Saves the width of punctuation the toggle key or the menu chose as the
/// `chinese_punctuation` setting, so te-settings.exe shows it and it outlasts a restart
/// (docs/adr/0034-punctuation-width.md). False when it was not saved: an app container may not
/// write the user's folder, and the width then stays in the shared compartment only.
pub fn save_punctuation(full_width: bool) -> bool {
    if in_app_container() {
        return false;
    }
    let Some(path) = with_file(|file| file.path().map(Path::to_path_buf)) else {
        return false;
    };
    let value = if full_width { "on" } else { "off" };
    let saved = settings::save_value(
        &path,
        "chinese_punctuation",
        value,
        Platform::Windows,
        |new| {
            // Applications outside app containers read the file either way.
            let _ = allow_app_containers(new, false);
        },
    );
    match saved {
        Ok(_) => true,
        Err(error) => {
            log::warn!(target: APP, "punctuation width not saved: {}", error.kind());
            false
        }
    }
}

/// Saves a mutually-exclusive Code mode rule for `app_id` in `settings.ini` and reloads the
/// cached settings file so focus changes see it immediately.
pub fn save_code_app_rule(app_id: &str, action: CodeAppRuleAction) -> bool {
    save_app_rule("code", |path, before_replace| {
        settings::save_code_app_rule(path, app_id, action, Platform::Windows, before_replace)
    })
}

/// Like `save_code_app_rule`, for game mode (docs/adr/0048-game-mode-minecraft.md decision 6).
pub fn save_game_app_rule(app_id: &str, action: GameAppRuleAction) -> bool {
    save_app_rule("game", |path, before_replace| {
        settings::save_game_app_rule(path, app_id, action, Platform::Windows, before_replace)
    })
}

fn save_app_rule(
    kind: &str,
    save: impl FnOnce(&Path, fn(&Path)) -> std::io::Result<Settings>,
) -> bool {
    if in_app_container() {
        return false;
    }
    let Some(path) = with_file(|file| file.path().map(Path::to_path_buf)) else {
        return false;
    };
    let saved = save(&path, |new| {
        let _ = allow_app_containers(new, false);
    });
    match saved {
        Ok(_) => {
            with_file(|file| {
                file.reload();
            });
            true
        }
        Err(error) => {
            log::warn!(target: APP, "{kind} app rule not saved: {}", error.kind());
            false
        }
    }
}

/// The user's words, opened by the first text service of the process from the folder of the
/// settings file.
pub fn user_dictionary() -> Arc<UserDictionary> {
    Arc::clone(USER.get_or_init(|| {
        let Some(dir) = path()
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
        else {
            return Arc::new(UserDictionary::new());
        };
        // An app container may not write the user's folder: its words stay in its memory.
        let save = !in_app_container();
        if save {
            prepare_folder(&dir);
        }
        let disabled = with_file(|file| file.settings().disabled_plugins.clone());
        Arc::new(UserDictionary::open_with_disabled(&dir, save, &disabled))
    }))
}

/// Creates the folder of learned words, and lets text services in app containers read the
/// te.ime folder and every file later saved in it: custom words, data packs and the words other
/// applications learned (docs/adr/0026-forgetting-and-the-shared-folder.md). te-settings.exe
/// does the same for folders made before this.
fn prepare_folder(dir: &Path) {
    let folder = dir.join(LEARNED_DIR);
    if folder.is_dir() {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&folder) {
        log::warn!(target: APP, "learned words folder not created: {}", error.kind());
        return;
    }
    if let Err(error) = allow_app_containers(dir, true) {
        log::warn!(target: APP, "te.ime folder not shared with app containers: {error}");
    }
}

/// The te.ime folder of this test process.
#[cfg(test)]
pub fn user_folder() -> PathBuf {
    let file = path().unwrap();
    file.parent().unwrap().to_path_buf()
}

/// Inside an app container the known folder would be the package's own; the flag asks for
/// the user's, which is where te-settings.exe writes.
fn path() -> Option<PathBuf> {
    // Tests never touch the user's own folder, as in te-capi.
    if cfg!(test) {
        let dir = std::env::temp_dir().join(format!("te-windows-{}", std::process::id()));
        return Some(dir.join(FILE_NAME));
    }
    // SAFETY: no token and a known folder ID; the returned string is freed below.
    let found = unsafe {
        SHGetKnownFolderPath(
            &FOLDERID_RoamingAppData,
            KF_FLAG_NO_PACKAGE_REDIRECTION,
            None,
        )
    };
    let Ok(text) = found else {
        return settings::default_path();
    };
    // SAFETY: on success the string is NUL-terminated and belongs to the caller.
    let folder = unsafe { text.to_string() };
    // SAFETY: allocated by the shell with CoTaskMemAlloc and not used after this.
    unsafe { CoTaskMemFree(Some(text.0 as *const _)) };
    match folder {
        Ok(folder) if !folder.is_empty() => {
            Some(PathBuf::from(folder).join(DIR_NAME).join(FILE_NAME))
        }
        _ => settings::default_path(),
    }
}
