//! The tests of the windows of updates, with a stand-in for the `auri` program that writes down what it is asked and
//! answers as it does.

use super::*;
use crate::link::Job;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

type Act = fn(&Steps);

struct Stand {
    dir: PathBuf,
    steps: Steps,
    asked: Receiver<Job>,
}

impl Stand {
    /// `found`: what the program says a check found.
    fn new(name: &str, found: &UpdateStatus) -> Stand {
        let dir = std::env::temp_dir().join(format!("auri-ui-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // `wait` holds every step up until it is removed, `wait-STEP` that one.
        let script = "#!/bin/sh\ncd \"${0%/*}\"\necho \"$*\" >> asked\nwhile [ -e wait ] || [ -e wait-$2 ]; do sleep 0.02; done\ncase $2 in\ncheck | status) cat found ;;\ndownload) echo 0; echo 40; echo 100 ;;\ninstall) echo 9.9.9 ;;\nesac\necho 'auri: no such luck' >&2\nexit \"$(cat \"$2.fails\" 2>/dev/null || echo 0)\"\n";
        std::fs::write(dir.join("auri"), script).unwrap();
        std::fs::set_permissions(dir.join("auri"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let (ctx, asked) = crate::testing::interface();
        let stand = Stand { steps: Steps::new(&ctx, dir.join("auri")), dir, asked };
        stand.finds(found);
        stand
    }

    fn finds(&self, found: &UpdateStatus) {
        std::fs::write(self.dir.join("found"), format!("{}\n", serde_json::to_string(found).unwrap())).unwrap();
    }

    fn fails(&self, step: &str, status: u8) {
        std::fs::write(self.dir.join(format!("{step}.fails")), status.to_string()).unwrap();
    }

    fn asked(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("asked")).unwrap_or_default().lines().map(String::from).collect()
    }

    /// Run the main loop until `there` gives something.
    fn until<T>(&self, what: &str, there: impl Fn() -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            glib::MainContext::default().iteration(false);
            if let Some(found) = there() {
                return found;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("{what} did not come");
    }

    /// The message or question that comes: its text, and its buttons with the one that has the keyboard in brackets.
    fn question(&self) -> (gtk::Window, String, Vec<String>) {
        let shown = self.until("a question", || {
            dialogs::pending().filter(|_| at_work(&self.steps.ctx).is_none_or(|w| w.title().is_some_and(|t| t == "Updating Auri")))
        });
        let focus = gtk::prelude::GtkWindowExt::focus(&shown);
        let all: Vec<gtk::Widget> = crate::testing::everything_in(&shown).iter().filter_map(|(_, w)| w.upgrade()).collect();
        let text = all.iter().find_map(|w| w.downcast_ref::<gtk::Label>()).unwrap().label().to_string();
        let buttons = all.iter().filter(|w| w.is::<gtk::Button>()).map(|w| {
            let label = w.downcast_ref::<gtk::Button>().unwrap().label().unwrap().to_string();
            if focus.as_ref() == Some(w) {
                format!("[{label}]")
            } else {
                label
            }
        });
        (shown.clone(), text, buttons.collect())
    }

    /// Answer it with the button `label`.
    fn answer(&self, window: &gtk::Window, label: &str) {
        let button = crate::testing::everything_in(window)
            .iter()
            .filter_map(|(_, w)| w.upgrade()?.downcast::<gtk::Button>().ok())
            .find(|b| b.label().is_some_and(|l| l == label));
        button.unwrap_or_else(|| panic!("no button {label}")).emit_clicked();
    }

    /// Auri is asked whether Remote Access controls this computer, and says so.
    fn controlled(&self, mode: Option<RemoteMode>) {
        let job = self.until("a question to Auri", || self.asked.try_recv().ok());
        assert_eq!(job.method(), "remote.describe");
        job.answer(Ok(serde_json::to_value(RemoteDescription { connected: mode.is_some(), mode, ..Default::default() }).unwrap()));
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        for window in self.steps.ctx.app.windows() {
            window.destroy();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn found(version: Option<&str>, pending: Option<&str>) -> UpdateStatus {
    UpdateStatus { version: version.map(Into::into), pending: pending.map(Into::into), tell: true, ..UpdateStatus::default() }
}

#[test]
fn an_update_goes_from_the_check_to_the_new_auri_as_nvdas() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("whole", &found(Some("9.9.9"), None));
        stand.steps.check();
        assert_eq!(at_work(&stand.steps.ctx).and_then(|w| w.title()).as_deref(), Some("Checking for Update"));
        let (window, text, buttons) = stand.question();
        assert_eq!((text.as_str(), buttons), ("Auri version 9.9.9 is available.", vec!["[Download update]".into(), "Close".into()]));
        stand.finds(&found(Some("9.9.9"), Some("9.9.9")));
        stand.answer(&window, "Download update");
        let (window, text, buttons) = stand.question();
        assert_eq!((text.as_str(), buttons), ("Auri version 9.9.9 is ready to be applied.", vec!["[Update now]".into(), "Postpone update".into()]));
        stand.answer(&window, "Update now");
        stand.controlled(None);
        let job = stand.until("a question to Auri", || stand.asked.try_recv().ok());
        assert_eq!(job.method(), "interface.restart");
        assert_eq!(at_work(&stand.steps.ctx).and_then(|w| w.title()).as_deref(), Some("Updating Auri"), "until the new one is there");
        assert_eq!(stand.asked(), ["update check --json", "update download --progress", "update status", "update install --unattended"]);
        // An Auri that cannot start the new one says what is to be done.
        job.answer(Err(crate::link::Failure::Refused("no".into())));
        assert!(stand.question().1.starts_with("Auri 9.9.9 is installed, but could not be started"));
    });
}

#[test]
fn an_automatic_check_offers_to_remind_and_to_be_quiet_about_the_version() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("automatic", &found(Some("9.9.9"), None));
        stand.steps.tell_of(found(Some("9.9.9"), None), true);
        let (window, _, buttons) = stand.question();
        assert_eq!(buttons, ["Download update", "[Remind me later]", "Close"]);
        // The next check finds the question unanswered: it is that one still.
        super::found(&stand.steps.ctx);
        assert_eq!(stand.steps.ctx.app.windows().iter().filter(|w| w.is_visible()).count(), 1);
        stand.answer(&window, "Close");
        assert!(dialogs::pending().is_none() && !window.is_visible());
        stand.until("the program", || (stand.asked() == ["update dismiss"]).then_some(()));
        stand.steps.tell_of(found(Some("9.9.9"), None), true);
        stand.answer(&stand.question().0, "Remind me later");
        assert!(dialogs::pending().is_none());
        stand.until("the program", || (stand.asked() == ["update dismiss", "update remind"]).then_some(()));
        // One that was downloaded before is offered as it is, or anew.
        stand.steps.tell_of(found(Some("9.9.9"), Some("9.9.9")), true);
        let (window, text, buttons) = stand.question();
        assert_eq!(text, "Auri version 9.9.9 has been downloaded and is ready to be applied.");
        assert_eq!(buttons, ["[Update to Auri 9.9.9]", "Re-download update", "Close"]);
        stand.answer(&window, "Close");
        // Installed meanwhile: only a user who asked is told that there is nothing.
        stand.steps.tell_of(found(None, None), true);
        assert!(dialogs::pending().is_none());
        stand.steps.tell_of(found(None, None), false);
        let (window, text, _) = stand.question();
        assert_eq!(text, "No update available.");
        stand.answer(&window, "Close");
        // A release this Auri cannot take is told of all the same.
        stand.steps.tell_of(UpdateStatus { by_hand: true, ..found(Some("9.9.9"), None) }, false);
        assert!(stand.question().1.starts_with("Auri version 9.9.9 is available, but its release has no file"));
    });
}

#[test]
fn what_is_new_can_be_read_before_the_update_is_downloaded_or_installed() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("changes", &found(Some("9.9.9"), None));
        for (pending, automatic) in [(None, true), (None, false), (Some("9.9.9"), false)] {
            stand.steps.tell_of(UpdateStatus { changes: "Faster.\nBetter.".into(), ..found(Some("9.9.9"), pending) }, automatic);
            let (window, _, buttons) = stand.question();
            let view = gtk::prelude::GtkWindowExt::focus(&window).and_downcast::<gtk::TextView>().expect("the keyboard is in the text");
            let text = view.buffer();
            assert_eq!(text.text(&text.start_iter(), &text.end_iter(), false), "Faster.\nBetter.");
            assert_eq!((text.cursor_position(), view.is_editable(), view.accepts_tab()), (0, false, false));
            assert!(buttons.iter().all(|b| !b.starts_with('[')), "{buttons:?}");
            stand.answer(&window, "Close");
        }
    });
}

