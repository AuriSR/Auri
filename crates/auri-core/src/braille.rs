//! Braille, as NVDA presents it.
//!
//! The display shows the focus with the containers it is in, each a region
//! of the braille buffer ("Notes wnd Name edt "), and the line of text the
//! caret is on; in browse mode the line the reading is on; tethered to the
//! review, the line of the Auri Cursor. Auri's messages are shown over it
//! for a few seconds (`braille_message.rs`). The display keys pan the
//! window, move by line, and route the cursor (`braille_keys.rs`); the
//! window may move on by itself (`braille_scroll.rs`). In another mode the
//! display shows what Auri says and follows no cursor.
//!
//! What should be shown is worked out after everything the state owner
//! handles, and compared with what is: only a change is translated and
//! written. Without a display nothing is worked out at all.

use super::*;
use auri_braille::{Buffer, DisplayNews, Frame, Options, Out, Translator, Wrap};
use auri_control::{BrailleTether, FocusContext, TextWrap};
use auri_rules::{braille_context, ContextPolicy};

#[path = "braille_document.rs"]
mod document;
#[path = "braille_formats.rs"]
mod formats;
#[path = "braille_input.rs"]
mod input;
#[path = "braille_keys.rs"]
mod keys;
#[path = "braille_lines.rs"]
mod lines;
#[path = "braille_message.rs"]
mod message;
#[path = "braille_remote.rs"]
mod remote;
#[path = "braille_scroll.rs"]
mod scroll;
#[path = "braille_select.rs"]
mod select;
pub(in crate::core) use select::format_if_any;
#[path = "braille_switch.rs"]
mod switch;

use doc::containers::braille::Fields;
pub(super) use lines::Line;
use message::{Flash, Speech};

/// What a region of the buffer is to Auri: what its routing keys do.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tag {
    /// A container of the focus.
    Context,
    /// The object shown: a routing key over it activates it.
    Object(NodeId),
    /// The line of text: a routing key moves the cursor there.
    Line,
    /// A message.
    Message,
}

/// The display, and what it shows.
pub(super) struct Braille {
    out: Option<mpsc::UnboundedSender<Out>>,
    pub(super) news: Option<mpsc::UnboundedReceiver<DisplayNews>>,
    /// The cells of the display; none when there is no display.
    size: usize,
    /// The cells of one of its rows: its size when it has one row (NVDA's numCols).
    columns: usize,
    /// The display here: its cells in a row, and its rows.
    display: Option<(usize, usize)>,
    /// Controlled by Remote Access: the cells of the smallest display of those controlling.
    remote_size: Option<usize>,
    /// Controlling another computer: its braille is shown here, as it last sent it.
    receiving: bool,
    remote_cells: Option<Vec<u8>>,
    translator: Option<Translator>,
    table: String,
    main: Buffer<Tag>,
    flash: Option<Flash>,
    /// The containers of the focus, outermost first, and whether each is held at the left of the display.
    context: Vec<(String, bool)>,
    /// The containers of the focus last shown, for telling which are new.
    chain: Vec<NodeId>,
    /// What the dialog the focus is in says, said as the focus came into it.
    dialog: Option<(NodeId, String)>,
    /// What the buffer was last brought to the start of the window for.
    shown_for: Option<(bool, Option<NodeId>)>,
    /// The line shown, for the display keys.
    line: Option<Line>,
    /// The paragraph shown of the focus, until its text changes.
    paragraph: Option<(NodeId, i32, auri_ax::TextSpan)>,
    /// The piece of a document shown, and the containers that start and end with it.
    fields: Option<(Arc<doc::Loaded>, Fields)>,
    /// How the line of the focus, and the piece of a document, shown is formatted.
    looks: Option<formats::LineLooks>,
    piece_looks: Option<(Arc<doc::Loaded>, formats::Looks)>,
    /// Where a selection by keys of the display starts.
    selects_from: Option<select::Spot>,
    /// The object the Auri Cursor reviews, as it was read; not again until it changes or a command runs.
    object: Option<(NodeId, Option<Snapshot>)>,
    /// What was said since the last key, for the mode that shows it.
    speech: Speech,
    /// The display scrolls by itself: when the next window comes.
    scrolls_at: Option<Tick>,
    /// Until when the desktop is kept awake for a key of the display.
    awake_until: Option<Tick>,
    /// The Auri Cursor moved last (tethered automatically).
    review_last: bool,
    /// The keys pressed so far.
    keys: u64,
    sent: Option<Frame>,
    /// A command runs: what it says, held until it is known whether it showed something else.
    command: Option<Option<String>>,
    /// Typing on the display's braille keyboard, once it was typed on.
    input: Option<auri_braille::Input>,
    /// When braille input last typed text, and whether its characters are said.
    typed: Option<(Instant, bool)>,
    presses: keys::Presses,
}

