//! NVDA's Screen Curtain: the screen made black, so that nobody looking
//! sees what is on it, while everything goes on as before for the user.
//!
//! The platform makes the screen black (a [`Curtain`]); here is NVDA's
//! way with it. Auri+Control+Escape pressed once makes it black until
//! Auri ends, pressed twice until it is turned off, and turns it off when
//! it is black; pressed again it says what it did. Unless the user said
//! not to, Auri asks first (NVDA's warning, with No as its default). The
//! setting makes it black from the start, and Auri's settings window
//! turns it on and off. A sound is played as the screen goes black and
//! comes back. When the platform loses it (the X server went away), Auri
//! says the screen shows again.

use super::*;
use auri_i18n::CurtainMessage;
use futures_util::future::BoxFuture;

/// What makes the screen black: the platform's way (in an X11 session, the
/// gamma ramps of every CRTC set to zero; on some Wayland desktops, a black sheet above everything).
pub trait Curtain: Send + Sync {
    /// Make the screen black. False when it could not be made so.
    fn raise(&self) -> BoxFuture<'static, bool>;
    /// Show the screen again.
    fn lower(&self) -> BoxFuture<'static, ()>;
}

/// The window that warns before the screen is made black.
const WARNING: &str = "curtain-warning";

/// Where the Screen Curtain is.
#[derive(Default)]
pub(super) struct CurtainState {
    /// The platform's curtain; `None` where the screen cannot be made black.
    curtain: Option<Arc<dyn Curtain>>,
    /// The screen is black.
    pub(super) up: bool,
    /// The warning is open and waits for an answer; `Asked::Settings`
    /// when the settings asked for the screen to be black.
    asking: Option<Asked>,
    /// The toggle was pressed once: black until Auri ends (NVDA's `_tempEnableScreenCurtain`).
    temporary: bool,
    /// What the toggle said last, which a third press says again (NVDA's `_toggleScreenCurtainMessage`).
    said: Option<CurtainMessage>,
}

/// What asked for the screen to be black.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Toggle,
    Settings,
}

impl<P: Provider> Core<P> {
    /// Attach the platform's way of making the screen black.
    pub fn with_curtain(mut self, curtain: Arc<dyn Curtain>) -> Self {
        self.curtain.curtain = Some(curtain);
        self
    }

    /// NVDA's Screen Curtain as Auri starts: black when the setting says so;
    /// when it cannot be, the user hears that the screen can be seen.
    pub(super) async fn curtain_at_start(&mut self) {
        if !self.cfg.screen_curtain.enabled {
            return;
        }
        if !self.curtain_raise().await {
            let text = self.curtain_words(CurtainMessage::StartupProblem);
            self.say_message(&text, Priority::Normal, true);
        }
    }

    /// As Auri ends the screen shows again (NVDA's `terminate`): the setting stays.
    pub(super) async fn curtain_at_exit(&mut self) {
        if self.curtain.up {
            self.curtain_lower().await;
        }
    }

    /// NVDA's `toggleScreenCurtain`, pressed for the `repeat`th time.
    pub(super) async fn toggle_curtain(&mut self, repeat: u32, at: Instant) {
        if self.curtain.curtain.is_none() {
            return self.say_curtain(CurtainMessage::NotAvailable, at);
        }
        let first = repeat <= 1;
        if first {
            self.curtain.said = None;
        }
        self.curtain.temporary = first;
        // The warning is up already: it is put up afresh, and read again as
        // it was first, as keys may have cut it short (NVDA speaks its window and its focus again).
        // It still asks what it asked (the settings' question stays theirs). When it cannot be put up
        // (the interface is gone, its answer with it), the question is dropped and the key does its work.
        if self.curtain.asking.is_some() {
            if self.open_curtain_warning() {
                return;
            }
            self.curtain.asking = None;
        }
        if repeat >= 3 {
            if let Some(said) = self.curtain.said {
                self.say_curtain(said, at);
            }
            return;
        }
        if self.curtain.up && first {
            self.curtain_lower().await;
            self.keep_curtain_setting(false);
            self.curtain.said = Some(CurtainMessage::Disabled);
            return self.say_curtain(CurtainMessage::Disabled, at);
        }
        if self.cfg.screen_curtain.warn_on_load && !self.curtain.up {
            self.curtain.asking = Some(Asked::Toggle);
            if self.open_curtain_warning() {
                return;
            }
            // Nothing to ask through: the key was pressed for it, and it is done.
            self.curtain.asking = None;
        }
        self.curtain_enable(at).await;
    }