#[test]
fn what_goes_wrong_is_said() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("wrong", &found(Some("9.9.9"), Some("9.9.9")));
        let steps: [(&str, Act, &str); 2] =
            [("check", Steps::check, "Error checking for update"), ("download", Steps::download, "Error downloading update")];
        for (step, act, said) in steps {
            for (status, why) in [(UPDATE_NO_NETWORK, "internet connection"), (1, ": no such luck")] {
                stand.fails(step, status);
                act(&stand.steps);
                let (window, text, _) = stand.question();
                assert!(text.starts_with(said) && text.contains(why), "{text}");
                stand.answer(&window, "OK");
            }
        }
        let command = format!("{}/auri update install", stand.dir.display());
        for (status, said) in
            [(UPDATE_REFUSED, "password was not given"), (UPDATE_NOBODY_ASKS, &command), (1, "could not be installed: no such luck")]
        {
            stand.fails("install", status);
            stand.steps.install();
            stand.controlled(Some(RemoteMode::Leader));
            let (window, text, _) = stand.question();
            assert!(text.contains(said), "{text}");
            stand.answer(&window, "OK");
            stand.until("the end of the step", || at_work(&stand.steps.ctx).is_none().then_some(()));
        }
    });
}

#[test]
fn the_window_of_a_download_stays_until_the_question_after_it_is_there() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("stays", &found(Some("9.9.9"), Some("9.9.9")));
        // What was downloaded is asked for once the download has ended, which takes a moment.
        std::fs::write(stand.dir.join("wait-status"), "").unwrap();
        stand.steps.download();
        stand.until("the end of the download", || (stand.asked().len() == 2).then_some(()));
        for _ in 0..50 {
            glib::MainContext::default().iteration(false);
        }
        assert!(at_work(&stand.steps.ctx).is_some(), "or the application behind it gets the focus, and is said");
        std::fs::remove_file(stand.dir.join("wait-status")).unwrap();
        assert!(stand.question().1.ends_with("is ready to be applied."));
    });
}

