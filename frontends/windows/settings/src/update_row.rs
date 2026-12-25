//! What the update rows of the window show and offer, apart from their controls
//! (docs/adr/0051-automatic-updates.md).

use crate::catalog_client::{Auto, Channel, UpdateCheck, installed_text};
use crate::choices;

/// What the thread that works for the rows sends.
#[derive(Debug)]
pub enum Step {
    /// The source, and what the user chose to happen in the background, if anything yet.
    Settings(Result<(Channel, Option<Auto>), String>),
    Auto(Result<Auto, String>),
    Checked(UpdateCheck),
    /// The download is complete; the administrator prompt comes next.
    Installing,
    /// The version installed, or nothing when the user declined.
    Installed(Result<Option<String>, String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    ReadingSettings,
    ChangingAuto,
    Checking,
    Downloading,
    Installing,
}

/// One thing at a time: while the rows are busy, none of their controls answers.
#[derive(Debug, Default)]
pub struct Updates {
    /// Whether this program is the installed one, which alone can install.
    can_install: bool,
    /// Windows may block a new version, which is not signed.
    smart_app_control: bool,
    channel: Option<Channel>,
    auto: Option<Auto>,
    /// The user has never been asked.
    ask: bool,
    work: Option<Work>,
    check: Option<UpdateCheck>,
    /// How the last action ended, in place of the check's answer.
    outcome: Option<String>,
}

impl Updates {
    pub fn new(can_install: bool) -> Self {
        Self {
            can_install,
            ..Self::default()
        }
    }

    pub fn with_smart_app_control(self, on: bool) -> Self {
        Self {
            smart_app_control: on,
            ..self
        }
    }

    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    /// Unknown until te-plugin has said it.
    pub fn channel(&self) -> Option<Channel> {
        self.channel
    }

    /// What happens in the background: nothing until the user has chosen. Unknown until
    /// te-plugin has said it, and to a program that is not the installed one: a task for it
    /// would start whatever lies there later.
    pub fn auto(&self) -> Option<Auto> {
        self.auto.filter(|_| self.can_install)
    }

    /// Whether to ask the user now, which happens once.
    pub fn take_question(&mut self) -> bool {
        self.can_install && std::mem::take(&mut self.ask)
    }

    pub fn read_settings(&mut self) {
        self.work = Some(Work::ReadingSettings);
    }

    pub fn start_auto(&mut self) {
        self.work = Some(Work::ChangingAuto);
        self.outcome = None;
    }

    pub fn start_check(&mut self) {
        self.work = Some(Work::Checking);
        self.check = None;
        self.outcome = None;
    }

    pub fn start_install(&mut self) {
        self.work = Some(Work::Downloading);
        self.outcome = None;
    }

    pub fn take(&mut self, step: Step) {
        self.work = None;
        match step {
            Step::Settings(Ok((channel, auto))) => {
                self.channel = Some(channel);
                self.ask = auto.is_none();
                self.auto = Some(auto.unwrap_or(Auto::Off));
            }
            Step::Settings(Err(error)) => {
                self.outcome = Some(format!("無法讀取更新設定：{error}"));
            }
            Step::Auto(Ok(auto)) => self.auto = Some(auto),
            Step::Auto(Err(error)) => {
                self.outcome = Some(format!("無法變更自動更新：{error}"));
            }
            Step::Checked(check) => {
                self.channel = check.channel.or(self.channel);
                self.check = Some(check);
            }
            Step::Installing => self.work = Some(Work::Installing),
            Step::Installed(Ok(Some(version))) => {
                self.outcome = Some(installed_text(&version));
                if let Some(check) = &mut self.check {
                    check.release = Ok(None);
                }
            }
            Step::Installed(Ok(None)) => self.outcome = Some("已取消".to_owned()),
            Step::Installed(Err(error)) => self.outcome = Some(format!("無法更新：{error}")),
        }
    }

    /// The thread ended without an answer.
    pub fn lost(&mut self) {
        let error = "te-plugin 執行失敗".to_owned();
        match self.work {
            None => {}
            Some(Work::ReadingSettings) => self.take(Step::Settings(Err(error))),
            Some(Work::ChangingAuto) => self.take(Step::Auto(Err(error))),
            Some(Work::Checking) => self.take(Step::Checked(UpdateCheck::failed(error))),
            Some(Work::Downloading | Work::Installing) => self.take(Step::Installed(Err(error))),
        }
    }

