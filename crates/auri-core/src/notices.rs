//! Things that happen away from the focus and are worth a word: an alert or
//! a notification that comes on screen, and the progress of a progress bar.
//! The notifications said are kept (`notification_history`).
//!
//! The behavior follows NVDA and Orca. Alerts are said for the application
//! the user is in, at once, unless focus is already inside them;
//! notifications are said whichever application shows them, without cutting
//! off speech. Progress is said when the percentage changed and ten seconds
//! have passed, and when it reaches the end.

use super::*;
use auri_rules::Fragment;

/// Progress below the end is said at most this often (Orca's default interval).
const PROGRESS_INTERVAL: Duration = Duration::from_secs(10);
/// The tone of an empty progress bar (NVDA's `beepMinHZ`); it doubles every 25 percent.
const PROGRESS_LOWEST_HZ: f64 = 110.0;
/// How long the tone of a progress bar lasts, as NVDA's.
const PROGRESS_BEEP_MS: u32 = 40;
/// The same alert or notification reported again within this time is one appearance.
const SAME_APPEARANCE: Duration = Duration::from_secs(1);
/// Longest content of an alert or notification that is said, in characters.
const MAX_NOTICE: usize = 1000;
/// How long an alert that is a window of its own is given to take the focus.
const ALERT_FOCUS_GRACE: Duration = Duration::from_millis(600);
/// Progress announcements replace one another while they wait.
pub const PROGRESS_GROUP: Group = 5;

impl<P: Provider> Core<P> {
    /// `waited`: an alert that is a window of its own was given time to
    /// take the focus and did not.
    pub(super) async fn on_appeared(&mut self, node: NodeId, arrival: Instant, waited: bool) {
        if self.last_appeared.as_ref().is_some_and(|(n, at)| *n == node && at.elapsed() < SAME_APPEARANCE) {
            return;
        }
        // Focus inside it: the focus announcement says it as context.
        if self.tracker.chain.contains(&node) {
            return;
        }
        let Ok(subject) = self.provider.snapshot(&node).await else { return };
        if subject.role() == Role::Menu {
            return self.menu_appeared(node, arrival).await;
        }
        // An alert that is a window of its own (a message box) takes the
        // focus: it is said, with what it asks, when focus arrives in it.
        // One that is shown without the focus is said all the same, a
        // moment later.
        if subject.role() == Role::Alert && subject.top_level && !waited {
            self.pending_alert = Some((node, arrival, Tick::now() + ALERT_FOCUS_GRACE));
            return;
        }
        let in_this_application = self.tracker.focus.as_ref().is_some_and(|f| f.app == node.app);
        let priority = match subject.role() {
            Role::Alert if in_this_application => Priority::Interrupt,
            Role::Notification => Priority::Normal,
            Role::Tooltip if in_this_application => Priority::Normal,
            _ => return,
        };
        let content: String = self.provider.content_text(&node).await.unwrap_or_default().trim().chars().take(MAX_NOTICE).collect();
        let name = subject.name.trim();
        let mut fragments = Vec::new();
        if !name.is_empty() {
            fragments.push(Fragment::Name(name.to_string()));
        }
        fragments.push(Fragment::Role(subject.role()));
        let shown = if !content.is_empty() && content != name {
            content.clone()
        } else {
            subject.description.trim().chars().take(MAX_NOTICE).collect()
        };
        // LibreOffice's Find bar has a place for what it finds, a notification with nothing in it.
        if name.is_empty() && shown.is_empty() && subject.role() != Role::Alert {
            return self.skip("notification with nothing in it", Some(node));
        }
        if !shown.is_empty() {
            fragments.push(Fragment::Description(shown.clone()));
        }
        // What was said of it, but the word "notification", is kept.
        if subject.role() == Role::Notification {
            self.keep_notification(&if shown.contains(name) { shown } else { format!("{name} {shown}") });
        }
        // A live region with the alert role that just said the same words as a change.
        let said_already = self.last_announcement.as_ref().is_some_and(|(app, said, at)| {
            *app == node.app
                && !said.is_empty()
                && (content.contains(said.as_str()) || name.contains(said.as_str()))
                && at.elapsed() < SAME_APPEARANCE
        });
        if said_already {
            return self.skip("alert said by its live region", Some(node));
        }
        self.last_alert = Some((node.app.clone(), format!("{name} {content}"), Tick::now()));
        self.last_appeared = Some((node.clone(), Tick::now()));
        self.addons_announced(&format!("{name} {content}"), if subject.role() == Role::Notification { "notification" } else { "alert" });
        self.say(Presentation { fragments }, Some(node), Some(arrival), None, priority, false);
    }

