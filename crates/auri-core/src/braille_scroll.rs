//! The display scrolls by itself, for reading on without a key: a window at
//! a time, each for as long as its cells take at the rate that is set. It
//! ends at the end of the text, and when the user or the focus goes
//! somewhere else; while a message is shown it waits.

use super::super::*;
use auri_control::{SettingValue, AUTO_SCROLL_RATES};

/// How long after a key of the display the desktop is kept awake: a window of
/// it is read in less, and the desktop's own time begins only then.
const AWAKE_AFTER_KEY: Duration = Duration::from_secs(60);

impl<P: Provider> Core<P> {
    /// How long a window is shown.
    fn braille_window_time(&self) -> Duration {
        let rate = self.cfg.braille.auto_scroll_rate.clamp(*AUTO_SCROLL_RATES.start(), *AUTO_SCROLL_RATES.end());
        Duration::from_secs_f64(self.braille.size.max(1) as f64 / f64::from(rate))
    }

    /// The time of the window shown begins again, when the display scrolls by itself.
    pub(super) fn braille_scroll_anew(&mut self) {
        if self.braille.scrolls_at.is_some() {
            self.braille.scrolls_at = Some(Tick::now() + self.braille_window_time());
        }
    }

    /// The display does not scroll by itself any more.
    pub(in crate::core) fn braille_scroll_ends(&mut self) {
        self.braille.scrolls_at = None;
    }

    /// The display is being read, by itself or with its keys, which the
    /// desktop knows nothing of: it is not to be taken for idle meanwhile.
    pub(in crate::core) fn braille_is_read(&self) -> bool {
        self.braille.scrolls_at.is_some() || self.braille.awake_until.is_some_and(|until| Tick::now() < until)
    }

    /// A key of the display was pressed.
    pub(super) fn braille_keeps_awake(&mut self) {
        self.braille.awake_until = self.cfg.keep_display_on.then(|| Tick::now() + AWAKE_AFTER_KEY);
    }

    /// When the message shown goes, or else the next window comes.
    pub(in crate::core) fn braille_deadline(&self) -> Option<Tick> {
        let shown = match &self.braille.flash {
            Some(flash) => flash.until,
            None => self.braille.scrolls_at,
        };
        shown.into_iter().chain(self.braille.awake_until).min()
    }

    /// The message's time is up, or that of the window.
    pub(in crate::core) async fn braille_timer(&mut self) {
        let now = Tick::now();
        self.braille.awake_until.take_if(|until| *until <= now);
        match &self.braille.flash {
            Some(flash) if flash.until.is_some_and(|until| until <= now) => {
                self.braille_dismiss();
                self.braille_show();
            }
            Some(_) => {}
            None if self.braille.scrolls_at.is_some_and(|at| at <= now) => {
                self.braille.scrolls_at = Some(now + self.braille_window_time());
                if !self.braille_pan(true).await {
                    self.braille_scroll_ends();
                }
            }
            None => {}
        }
    }

    /// The commands of automatic scrolling; false for another command.
    pub(in crate::core) fn braille_scroll_command(&mut self, id: &str, at: Instant) -> bool {
        let rate = self.cfg.braille.auto_scroll_rate;
        let rate = match id {
            "braille.auto-scroll" => {
                let on = self.braille.scrolls_at.is_none() && self.braille.size > 0;
                self.braille.scrolls_at = on.then(|| Tick::now() + self.braille_window_time());
                self.say_result(&self.msg(Message::AutomaticScrolling { on }), Some(at));
                return true;
            }
            "braille.auto-scroll-faster" => rate.saturating_add(1),
            "braille.auto-scroll-slower" => rate.saturating_sub(1),
            _ => return false,
        };
        let rate = rate.clamp(*AUTO_SCROLL_RATES.start(), *AUTO_SCROLL_RATES.end());
        self.cfg.braille.auto_scroll_rate = rate;
        self.braille_scroll_anew();
        self.say_result(&self.msg(Message::ScrollRate { cells: rate }), Some(at));
        self.keep_setting("braille.auto_scroll_rate", SettingValue::Integer(i64::from(rate)));
        true
    }
}