    /// What another source has is not known until the next check.
    pub fn channel_set(&mut self, set: Result<Channel, String>) {
        match set {
            Ok(channel) => {
                self.channel = Some(channel);
                self.check = None;
                self.outcome = None;
            }
            Err(error) => self.outcome = Some(format!("無法變更更新來源：{error}")),
        }
    }

    pub fn forget_updated_plugins(&mut self, installed: &[(String, String)]) {
        if let Some(check) = &mut self.check {
            check.forget_updated_plugins(installed);
        }
    }

    /// `running` is the version of this process.
    pub fn status(&self, running: &str) -> Option<String> {
        match self.work {
            Some(Work::Checking) => return Some(choices::CHECKING_UPDATE.to_owned()),
            Some(Work::Downloading) => return Some(choices::DOWNLOADING_UPDATE.to_owned()),
            Some(Work::Installing) => return Some(choices::INSTALLING_UPDATE.to_owned()),
            Some(Work::ReadingSettings | Work::ChangingAuto) | None => {}
        }
        if self.outcome.is_some() {
            return self.outcome.clone();
        }
        let mut text = self.check.as_ref()?.release_text(running);
        if self.smart_app_control && self.offers_install() {
            text.push_str(choices::MAY_BE_BLOCKED);
        }
        Some(text)
    }

    pub fn plugins_text(&self) -> Option<String> {
        self.check.as_ref()?.plugins_text()
    }

    pub fn offers_install(&self) -> bool {
        self.can_install
            && self.channel.is_some()
            && self.check.as_ref().is_some_and(UpdateCheck::has_release)
    }

    pub fn page(&self) -> Option<&str> {
        self.check.as_ref()?.page()
    }