    /// A popup of the program that shows the desktop's notifications (Orca's
    /// notification-daemon script): "notification" and the words of its
    /// labels, said whichever application has the focus, without cutting
    /// off speech, and kept.
    pub(super) async fn on_notified(&mut self, node: NodeId, arrival: Instant) {
        if self.last_appeared.as_ref().is_some_and(|(n, at)| *n == node && at.elapsed() < SAME_APPEARANCE) {
            return;
        }
        // Its labels lie as deep in it as those of a dialog.
        let mut content = self.provider.dialog_text(&node).await.unwrap_or_default();
        if content.trim().is_empty() {
            content = self.provider.content_text(&node).await.unwrap_or_default();
        }
        let content: String = content.trim().chars().take(MAX_NOTICE).collect();
        if content.is_empty() {
            return self.unread(Some(node));
        }
        self.keep_notification(&content);
        self.last_appeared = Some((node.clone(), Tick::now()));
        self.addons_announced(&content, "notification");
        let fragments = vec![Fragment::Role(Role::Notification), Fragment::Description(content)];
        self.say(Presentation { fragments }, Some(node), Some(arrival), None, Priority::Normal, false);
    }

    /// A bar a program draws in a terminal went on: said and beeped as the
    /// progress bar of a window is.
    pub(super) fn terminal_progress(&mut self, node: &NodeId, name: &str, percent: f64) {
        let output = self.cfg.progress_bars;
        let percent = percent.round().clamp(0.0, 100.0) as i64;
        // Every bar a program draws is in the one terminal: which it is, its name says.
        let bar = NodeId { path: format!("{}#{}", node.path, name.trim()).into(), ..node.clone() };
        if output.beeps() && self.last_progress_beep.as_ref().is_none_or(|(n, p)| *n != bar || *p != percent) {
            self.last_progress_beep = Some((bar.clone(), percent));
            let tone = Cue::beep(PROGRESS_LOWEST_HZ * 2f64.powf(percent as f64 / 25.0), PROGRESS_BEEP_MS);
            let mut beep = Presentation { fragments: vec![Fragment::Cue(tone)] };
            self.play_cues(&mut beep, Some(node), None);
        }
        if !output.speaks() {
            return;
        }
        // A bar of the same name that begins anew is another one.
        let same_bar = self.last_progress.as_ref().is_some_and(|(n, last, _)| *n == bar && percent >= *last);
        if let Some((_, last, at)) = self.last_progress.as_ref().filter(|_| same_bar) {
            if *last == percent || (percent != 100 && at.elapsed() < PROGRESS_INTERVAL) {
                return;
            }
        }
        self.last_progress = Some((bar, percent, Tick::now()));
        let mut fragments = Vec::new();
        if !same_bar && !name.trim().is_empty() {
            fragments.push(Fragment::Name(name.trim().to_string()));
        }
        fragments.push(Fragment::Message(self.msg(Message::Percent { value: percent })));
        let keep = self.last_said.take();
        self.say(Presentation { fragments }, Some(node.clone()), None, Some(PROGRESS_GROUP), Priority::Normal, false);
        self.last_said = keep;
    }

    /// A progress bar moved on: as NVDA's progress bar output says, a tone
    /// that rises with it at each percent (NVDA's `beepMinHZ` 110 Hz,
    /// doubling every 25 percent, 40 ms), and its percent said every ten
    /// seconds and when it is done.
    pub(super) async fn on_progress(&mut self, node: NodeId, arrival: Instant) {
        let output = self.cfg.progress_bars;
        // The focused bar is said by the change of the focused object, which beeps it through here.
        let focused = self.tracker.focus.as_ref() == Some(&node);
        if !output.beeps() && (focused || !output.speaks()) {
            return;
        }
        let same_bar = self.last_progress.as_ref().is_some_and(|(n, ..)| *n == node);
        let Ok(subject) = self.provider.snapshot(&node).await else { return };
        let Some(value) = subject.value.as_ref().filter(|_| subject.role() == Role::ProgressBar) else { return };
        let span = value.maximum - value.minimum;
        if span <= 0.0 || !value.current.is_finite() {
            return;
        }
        let percent = (((value.current - value.minimum) / span) * 100.0).round().clamp(0.0, 100.0) as i64;
        let beeped = self.last_progress_beep.as_ref().filter(|(n, _)| *n == node).map(|(_, p)| *p);
        if output.beeps() && beeped != Some(percent) {
            self.last_progress_beep = Some((node.clone(), percent));
            let tone = Cue::beep(PROGRESS_LOWEST_HZ * 2f64.powf(percent as f64 / 25.0), PROGRESS_BEEP_MS);
            let mut beep = Presentation { fragments: vec![Fragment::Cue(tone)] };
            self.play_cues(&mut beep, Some(&node), Some(arrival));
        }
        if focused || !output.speaks() {
            return;
        }
        if let Some((_, last, at)) = self.last_progress.as_ref().filter(|_| same_bar) {
            if *last == percent || (percent != 100 && at.elapsed() < PROGRESS_INTERVAL) {
                return;
            }
        }
        self.last_progress = Some((node.clone(), percent, Tick::now()));
        let mut fragments = Vec::new();
        let name = subject.name.trim();
        if !same_bar && !name.is_empty() {
            fragments.push(Fragment::Name(name.to_string()));
        }
        fragments.push(Fragment::Message(self.msg(Message::Percent { value: percent })));
        let keep = self.last_said.take();
        self.say(Presentation { fragments }, Some(node), Some(arrival), Some(PROGRESS_GROUP), Priority::Normal, false);
        self.last_said = keep;
    }
}