/// What the display may show, before a command: what it moved is shown, and what it said is no message then.
pub(super) struct Before {
    review: review::Place,
    browse: Option<(usize, usize)>,
    subject: Option<NodeId>,
    caret: Option<i32>,
}

/// Commands that read where a cursor is, which the display shows already
/// (NVDA speaks them, and shows no message).
fn reads_at_a_cursor(id: &str) -> bool {
    // A recognition result's keys read where its caret is, which the display shows.
    id.starts_with("result.")
        // Those of a formula too: the part the user is on is marked there.
        || (id.starts_with("math.") && !matches!(id, "math.interact" | "math.copy"))
        || matches!(
        id,
        "read.line" | "read.say-all" | "read.focus" | "review.current-line" | "review.current-word" | "review.current-character" | "review.say-all"
    )
}

impl Default for Braille {
    fn default() -> Braille {
        Braille {
            out: None,
            news: None,
            size: 0,
            columns: 0,
            display: None,
            remote_size: None,
            receiving: false,
            remote_cells: None,
            translator: None,
            table: String::new(),
            main: Buffer::new(0, Options::default()),
            flash: None,
            context: Vec::new(),
            chain: Vec::new(),
            dialog: None,
            shown_for: None,
            line: None,
            paragraph: None,
            fields: None,
            looks: None,
            piece_looks: None,
            selects_from: None,
            object: None,
            speech: Speech::default(),
            scrolls_at: None,
            awake_until: None,
            review_last: false,
            keys: 0,
            sent: None,
            command: None,
            input: None,
            typed: None,
            presses: keys::Presses::default(),
        }
    }
}

/// How the buffer works, from the settings.
fn options(s: &auri_control::BrailleSettings) -> Options {
    Options {
        expand_at_cursor: s.expand_at_cursor,
        show_selection: s.show_selection,
        normalize: s.unicode_normalization,
        wrap: match s.text_wrap {
            TextWrap::Off => Wrap::Off,
            TextWrap::Mark => Wrap::Mark,
            TextWrap::Word => Wrap::Word,
            TextWrap::Syllable => Wrap::Syllable,
        },
        hold_changed_context: s.focus_context == FocusContext::Changed,
        fill_on_focus: s.focus_context != FocusContext::Scroll,
    }
}