    /// NVDA's `reportScreenCurtainState`.
    pub(super) fn report_curtain(&mut self, at: Instant) {
        let message = match (self.curtain.curtain.is_some(), self.curtain.up) {
            (false, _) => CurtainMessage::NotAvailable,
            (true, false) => CurtainMessage::Disabled,
            (true, true) if self.cfg.screen_curtain.enabled => CurtainMessage::Enabled,
            (true, true) => CurtainMessage::Temporary,
        };
        self.say_curtain(message, at);
    }

    /// The warning was answered: yes makes the screen black, no leaves it.
    pub(super) async fn curtain_answered(&mut self, yes: bool) {
        let Some(asked) = self.curtain.asking.take() else { return };
        let at = Instant::now();
        match (asked, yes) {
            (Asked::Toggle, true) => self.curtain_enable(at).await,
            (Asked::Toggle, false) => {}
            // As NVDA's check box: black from now on, or the setting off again.
            // Turned off again while it asked, nothing is done.
            (Asked::Settings, true) if !self.cfg.screen_curtain.enabled => {}
            (Asked::Settings, true) if self.curtain_raise().await => {}
            (Asked::Settings, true) => {
                self.keep_curtain_setting(false);
                self.say_curtain(CurtainMessage::CouldNotEnable, at);
            }
            (Asked::Settings, false) => self.keep_curtain_setting(false),
        }
    }

    /// The settings were changed: the screen is made black, or shown again,
    /// when the setting of the Screen Curtain changed (NVDA's check box).
    pub(super) async fn curtain_configured(&mut self, before: bool) {
        let enabled = self.cfg.screen_curtain.enabled;
        if enabled == before || self.curtain.curtain.is_none() {
            return;
        }
        if !enabled {
            if self.curtain.up {
                self.curtain_lower().await;
            }
            return;
        }
        if self.curtain.up || self.curtain.asking.is_some() {
            return;
        }
        if self.cfg.screen_curtain.warn_on_load {
            self.curtain.asking = Some(Asked::Settings);
            if self.open_curtain_warning() {
                return;
            }
            self.curtain.asking = None;
        }
        if !self.curtain_raise().await {
            self.keep_curtain_setting(false);
            self.say_curtain(CurtainMessage::CouldNotEnable, Instant::now());
        }
    }

    /// The platform lost the curtain: the screen shows again.
    pub(super) fn curtain_lost(&mut self) {
        if !std::mem::take(&mut self.curtain.up) {
            return;
        }
        let text = self.curtain_words(CurtainMessage::Disabled);
        self.say_message(&text, Priority::Interrupt, false);
    }

    /// Black until Auri ends, or (pressed twice) until it is turned off.
    async fn curtain_enable(&mut self, at: Instant) {
        let temporary = self.curtain.temporary;
        let message = if !self.curtain.up && !self.curtain_raise().await {
            CurtainMessage::CouldNotEnable
        } else if temporary {
            CurtainMessage::Temporary
        } else {
            self.keep_curtain_setting(true);
            CurtainMessage::Enabled
        };
        self.curtain.said = Some(message);
        self.say_curtain(message, at);
    }

    /// Make the screen black; true when it is.
    async fn curtain_raise(&mut self) -> bool {
        let Some(curtain) = self.curtain.curtain.clone() else { return false };
        if !curtain.raise().await {
            return false;
        }
        self.curtain.up = true;
        self.play_curtain_sound(true);
        true
    }

    async fn curtain_lower(&mut self) {
        let Some(curtain) = self.curtain.curtain.clone() else { return };
        curtain.lower().await;
        self.curtain.up = false;
        self.play_curtain_sound(false);
    }

    fn play_curtain_sound(&mut self, on: bool) {
        if self.cfg.screen_curtain.play_toggle_sounds {
            let mut sound = Presentation { fragments: vec![auri_rules::Fragment::Cue(Cue::ScreenCurtain(on))] };
            self.play_cues(&mut sound, None, None);
        }
    }

    /// The setting follows what a command or the warning did, and is kept.
    fn keep_curtain_setting(&mut self, enabled: bool) {
        self.cfg.screen_curtain.enabled = enabled;
        self.keep_setting("screen_curtain.enabled", auri_control::SettingValue::Bool(enabled));
    }

    /// Ask the interface for the warning. False when it cannot be shown.
    fn open_curtain_warning(&self) -> bool {
        self.windows && self.interface.as_ref().is_some_and(|open| open(WARNING))
    }

    fn curtain_words(&self, message: CurtainMessage) -> String {
        auri_i18n::curtain_text(self.cfg.language, message).to_string()
    }

    fn say_curtain(&mut self, message: CurtainMessage, at: Instant) {
        let text = self.curtain_words(message);
        self.say_result(&text, Some(at));
    }
}