    pub fn offers_plugins(&self) -> bool {
        self.check
            .as_ref()
            .and_then(|check| check.plugins.as_ref().ok())
            .is_some_and(|plugins| !plugins.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_client::{NewRelease, PluginUpdate};

    const RUNNING: &str = "0.1.0-beta.12";

    fn found() -> UpdateCheck {
        UpdateCheck {
            channel: Some(Channel::Dev),
            current: Some(RUNNING.to_owned()),
            release: Ok(Some(NewRelease {
                version: "0.1.0-beta.13".to_owned(),
                page: Some("https://example.org/".to_owned()),
            })),
            plugins: Ok(vec![PluginUpdate {
                id: "sync".to_owned(),
                name: "設定同步".to_owned(),
                version: "2".to_owned(),
            }]),
        }
    }

    fn checked(can_install: bool) -> Updates {
        let mut updates = Updates::new(can_install);
        updates.start_check();
        updates.take(Step::Checked(found()));
        updates
    }

    fn status(updates: &Updates) -> String {
        updates.status(RUNNING).unwrap_or_default()
    }

    #[test]
    fn a_check_and_an_install_from_start_to_end() {
        let mut updates = Updates::new(true);
        updates.read_settings();
        assert!(updates.busy());
        assert_eq!((updates.channel(), updates.status(RUNNING)), (None, None));
        updates.take(Step::Settings(Ok((Channel::Release, Some(Auto::Off)))));
        assert!(!updates.busy() && !updates.take_question());
        assert_eq!(updates.channel(), Some(Channel::Release));

        updates.start_check();
        assert!(updates.busy());
        assert_eq!(status(&updates), "檢查中…");
        updates.take(Step::Checked(found()));
        // The source may have been changed elsewhere, as with the te-plugin command.
        assert_eq!(updates.channel(), Some(Channel::Dev));
        assert_eq!(status(&updates), "有新版 0.1.0-beta.13");
        assert!(updates.offers_install() && updates.page().is_some());

        updates.start_install();
        assert_eq!(status(&updates), "下載中…");
        // Its buttons stay, disabled, so that the rows do not jump.
        assert!(updates.busy() && updates.offers_install());
        updates.take(Step::Installing);
        assert!(updates.busy());
        assert_eq!(status(&updates), "安裝中…");
        updates.take(Step::Installed(Ok(Some("0.1.0-beta.13".to_owned()))));
        assert!(!updates.busy() && !updates.offers_install() && updates.page().is_none());
        assert_eq!(
            status(&updates),
            "已安裝 0.1.0-beta.13，重新開啟應用程式後生效"
        );
        assert!(updates.offers_plugins());
    }

    #[test]
    fn a_failed_or_declined_install_can_be_tried_again() {
        let mut updates = checked(true);
        for (end, text) in [
            (Ok(None), "已取消"),
            (Err("空間不足".to_owned()), "無法更新：空間不足"),
        ] {
            updates.start_install();
            updates.take(Step::Installed(end));
            assert_eq!(status(&updates), text);
            assert!(!updates.busy() && updates.offers_install() && updates.page().is_some());
        }
        updates.start_check();
        assert_eq!(status(&updates), "檢查中…");
        assert!(!updates.offers_install() && updates.page().is_none());
    }

    #[test]
    fn a_new_version_that_windows_may_block_says_so_before_the_install() {
        let mut updates = checked(true).with_smart_app_control(true);
        assert_eq!(
            status(&updates),
            "有新版 0.1.0-beta.13（智慧型應用程式控制可能會擋下）"
        );
        updates.start_install();
        updates.take(Step::Installed(Err("空間不足".to_owned())));
        assert_eq!(status(&updates), "無法更新：空間不足");
        // Nothing to warn about without an install.
        let elsewhere = checked(false).with_smart_app_control(true);
        assert_eq!(status(&elsewhere), "有新版 0.1.0-beta.13");
        let mut newest = Updates::new(true).with_smart_app_control(true);
        newest.take(Step::Checked(UpdateCheck {
            release: Ok(None),
            ..found()
        }));
        assert_eq!(status(&newest), "已是最新版本");
    }

    #[test]
    fn only_the_installed_program_installs() {
        let updates = checked(false);
        assert!(!updates.offers_install());
        assert!(updates.page().is_some());
    }

    #[test]
    fn another_source_clears_the_answer_and_a_failure_keeps_it() {
        let mut updates = checked(true);
        updates.channel_set(Err("無法寫入".to_owned()));
        assert_eq!(status(&updates), "無法變更更新來源：無法寫入");
        assert_eq!(updates.channel(), Some(Channel::Dev));
        assert!(updates.offers_install());
        updates.channel_set(Ok(Channel::Release));
        assert_eq!(updates.channel(), Some(Channel::Release));
        assert_eq!(updates.status(RUNNING), None);
        assert_eq!(updates.plugins_text(), None);
        assert!(!updates.offers_install() && !updates.offers_plugins());
    }

    #[test]
    fn the_user_is_asked_once_and_only_by_the_installed_program() {
        let unasked = || Step::Settings(Ok((Channel::Release, None)));
        let mut updates = Updates::new(true);
        assert!(!updates.take_question());
        updates.take(unasked());
        assert_eq!(updates.auto(), Some(Auto::Off));
        assert!(updates.take_question());
        assert!(!updates.take_question());
        let mut elsewhere = Updates::new(false);
        elsewhere.take(unasked());
        assert_eq!(elsewhere.auto(), None);
        assert!(!elsewhere.take_question());
    }

    #[test]
    fn a_choice_that_cannot_be_stored_leaves_the_old_one() {
        let mut updates = Updates::new(true);
        updates.take(Step::Settings(Ok((Channel::Release, Some(Auto::Notify)))));
        updates.start_auto();
        assert!(updates.busy());
        updates.take(Step::Auto(Err("無法建立工作排程".to_owned())));
        assert_eq!(updates.auto(), Some(Auto::Notify));
        assert_eq!(status(&updates), "無法變更自動更新：無法建立工作排程");
        updates.start_auto();
        updates.take(Step::Auto(Ok(Auto::Download)));
        assert_eq!(updates.auto(), Some(Auto::Download));
        assert_eq!(updates.status(RUNNING), None);
    }

    #[test]
    fn a_thread_that_dies_ends_its_work() {
        let mut updates = Updates::new(true);
        updates.lost();
        assert_eq!(updates.status(RUNNING), None);
        updates.read_settings();
        updates.lost();
        assert_eq!(status(&updates), "無法讀取更新設定：te-plugin 執行失敗");
        updates.start_auto();
        updates.lost();
        assert_eq!(status(&updates), "無法變更自動更新：te-plugin 執行失敗");
        updates.start_check();
        updates.lost();
        assert_eq!(status(&updates), "無法檢查更新：te-plugin 執行失敗");
        updates.start_install();
        updates.lost();
        assert_eq!(status(&updates), "無法更新：te-plugin 執行失敗");
        assert!(!updates.busy());
    }
}