pub(super) async fn next_news(news: &mut Option<mpsc::UnboundedReceiver<DisplayNews>>) -> DisplayNews {
    match news {
        Some(rx) => match rx.recv().await {
            Some(n) => n,
            None => {
                *news = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

impl<P: Provider> Core<P> {
    /// How many cells the braille display has; 0 without one.
    pub(super) fn braille_cells(&self) -> usize {
        self.braille.size
    }

    /// Show braille on the display the task behind `out` keeps, which tells of it through `news`.
    pub fn with_braille(mut self, out: mpsc::UnboundedSender<Out>, news: mpsc::UnboundedReceiver<DisplayNews>) -> Self {
        let _ = out.send(Out::Use(self.cfg.braille.enabled));
        self.braille.out = Some(out);
        self.braille.news = Some(news);
        self.braille.main = Buffer::new(0, options(&self.cfg.braille));
        self
    }

    /// The settings changed: the table, the options, whether a display is used.
    pub(super) fn braille_configured(&mut self) {
        let Some(out) = &self.braille.out else { return };
        let _ = out.send(Out::Use(self.cfg.braille.enabled));
        if self.braille_table() != self.braille.table {
            self.braille.translator = None;
        }
        (self.braille.looks, self.braille.piece_looks) = (None, None);
        let options = options(&self.cfg.braille);
        if self.braille.size > 0 {
            let translator = self.braille_translator();
            self.braille.main.set_options(options, &translator);
            self.braille.translator = Some(translator);
            self.braille.shown_for = None;
        }
    }

    /// The table braille is written in: the one set, else the one of Auri's language.
    fn braille_table(&self) -> String {
        self.cfg.braille.table.clone().unwrap_or_else(|| auri_braille::translate::table_for_language(self.cfg.language.code()).to_string())
    }

    /// The translator, compiled when it is first needed (taken out; put back after use).
    fn braille_translator(&mut self) -> Translator {
        match self.braille.translator.take() {
            Some(t) => t,
            None => {
                self.braille.table = self.braille_table();
                // One that cannot be read is no reason for no braille of the language.
                let language = self.cfg.language.code();
                Translator::first_of(&[&self.braille.table, auri_braille::translate::table_for_language(language)]).or_language(language)
            }
        }
    }

    /// What the display says: false when a key of it stops Auri.
    pub(super) async fn on_braille_news(&mut self, news: DisplayNews) -> bool {
        match news {
            DisplayNews::Connected(display) => {
                // A display of several rows shows the window row after row.
                self.braille.display = Some((usize::from(display.columns), usize::from(display.rows)));
                self.braille_lay_out(true);
                self.braille_tell_remote();
            }
            DisplayNews::Lost => {
                self.braille_scroll_ends();
                self.braille.display = None;
                self.braille_lay_out(true);
                self.braille_tell_remote();
            }
            DisplayNews::Key(key) => {
                // A key of the display is the newest thing the user did: older keys of the keyboard explain nothing after it.
                self.last_key = None;
                return self.braille_key(key).await;
            }
        }
        true
    }

    /// A key was pressed on the keyboard, or a command run.
    pub(super) fn braille_key_pressed(&mut self) {
        self.braille.keys += 1;
    }

    /// The focus came to `ancestors`' object: the containers shown before it.
    /// The first that is new is held at the left of the display (NVDA's
    /// focus context presentation for context changes). Kept with no display
    /// too: one connected later shows the focus with its own containers.
    pub(super) fn braille_focus_committed(&mut self, ancestors: &[Snapshot]) {
        self.braille.review_last = false;
        self.braille_scroll_ends();
        if let Some(input) = self.braille.input.as_mut() {
            input.focus_moved();
        }
        // The focus left the dialog: what it said is of no use elsewhere.
        if self.dialog_said.is_none() {
            self.braille.dialog = None;
        }
        let changed = self.cfg.braille.focus_context == FocusContext::Changed;
        let mut held = false;
        let mut context = Vec::new();
        for a in ancestors.iter().rev() {
            let rule = auri_rules::rule_for(a.role());
            let named = !a.name.trim().is_empty();
            if !matches!(rule.context, ContextPolicy::Always) && !(rule.context == ContextPolicy::WhenNamed && named) {
                continue;
            }
            let new = a.node.as_ref().is_none_or(|n| !self.braille.chain.contains(n));
            let hold = changed && new && !held;
            held |= hold;
            let mut shown = braille_context(&a.name, a.role(), auri_rules::landmark_part(a), &self.lexicon);
            // What it asks stands after what it is, for as long as the focus is in it.
            if let Some((_, text)) = self.braille.dialog.as_ref().filter(|(dialog, _)| a.node.as_ref() == Some(dialog)) {
                shown = format!("{shown} {text}");
            }
            context.push((shown, hold));
        }
        self.braille.context = context;
        self.braille.chain = ancestors.iter().filter_map(|a| a.node.clone()).collect();
        self.braille.shown_for = None;
    }

    /// The focus came into a dialog that says `text`: a display shows it after the dialog.
    pub(super) fn braille_dialog(&mut self, dialog: &NodeId, text: &str) {
        let text = auri_rules::marks::unmarked(text).split_whitespace().collect::<Vec<_>>().join(" ");
        self.braille.dialog = (!text.is_empty()).then(|| (dialog.clone(), text));
    }

    /// Something new has the focus without an event of the platform (a
    /// recognition result): a message goes, as NVDA's new object dismisses it.
    pub(super) fn braille_new_object(&mut self) {
        self.braille.flash = None;
        self.braille_scroll_ends();
        self.braille.shown_for = None;
    }

    /// Something about an object changed.
    pub(super) fn braille_object_changed(&mut self, node: &NodeId) {
        if self.braille.object.as_ref().is_some_and(|(asked, _)| asked == node) {
            self.braille.object = None;
        }
    }

    /// The text of the focus changed.
    pub(super) fn braille_text_changed(&mut self) {
        (self.braille.paragraph, self.braille.looks) = (None, None);
    }

    /// What the display showed is of the other side of a lock screen that
    /// came or went: it shows nothing until there is something new.
    pub(super) fn braille_forget(&mut self) {
        self.braille.main.clear();
        self.braille.flash = None;
        self.braille.context.clear();
        self.braille.chain.clear();
        self.braille.dialog = None;
        (self.braille.looks, self.braille.piece_looks, self.braille.selects_from) = (None, None, None);
        self.braille.speech = Speech::default();
        self.braille_scroll_ends();
        self.braille.shown_for = None;
        self.braille.line = None;
        self.braille.command = None;
        self.braille_show();
    }

    /// The caret of the focus moved: the display follows the focus again.
    pub(super) fn braille_caret_moved(&mut self) {
        self.braille.review_last = false;
        if let Some(input) = self.braille.input.as_mut() {
            input.caret_moved(Instant::now());
        }
    }

    /// The Auri Cursor was moved by a command: tethered automatically, the display follows it.
    pub(super) fn braille_review_moved(&mut self) {
        self.braille.review_last = true;
    }

    /// NVDA+Control+T: braille tethered automatically, to the focus, to the review.
    pub(super) fn cycle_braille_tether(&mut self, at: Instant) {
        let next = self.cfg.braille.tether.next();
        self.cfg.braille.tether = next;
        self.say_result(&self.msg(Message::BrailleTethered { to: next.key() }), Some(at));
        self.keep_setting("braille.tether", auri_control::SettingValue::Text(next.key().into()));
    }

    fn tethered_to_review(&self) -> bool {
        match self.cfg.braille.tether {
            BrailleTether::Focus => false,
            BrailleTether::Review => true,
            BrailleTether::Auto => self.braille.review_last,
        }
    }

    pub(super) fn braille_command_starts(&mut self) -> Before {
        self.braille.command = Some(None);
        self.braille.object = None;
        Before {
            review: self.review_place(),
            browse: self.browse.at.as_ref().map(|at| (Arc::as_ptr(&at.piece) as usize, at.offset)),
            subject: self.tracker.presented.as_ref().map(|s| s.id().clone()),
            caret: self.text.as_ref().map(|t| t.caret),
        }
    }

    /// The command is done: what it said is a message, unless it moved what the display shows.
    pub(super) fn braille_command_done(&mut self, id: &str, before: Before) {
        let said = self.braille.command.take().flatten();
        let moved_review = self.review_place() != before.review;
        // The Auri Cursor moved by a command: braille tethered automatically follows it.
        if moved_review {
            self.braille_review_moved();
        }
        let moved = moved_review
            || self.browse.at.as_ref().map(|at| (Arc::as_ptr(&at.piece) as usize, at.offset)) != before.browse
            || self.tracker.presented.as_ref().map(|s| s.id().clone()) != before.subject
            || self.text.as_ref().map(|t| t.caret) != before.caret;
        if let Some(text) = said.filter(|_| !moved && !reads_at_a_cursor(id)) {
            self.braille_message(&text);
        }
    }

    /// Bring what the display shows up to date with the focus, the caret,
    /// the reading or the Auri Cursor.
    pub(super) async fn braille_sync(&mut self) {
        if self.braille.size == 0 {
            return;
        }
        if self.cfg.braille.speech_output {
            return self.braille_speech_sync();
        }
        let review = self.tethered_to_review();
        self.braille_find_fields(review).await;
        self.braille_find_object(review).await;
        let (regions, line, object) = match review {
            true => match self.braille_review_regions() {
                Some(shown) => shown,
                None => self.braille_focus_regions().await,
            },
            false => self.braille_focus_regions().await,
        };
        let same =
            regions.len() == self.braille.main.regions().len() && regions.iter().zip(self.braille.main.regions()).all(|(a, b)| lines::same(a, b));
        let shown_for = Some((review, object));
        // Also when it looks the same: two lines of a text may, and the keys go on from this one.
        self.braille.line = line;
        if same && self.braille.shown_for == shown_for {
            return;
        }
        let line_moved = self.braille.main.regions().last().zip(regions.last()).is_none_or(|(a, b)| !lines::same(a, b));
        let translator = self.braille_translator();
        self.braille.main.set(regions, &translator);
        self.braille.translator = Some(translator);
        let last = self.braille.main.regions().len().saturating_sub(1);
        if self.braille.shown_for != shown_for {
            self.braille.main.focus(last);
            self.braille.main.scroll_to_cursor(last);
        } else if line_moved {
            self.braille.main.scroll_to_cursor(last);
        }
        self.braille.shown_for = shown_for;
        // New text after a key pressed since the message: the message goes.
        if self.braille.flash.as_ref().is_some_and(|f| self.braille.keys > f.keys) {
            self.braille_dismiss();
        }
        self.braille_show();
    }

    /// Write what is shown, when it is not what the display has, and log it.
    /// Controlled, it goes to the computers controlling this one too;
    /// controlling, the other computer's braille is shown instead.
    fn braille_show(&mut self) {
        if self.braille.size == 0 {
            return;
        }
        let review = self.tethered_to_review() && self.braille.flash.is_none();
        let buffer = self.braille.flash.as_ref().map_or(&self.braille.main, |f| &f.buffer);
        let (cells, cursor) = buffer.window();
        let shape = if review { self.cfg.braille.review_cursor } else { self.cfg.braille.focus_cursor };
        let cursor = cursor.filter(|_| self.cfg.braille.show_cursor).map(|c| (c, shape));
        let received = self.braille_received();
        let text = if received.is_some() { String::new() } else { buffer.window_text() };
        let frame = match received {
            Some(cells) => Frame { cells, cursor: None, blink: None },
            None => Frame { cells, cursor, blink: self.cfg.braille.cursor_blink.map(|ms| Duration::from_millis(ms.into())) },
        };
        if self.braille.sent.as_ref() == Some(&frame) {
            return;
        }
        let mut drawn = frame.cells.clone();
        if let Some((at, dots)) = frame.cursor {
            drawn[at] |= dots;
        }
        if !self.braille.receiving {
            self.braille_send_remote(&drawn);
        }
        if let (Some(out), Some(_)) = (&self.braille.out, self.braille.display) {
            let _ = out.send(Out::Show(frame.clone()));
        }
        self.braille.sent = Some(frame);
        let cells = auri_braille::translate::unicode(&drawn);
        self.log.lock().unwrap_or_else(|e| e.into_inner()).braille(format!("\"{}\" {}", text.trim_end(), cells.trim_end_matches('\u{2800}')).trim_end().to_string());
    }
}
