//! A login screen as GNOME Shell draws one, on a bus of the test's own: a
//! password that is shown has the role and the characters of any text.
//! Without `dbus-daemon` each test says so and passes.

use super::desktop_tests::{Desktop, Object};
use super::*;
use crate::calls::Caller;
use auri_ax::{ChangedText, Provider, TextUnit};
use std::sync::atomic::{AtomicUsize, Ordering};

const LABEL: u32 = 29;
const PASSWORD: u32 = 40;
const TEXT: u32 = 61;

/// The text of an object, and how often it was asked for.
struct Said(&'static str, Arc<AtomicUsize>);

#[zbus::interface(name = "org.a11y.atspi.Text")]
impl Said {
    #[zbus(property)]
    fn caret_offset(&self) -> i32 {
        2
    }
    #[zbus(property)]
    fn character_count(&self) -> i32 {
        self.0.chars().count() as i32
    }
    fn get_n_selections(&self) -> i32 {
        0
    }
    fn get_string_at_offset(&self, _offset: i32, _granularity: u32) -> (String, i32, i32) {
        self.1.fetch_add(1, Ordering::Relaxed);
        (self.0.into(), 0, self.character_count())
    }
    fn get_text_at_offset(&self, _offset: i32, _boundary: u32) -> (String, i32, i32) {
        self.get_string_at_offset(0, 0)
    }
    fn get_text(&self, _start: i32, _end: i32) -> String {
        self.get_string_at_offset(0, 0).0
    }
}

/// The login screen, Auri's side of it with fields hidden or not, and how often a text was asked for.
async fn login_screen(hide: bool) -> Option<(Desktop, Arc<AtspiProvider>, Arc<AtomicUsize>)> {
    let objects = [("/shown", Object::of_role(TEXT)), ("/hidden", Object::of_role(PASSWORD)), ("/message", Object::of_role(LABEL))];
    let d = Desktop::start("gnome-shell", "clutter", &objects).await?;
    let asked = Arc::new(AtomicUsize::new(0));
    for (path, text) in [("/shown", "secret"), ("/hidden", "••••••"), ("/message", "Sorry")] {
        d.application.object_server().at(path, Said(text, asked.clone())).await.unwrap();
    }
    let caller = Caller::new(d.daemon.connect().await, Duration::from_secs(5), Duration::from_secs(5)).hiding_fields(hide);
    let provider = AtspiProvider::new(caller, 5000);
    Some((d, provider, asked))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_stands_in_a_field_is_not_asked_for_where_every_field_is_hidden() {
    let Some((d, provider, asked)) = login_screen(true).await else { return };
    for field in ["/shown", "/hidden"] {
        let node = d.node(field);
        assert_eq!(provider.snapshot(&node).await.unwrap().protection, Protection::Protected, "{field}");
        assert_eq!(provider.text_range(&node, 0, 6).await, Err(AxError::NotSupported));
        assert_eq!(provider.text_unit(&node, 0, TextUnit::Line).await, Err(AxError::NotSupported));
        // How long it is and where the caret is say nothing of what it holds.
        let state = provider.text_state(&node).await.unwrap();
        assert_eq!((state.caret, state.length), (2, 6));
    }
    assert_eq!(asked.load(Ordering::Relaxed), 0);
    // What an edit put in is told by the application unasked.
    assert_eq!(provider.caller.told(ChangedText::new("s", 1)).map(|t| t.text().to_string()), None);
    // What is no field is read.
    let message = d.node("/message");
    assert_eq!(provider.text_range(&message, 0, 5).await.unwrap(), "Sorry");
    assert_eq!(provider.snapshot(&message).await.unwrap().protection, Protection::None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn elsewhere_a_text_is_read_as_before() {
    let Some((d, provider, _)) = login_screen(false).await else { return };
    let node = d.node("/shown");
    assert_ne!(provider.snapshot(&node).await.unwrap().protection, Protection::Protected);
    assert_eq!(provider.text_range(&node, 0, 6).await.unwrap(), "secret");
    assert_eq!(provider.caller.told(ChangedText::new("s", 1)).map(|t| t.text().to_string()).as_deref(), Some("s"));
}
