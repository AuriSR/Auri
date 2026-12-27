//! Keys pressed so fast that the application reports several of them as one
//! change: they are typed characters like any, said or not as the setting for
//! typing echo says, and not text that something else put in.
use crate::support::text as support;
use support::*;

fn echo(characters: bool, words: bool) -> Harness {
    start(CoreConfig { echo_characters: characters, echo_words: words, ..Default::default() })
}

impl Harness {
    /// `keys` keys go down one after another, and up; the application then reports `text` put in at `at` at once.
    async fn rolled(&self, keys: usize, at: usize, text: &str) {
        for _ in 0..keys {
            self.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
        }
        self.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
        self.put_in(at, text).await;
    }

    async fn put_in(&self, at: usize, text: &str) {
        let mut chars: Vec<char> = self.text(NAME).chars().collect();
        chars.splice(at..at, text.chars());
        let length = text.chars().count() as i32;
        self.provider.set_text(&node(NAME), &chars.iter().collect::<String>(), at as i32 + length);
        self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(NAME), start: at as i32, length, inserted: None }));
        self.event(EventKind::CaretMoved { node: node(NAME), offset: at as i32 + length }).await;
    }
}

#[tokio::test(start_paused = true)]
async fn with_echo_off_keys_pressed_at_once_say_nothing() {
    let h = echo(false, false);
    h.focus(NAME).await;
    let before = h.said().len();
    h.rolled(2, 12, "th").await;
    h.rolled(3, 14, "e a").await;
    h.rolled(5, 17, "nd so").await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
    // What the application adds to a key is no typed character: a completion.
    h.rolled(1, 22, "mething").await;
    assert_eq!(h.one_new(before), "mething");
}

#[tokio::test(start_paused = true)]
async fn each_of_the_keys_pressed_at_once_is_echoed_as_the_setting_says() {
    let h = echo(true, false);
    h.focus(NAME).await;
    let before = h.said().len();
    h.rolled(3, 12, " th").await;
    assert_eq!(h.one_new(before), "space, t, h");
    let h = echo(false, true);
    h.focus(NAME).await;
    let before = h.said().len();
    // Only a word that ended is said, however the keys came.
    h.rolled(4, 12, "s an").await;
    assert_eq!(h.one_new(before), "Lovelaces");
    h.rolled(2, 16, "d ").await;
    assert_eq!(h.one_new(before + 1), "and");
    let h = echo(true, true);
    h.focus(NAME).await;
    let before = h.said().len();
    h.rolled(3, 12, "s o").await;
    assert_eq!(h.one_new(before), "s, Lovelaces, space, o");
}

#[tokio::test(start_paused = true)]
async fn what_an_input_method_makes_of_several_keys_is_said_whole() {
    let h = echo(true, false);
    h.focus(NAME).await;
    let before = h.said().len();
    h.rolled(5, 12, "你好").await;
    assert_eq!(h.one_new(before), "你好");
}

#[tokio::test(start_paused = true)]
async fn a_character_typed_just_before_a_shortcut_or_enter_is_not_taken_for_pasted_text() {
    let h = echo(false, false);
    h.focus(NAME).await;
    let before = h.said().len();
    // The key and Control+S right after it, before the application reported the character.
    h.key(KeyCause::Typing);
    h.key(KeyCause::Shortcut);
    h.put_in(12, "s").await;
    h.key(KeyCause::Typing);
    h.key(KeyCause::Typing);
    h.key(KeyCause::Enter);
    h.put_in(13, "ok").await;
    // The line break of Enter in the same change.
    h.key(KeyCause::Typing);
    h.key(KeyCause::Enter);
    h.put_in(15, "o\n").await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
    // What a shortcut puts in with no key typed before it is said as ever.
    h.key(KeyCause::Paste);
    h.put_in(17, "it").await;
    assert_eq!(h.one_new(before), "it");
}

#[tokio::test(start_paused = true)]
async fn a_key_held_down_types_its_character_again_and_again() {
    let h = echo(false, false);
    h.focus(NAME).await;
    let before = h.said().len();
    // The keyboard repeating a key is not told as another key.
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
    h.put_in(12, "o").await;
    h.put_in(13, "oooo").await;
    h.put_in(17, "ooo").await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
}

/// The application takes `was` away at `at` as the space after it is typed, and puts `now` in its place.
async fn corrected(h: &Harness, at: usize, was: &str, now: &str) {
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
    let mut chars: Vec<char> = h.text(NAME).chars().collect();
    chars.drain(at..at + was.chars().count());
    h.provider.set_text(&node(NAME), &chars.iter().collect::<String>(), at as i32);
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NAME), start: at as i32, length: was.chars().count() as i32, removed: None }));
    h.put_in(at, now).await;
}

#[tokio::test(start_paused = true)]
async fn a_word_the_application_corrects_as_it_is_typed_is_not_said_with_echo_off() {
    let h = echo(false, false);
    h.focus(NAME).await;
    let before = h.said().len();
    // A word processor puts the word it corrected back with the space that was typed.
    corrected(&h, 4, "Lovelace", "lovelace ").await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
    // A key that takes a suggestion: more came than was taken away and typed.
    corrected(&h, 4, "lovelace ", "lovelace's machine").await;
    assert_eq!(h.one_new(before), "lovelace's machine");
}

#[tokio::test(start_paused = true)]
async fn of_a_corrected_word_what_was_typed_after_it_is_echoed() {
    let h = echo(true, false);
    h.focus(NAME).await;
    let before = h.said().len();
    corrected(&h, 4, "Lovelace", "lovelace ").await;
    assert_eq!(h.one_new(before), "space");
    let h = echo(false, true);
    h.focus(NAME).await;
    let before = h.said().len();
    corrected(&h, 4, "Lovelace", "Lovelance ").await;
    assert_eq!(h.one_new(before), "Lovelance", "the word as it stands now");
}

#[tokio::test(start_paused = true)]
async fn a_correction_shorter_or_longer_than_what_was_typed_keeps_the_key_that_made_it() {
    for (now, echoed, word) in [("Lovelac ", "space", "Lovelac"), ("Love'lace ", "space", "Love'lace"), ("Lovela, ", "comma, space", "Lovela")] {
        let keys = echoed.split(", ").count();
        for (characters, words) in [(false, false), (true, false), (false, true)] {
            let h = echo(characters, words);
            h.focus(NAME).await;
            let before = h.said().len();
            (1..keys).for_each(|_| h.key(KeyCause::Typing));
            corrected(&h, 4, "Lovelace", now).await;
            match (characters, words) {
                (true, _) => assert_eq!(h.one_new(before), echoed, "{now:?}"),
                (_, true) => assert_eq!(h.one_new(before), word, "{now:?}"),
                _ => assert_eq!(h.said().len(), before, "{now:?}: {:?}", &h.said()[before..]),
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn what_is_pasted_right_after_a_completion_is_said() {
    let h = echo(false, false);
    h.focus(NAME).await;
    let before = h.said().len();
    h.rolled(1, 12, "something").await;
    assert_eq!(h.one_new(before), "something");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = h.said().len();
    h.key(KeyCause::Paste);
    h.put_in(21, "x").await;
    assert_eq!(h.one_new(before), "x");
    // What is typed on while the application completes is typed all the same.
    h.key(KeyCause::Typing);
    h.key(KeyCause::Typing);
    h.key(KeyCause::Typing);
    let before = h.said().len();
    h.put_in(22, "another").await;
    h.put_in(29, "ab").await;
    assert_eq!(h.one_new(before), "another");
}
