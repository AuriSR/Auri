//! NVDA's configuration profiles, as far as the state owner has to do with
//! them: it tells whoever keeps them when the focus comes to another
//! application, and when a say all starts and ends (NVDA's application and
//! say all triggers), and works by the settings it is given back before it
//! says anything more, as NVDA switches profiles before it speaks.
//!
//! A say all of any kind is one trigger: of the caret, of browse mode (also
//! the one a page that loaded starts), of a row or a column of a table, and
//! of the Auri Cursor. It is entered before the first of it is handed to
//! speech, and exited once when it is over: when its last line was spoken,
//! or when a key, a command or the focus ended it. A key or a command ends
//! it before anything the command says, as NVDA cancels speech, and say all
//! with it, before every command. A say all that starts while one is on
//! ends that one first.

use super::*;

/// What the state owner knows of the profiles.
#[derive(Default)]
pub(super) struct Switch {
    /// Who keeps them. Without anyone, nothing is told.
    pub(super) keeper: Option<Arc<dyn auri_control::Profiles>>,
    /// The say all trigger was entered and not exited yet.
    say_all: bool,
    /// Without anyone keeping profiles (safe mode), whether the triggers
    /// were switched off: NVDA's secure mode switches them all the same.
    triggers_off: bool,
}

impl<P: Provider> Core<P> {
    /// Whether profiles are kept: the application is to be asked for its name for them.
    pub(super) fn profiles_kept(&self) -> bool {
        self.profiles.keeper.is_some()
    }

    /// The focus is in the application called `name` now (`None`: it has no name).
    pub(super) fn profiles_follow_application(&mut self, name: Option<&str>) {
        let Some(keeper) = self.profiles.keeper.clone() else { return };
        self.work_by(keeper.application(name.unwrap_or("")));
    }

    /// A say all starts: before the first of it is handed to speech, so
    /// that its first words already follow the say all profile.
    pub(super) fn say_all_begins(&mut self) {
        let Some(keeper) = self.profiles.keeper.clone() else { return };
        if std::mem::replace(&mut self.profiles.say_all, true) {
            self.work_by(keeper.say_all(false));
        }
        self.work_by(keeper.say_all(true));
    }

    /// The say all trigger is exited when no say all is on any more. Asked
    /// wherever one may have ended; told once.
    pub(super) fn say_all_over(&mut self) {
        if !self.profiles.say_all || self.reads_on() {
            return;
        }
        self.profiles.say_all = false;
        if let Some(keeper) = self.profiles.keeper.clone() {
            self.work_by(keeper.say_all(false));
        }
    }

    /// A say all of some kind is on.
    pub(super) fn reads_on(&self) -> bool {
        self.say_all.is_some() || self.browse.reading.is_some() || self.browse.table.reading.is_some() || self.review_says_all()
    }

    /// A command of the profiles (NVDA's toggle of the triggers, its report
    /// of the profile and the command of each profile): the settings it
    /// leaves in force are taken before what came of it is said.
    pub(super) fn profile_command(&mut self, command: auri_control::ProfileCommand, at: Instant) {
        use auri_control::{ProfileCommand, ProfileNews};
        let news = match self.profiles.keeper.clone() {
            Some(keeper) => {
                let answer = keeper.command(command);
                self.work_by(answer.settings);
                answer.news
            }
            // No profiles are kept (Auri runs without its files): the normal configuration is all there is.
            None => match command {
                ProfileCommand::Report => ProfileNews::Active(None),
                ProfileCommand::ToggleTriggers => {
                    self.profiles.triggers_off = !self.profiles.triggers_off;
                    if self.profiles.triggers_off {
                        ProfileNews::TriggersDisabled
                    } else {
                        ProfileNews::TriggersEnabled
                    }
                }
                ProfileCommand::Toggle(_) => ProfileNews::Missing,
            },
        };
        self.say_profile(news, Some(at));
    }

    /// Say `news` of the profiles: what a command of them did (`at`: when
    /// it was asked for), or which profile the settings window edits now.
    pub(super) fn say_profile(&mut self, news: auri_control::ProfileNews, at: Option<Instant>) {
        use auri_control::ProfileNews::*;
        use auri_i18n::ProfileMessage as Said;
        let message = match &news {
            TriggersDisabled => Said::TriggersDisabled,
            TriggersEnabled => Said::TriggersEnabled,
            Active(name) => Said::Active(name.as_deref()),
            Suspended => Said::Suspended,
            Activated(name) => Said::Activated(name),
            Deactivated(name) => Said::Deactivated(name),
            Editing(name) => Said::Editing(name.as_deref()),
            // A profile that is not there, or cannot be read, is not spoken of.
            Missing => return self.unread(None),
        };
        let text = auri_i18n::profile_text(self.cfg.language, &message);
        match at {
            Some(at) => self.say_result(&text, Some(at)),
            // Said after what the window says of itself, as NVDA's message is.
            None => self.say_message(&text, Priority::Normal, false),
        }
    }

    fn work_by(&mut self, settings: Option<auri_control::CoreSettings>) {
        if let Some(settings) = settings {
            self.configure(settings);
        }
    }
}