#[test]
fn a_canceled_download_ends_and_nothing_comes_after() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("cancel", &found(Some("9.9.9"), None));
        std::fs::write(stand.dir.join("wait"), "").unwrap();
        stand.steps.download();
        let window = at_work(&stand.steps.ctx).expect("the download shows how far it is");
        stand.until("the program", || (!stand.asked().is_empty()).then_some(()));
        stand.answer(&window, "Cancel");
        std::fs::remove_file(stand.dir.join("wait")).unwrap();
        let end = Instant::now() + Duration::from_millis(300);
        while Instant::now() < end {
            glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(dialogs::pending().is_none() && at_work(&stand.steps.ctx).is_none());
        assert_eq!(stand.asked(), ["update download --progress"]);
    });
}

#[test]
fn a_computer_that_is_controlled_is_updated_only_after_a_warning() {
    crate::testing::with_toolkit(|| {
        let stand = Stand::new("remote", &found(Some("9.9.9"), Some("9.9.9")));
        for (answer, asked) in [("No", vec![]), ("Yes", vec!["update install --unattended"])] {
            stand.steps.install();
            stand.controlled(Some(RemoteMode::Follower));
            let (window, text, buttons) = stand.question();
            assert!(text.starts_with("Updating Auri when connected to Remote Access"), "{text}");
            assert_eq!(buttons, ["Yes", "[No]"]);
            stand.answer(&window, answer);
            if !asked.is_empty() {
                stand.until("the program", || (!stand.asked().is_empty()).then_some(()));
            }
            assert_eq!(stand.asked(), asked);
        }
    });
}
