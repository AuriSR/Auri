use crate::{NodeId, Snapshot, TextPlace, TextSpan, TextState, TextUnit};
use std::future::Future;

/// Why a query produced no value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AxError {
    /// The object or its application no longer exists.
    #[error("object is gone")]
    Gone,
    /// The application did not answer within the deadline.
    #[error("application is not responding")]
    Unresponsive,
    /// The object does not implement what was asked.
    #[error("not supported")]
    NotSupported,
    /// The application answered with an error or malformed data.
    #[error("application error: {0}")]
    Application(String),
}

pub type AxResult<T> = Result<T, AxError>;

/// Access to accessible objects. Implemented by the platform layer and by the
/// in-memory test provider.
///
/// Every operation is bounded: it returns within the provider's deadline.
pub trait Provider: Send + Sync + 'static {
    /// Presentation properties of one object.
    fn snapshot(&self, node: &NodeId) -> impl Future<Output = AxResult<Snapshot>> + Send;

    /// Snapshots of the object's ancestors, nearest first, ending below the
    /// desktop. Ancestors that cannot be read end the chain.
    fn ancestors(&self, node: &NodeId) -> impl Future<Output = AxResult<Vec<Snapshot>>> + Send;

    /// The same for an object that has just been read: its snapshot says
    /// what is above it, and that is not asked a second time.
    fn ancestors_of(&self, subject: &Snapshot) -> impl Future<Output = AxResult<Vec<Snapshot>>> + Send {
        async move { self.ancestors(subject.id()).await }
    }

    /// The focused object inside `root` (usually a window), found by a bounded
    /// walk. `None` when nothing in it reports focus.
    fn focused_within(&self, root: &NodeId) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// The first object with `role` inside `root` that is on screen, searched
    /// breadth first. `None` when there is none, or when the search (bounded
    /// like `focused_within`) did not reach it.
    fn find_role(&self, root: &NodeId, role: crate::Role) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// What an object shows inside itself, as one text: the names and texts
    /// of the objects in it, in order, bounded in depth and number. Empty
    /// when there is nothing. For alerts and notifications, whose message is
    /// in their content.
    fn content_text(&self, node: &NodeId) -> impl Future<Output = AxResult<String>> + Send;

    /// What a dialog says besides its controls: the text of the labels in
    /// it that label nothing (the question of a message box), in order,
    /// bounded in depth, number and length. Empty when there is none.
    fn dialog_text(&self, node: &NodeId) -> impl Future<Output = AxResult<String>> + Send;

    /// Every element of one kind in a document, in the order of the
    /// document. Bounded in number.
    fn find_all(&self, document: &NodeId, target: crate::Target) -> impl Future<Output = AxResult<Vec<NodeId>>> + Send;

    /// What `find_all` finds, before the closer look at each element that
    /// leaves out the few that are none of the kind: for who needs one of
    /// them, and asks [`Provider::is_of_kind`] of that one. `None` where
    /// there is no such quicker answer.
    fn find_likely(&self, _document: &NodeId, _target: crate::Target) -> impl Future<Output = AxResult<Option<Vec<NodeId>>>> + Send {
        std::future::ready(Ok(None))
    }

    /// Whether what `find_likely` found is an element of the kind.
    fn is_of_kind(&self, _node: &NodeId, _target: crate::Target) -> impl Future<Output = AxResult<bool>> + Send {
        std::future::ready(Ok(true))
    }

    /// Where `node` is in `document`: the way down to it from the document,
    /// a number for its place in each ancestor. Two of these compare as the
    /// objects follow one another in the document, and that of an object
    /// starts with those of what it is in. The numbers are no indexes of
    /// children: a block's runs have places between them. Empty for the
    /// document itself; `Gone` when `node` is not inside it.
    fn position(&self, node: &NodeId, document: &NodeId) -> impl Future<Output = AxResult<Vec<i32>>> + Send;

    /// The object at `position` in `document` (as [`Provider::position`]
    /// gives it), followed as far as the document has children there: in a
    /// page that changed since, the deepest object that is still there.
    /// The document itself for an empty position.
    fn at_position(&self, document: &NodeId, position: &[i32]) -> impl Future<Output = AxResult<NodeId>> + Send;

    /// The address of the page `document` shows, as the browser gives it.
    /// `None` when it gives none.
    fn document_url(&self, document: &NodeId) -> impl Future<Output = AxResult<Option<String>>> + Send;

    /// Where a link leads: its address. `None` when it leads nowhere.
    fn link_target(&self, node: &NodeId) -> impl Future<Output = AxResult<Option<String>>> + Send;

    /// The user asked for the page anew: whatever the provider keeps of
    /// `document` to answer from (a copy of it) is dropped and made again.
    fn refresh_document(&self, _document: &NodeId) {}

    /// The next (or previous) thing to read in `document` after `from`: a
    /// block of text, or an object that stands alone (a button, an image).
    /// `None` at the end of the document only: a search that was given up
    /// (it is bounded in time and in the number of objects looked at) is an
    /// error, so that the end of a document is never said where there is
    /// none. Backwards from the document itself: its last piece.
    fn step(&self, document: &NodeId, from: &NodeId, forward: bool) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// The first thing to read after everything inside `node` (a list, a
    /// table). `None` when the document ends there.
    fn step_past(&self, document: &NodeId, node: &NodeId) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// What is read for an object in a document: its text with the text of
    /// the objects inside it in place, bounded in length. Its name when it
    /// has no text.
    fn reading_text(&self, node: &NodeId) -> impl Future<Output = AxResult<String>> + Send;

    /// The piece of `document` that `node` is, or is inside of: what `step`
    /// stops on (with `true`). For something that holds pieces and is none
    /// itself (a list, a landmark, the document): the first piece inside it
    /// (with `false`).
    fn piece_of(&self, document: &NodeId, node: &NodeId) -> impl Future<Output = AxResult<(NodeId, bool)>> + Send;

    /// One piece of a document as text, with the objects inside it. Never
    /// the content of a protected field. Bounded in length.
    fn piece_text(&self, node: &NodeId) -> impl Future<Output = AxResult<crate::PieceText>> + Send;

    /// The same with the languages its parts are in, for speaking a phrase
    /// of another language in that language. Costs a question more for each
    /// object with text.
    fn piece_text_with_languages(&self, node: &NodeId) -> impl Future<Output = AxResult<crate::PieceText>> + Send {
        self.piece_text(node)
    }

    /// Ask the application to give `node` the focus. False when it refused.
    fn grab_focus(&self, node: &NodeId) -> impl Future<Output = AxResult<bool>> + Send;

    /// The buttons of a notification that no key reaches, with what they are called.
    fn offered_actions(&self, _notification: &NodeId) -> impl Future<Output = AxResult<Vec<(NodeId, String)>>> + Send {
        async { Ok(Vec::new()) }
    }

    /// Press one of them. An error when it is gone or takes no focus.
    fn press_offered(&self, _action: &NodeId) -> impl Future<Output = AxResult<crate::Pressed>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// The list `item` is in, or is, for a list that is gone through by the
    /// first letters of its items ([`crate::Snapshot::searched_by_letter`]).
    /// `None` when it is in none.
    fn item_list(&self, _item: &NodeId) -> impl Future<Output = AxResult<Option<crate::ItemList>>> + Send {
        async { Ok(None) }
    }

    /// What the items at `places` say, in that order: empty for one that says
    /// nothing or cannot be gone to, `None` for one that did not answer.
    fn item_texts(&self, _list: &crate::ItemList, places: &[i32]) -> impl Future<Output = Vec<Option<String>>> + Send {
        let nothing = vec![None; places.len()];
        async { nothing }
    }

    /// Whether the application has its keyboard focus on the item at `place`,
    /// or on the list itself for `None`.
    fn item_has_keyboard(&self, _list: &crate::ItemList, _place: Option<i32>) -> impl Future<Output = AxResult<bool>> + Send {
        async { Ok(false) }
    }

    /// Move the focus to the item at `place` and select it alone. False when
    /// the item is not there for the user (a row that is filtered out), an
    /// error when the application gives it no focus.
    fn go_to_item(&self, _list: &crate::ItemList, _place: i32) -> impl Future<Output = AxResult<bool>> + Send {
        async { Ok(false) }
    }

    /// The table cell `node` is, or is inside of, with its place in the
    /// table. `None` when it is in no cell. A table that is there only to lay
    /// the page out counts with `layout_tables` only; without it, a cell of
    /// such a table is no cell, and one around that table is looked for.
    fn cell_of(&self, node: &NodeId, layout_tables: bool) -> impl Future<Output = AxResult<Option<crate::Cell>>> + Send;

    /// The cell that covers a row and a column of a table (counted from
    /// zero). A cell that spans several is returned for each of them.
    fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// The number of rows and of columns of a table.
    fn table_size(&self, table: &NodeId) -> impl Future<Output = AxResult<(i32, i32)>> + Send;

    /// The number of rows and of columns the page says its table has
    /// (`aria-rowcount`, `aria-colcount`), where it says: a table it shows
    /// only part of. Said in place of the size counted.
    fn shown_table_size(&self, _table: &NodeId) -> impl Future<Output = AxResult<(Option<i32>, Option<i32>)>> + Send {
        async { Ok((None, None)) }
    }

    /// Do what `node` does when it is pressed or clicked: follow the link,
    /// press the button, tick the box. False when it has nothing to do.
    fn activate(&self, node: &NodeId) -> impl Future<Output = AxResult<bool>> + Send;

    /// Ask the application to scroll `node` into view. Best effort.
    fn scroll_into_view(&self, node: &NodeId) -> impl Future<Output = AxResult<()>> + Send;

    /// The currently active top-level window, if any application reports one.
    fn active_window(&self) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// The active top-level window as the applications on the accessibility
    /// bus report it, without a window a program read some other way says of
    /// itself that it is in front.
    fn active_window_on_bus(&self) -> impl Future<Output = AxResult<Option<NodeId>>> + Send {
        self.active_window()
    }

    /// Whether the window system says the application of `node` holds the
    /// keyboard: `Some(false)` when it names the window of another
    /// application as the active one, `None` when it says nothing of it (no
    /// window system that tells, a window of no application known).
    fn holds_keyboard(&self, _node: &NodeId) -> impl Future<Output = Option<bool>> + Send {
        async { None }
    }

    /// A name for the application owning `node`, for messages.
    fn application_name(&self, node: &NodeId) -> impl Future<Output = Option<String>> + Send;

    /// Caret, length, and selection of a text object. `NotSupported` when the object has no text.
    fn text_state(&self, node: &NodeId) -> impl Future<Output = AxResult<TextState>> + Send;

    /// The line or paragraph containing `offset`, as the application lays it out.
    fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> impl Future<Output = AxResult<TextSpan>> + Send;

    /// The text in `start..end`.
    fn text_range(&self, node: &NodeId, start: i32, end: i32) -> impl Future<Output = AxResult<String>> + Send;

    /// Move the caret.
    fn set_caret(&self, node: &NodeId, offset: i32) -> impl Future<Output = AxResult<()>> + Send;

    /// Select the text of `node` from `start` to `end`, in place of what is
    /// selected of it. `NotSupported` when the application does not let it.
    fn select_text(&self, _node: &NodeId, _start: i32, _end: i32) -> impl Future<Output = AxResult<()>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// Put `text` into the editable text of `node` at `offset`, as the
    /// application's own editing would (braille input of a character no
    /// key types). False when the object takes no text so.
    fn insert_text(&self, _node: &NodeId, _offset: i32, _text: &str) -> impl Future<Output = AxResult<bool>> + Send {
        async { Ok(false) }
    }

    /// Take the characters from `start` up to `end` out of the editable
    /// text of `node`, as the application's own editing would. False when
    /// the object lets no text be taken out so.
    fn delete_text(&self, _node: &NodeId, _start: i32, _end: i32) -> impl Future<Output = AxResult<bool>> + Send {
        async { Ok(false) }
    }

    /// Ask for caret, text-change, and selection events of this object only
    /// (`None`: of no object). Events of other objects are not delivered.
    fn watch_text(&self, node: Option<&NodeId>);

    /// The text of `node` is about to be read, to be watched afterwards: from
    /// now on until the next [`Provider::watch_text`] its caret moves are told
    /// too. One made while the text is being read would be lost otherwise.
    fn expect_text(&self, _node: &NodeId) {}

    /// While `on`, also tell of the text changes and caret moves of objects
    /// other than the watched one ([`crate::EventKind::TextElsewhere`]): a key
    /// typed for the watched object may have gone to another.
    fn watch_typing(&self, _on: bool) {}

    /// A key was pressed in an edited page ([`Snapshot::edited_page`]), which
    /// may report nothing of what the key did: its text is looked at.
    fn key_pressed(&self) {}

    /// Ask for change events ([`crate::EventKind::Changed`]) of this object
    /// only (`None`: of no object), and for active-descendant and
    /// selected-children events of its application. Changes of other objects
    /// and of other applications are not delivered.
    fn watch_changes(&self, node: Option<&NodeId>);

    /// Also deliver `Changed` when the name of this object changes: the
    /// window the user is in, whose title may change under them.
    fn watch_window(&self, window: Option<&NodeId>);

    /// The page browse mode is in (`None`: browse mode left it); while
    /// browse mode reads a dialog of the page as a document of its own, the
    /// page. A provider may keep a copy of it to answer the questions of browse
    /// mode from, as long as every answer is the one the application would
    /// give, and may keep it after browse mode left, for when it comes back.
    fn watch_document(&self, _document: Option<&NodeId>) {}

    /// The selected child of a container: the first one when several are
    /// selected, `None` when none is. When `node` itself keeps no selection,
    /// a container nested directly inside it (a few levels at most) is asked
    /// instead: toolkits wrap tab strips and the lists of combo boxes that way.
    fn selected_child(&self, node: &NodeId) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// `subject` with what is only had by asking again filled in: the key
    /// that operates it, its place among its like and its level in a tree
    /// where the application does not declare them, whether its list lets
    /// several be selected, what it shows while empty, where a link leads. For the object the
    /// user comes to; bounded, and what cannot be had is left out.
    fn details(&self, subject: Snapshot) -> impl Future<Output = Snapshot> + Send;

    /// The first selected child that `node` itself keeps, `None` when it
    /// keeps none. Asked of `node` alone: nothing inside it is looked at (a
    /// table may hold very many cells, and asking for them makes the
    /// application build every one).
    fn selected_row(&self, node: &NodeId) -> impl Future<Output = AxResult<Option<NodeId>>> + Send;

    /// One object as flat review needs it: what it is, where it is in its
    /// window, and the objects inside it. Asked of `node` alone.
    fn outline(&self, node: &NodeId) -> impl Future<Output = AxResult<crate::Outline>> + Send;

    /// Where the text `start..end` of an object is, in the coordinates of
    /// its window. `NotSupported` when the application cannot say.
    fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> impl Future<Output = AxResult<crate::Rect>> + Send;

    /// Where one character of an object's text is, in the coordinates of its window.
    fn character_extents(&self, node: &NodeId, offset: i32) -> impl Future<Output = AxResult<crate::Rect>> + Send;

    /// Where the character at `place` (in the text of a piece as
    /// `piece_text` gives it) is: the object whose own text holds it (a link
    /// inside the piece, for one of the link's), and the character's place
    /// in the coordinates of its window. As one object's text by default.
    fn place_extents(&self, place: &TextPlace) -> impl Future<Output = AxResult<(NodeId, crate::Rect)>> + Send {
        async move {
            let offset = i32::try_from(place.offset).map_err(|_| AxError::Gone)?;
            Ok((place.piece.clone(), self.character_extents(&place.piece, offset).await?))
        }
    }

    /// The offset of the character of an object's text that is at a point of
    /// its window. `NotSupported` when the application cannot say.
    fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> impl Future<Output = AxResult<i32>> + Send;

    /// Put the pointer on a point of the window `node` is in, and click
    /// there when asked to. False when the place of that point on the screen
    /// cannot be had, or the platform does not move the pointer.
    fn pointer(&self, node: &NodeId, x: i32, y: i32, action: crate::PointerAction) -> impl Future<Output = AxResult<bool>> + Send;

    /// Whether the platform can use the pointer now: asks nothing. Where it
    /// cannot, [`Provider::pointer`] is not asked at all.
    fn has_pointer(&self) -> bool {
        true
    }

    /// The size of the whole desktop, where the platform knows it and the
    /// window system tells nobody: in a Wayland session.
    fn desktop_size(&self) -> impl Future<Output = Option<(i32, i32)>> + Send {
        async { None }
    }

    /// Press or let go a button of the pointer, or turn its wheel, where the
    /// pointer is now. False when the platform does not.
    fn pointer_button(&self, _button: crate::PointerButton) -> impl Future<Output = AxResult<bool>> + Send {
        async { Ok(false) }
    }

    /// How far the window `node` is in lies from the top left corner of the
    /// screen: what is added to a place in the window to have it on the
    /// screen. `None` when the application cannot say (one toolkit gives
    /// places on the screen as places in the window).
    fn screen_offset(&self, _node: &NodeId) -> impl Future<Output = AxResult<Option<(i32, i32)>>> + Send {
        async { Ok(None) }
    }

    /// The top-level object of the application window `window` (NVDA's
    /// window from point), and how far it lies from the top left corner of
    /// the screen: what is added to a place in it to have it on the screen.
    /// `None` when no application on the bus shows that window.
    fn window_at(&self, _window: &crate::ScreenWindow) -> impl Future<Output = AxResult<Option<(NodeId, (i32, i32))>>> + Send {
        async { Ok(None) }
    }

    /// Where the pointer is on the screen, and the window there, for a
    /// desktop that tells only where in a window it is. `None` when that
    /// cannot be told from what the desktop shows.
    fn pointed(&self, _pointer: &crate::PointerInWindow) -> impl Future<Output = AxResult<Option<crate::Pointed>>> + Send {
        async { Ok(None) }
    }

    /// The deepest object inside `root` at a point of its window (NVDA's
    /// object from point); `None` when nothing in it is there.
    fn object_at(&self, _root: &NodeId, _x: i32, _y: i32) -> impl Future<Output = AxResult<Option<NodeId>>> + Send {
        async { Ok(None) }
    }

    /// The place of `node` among the objects inside what holds it, for an
    /// outline that does not list them all.
    fn index_in_parent(&self, _node: &NodeId) -> impl Future<Output = AxResult<usize>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// The object inside `node` at `index`; `None` when there is none there.
    fn child_at(&self, _node: &NodeId, _index: usize) -> impl Future<Output = AxResult<Option<NodeId>>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// How many objects are inside `node`, also beyond those an outline lists.
    fn child_count(&self, _node: &NodeId) -> impl Future<Output = AxResult<usize>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// Open the context menu of `node` by what the object itself offers for
    /// it. False when it offers nothing.
    fn context_menu(&self, node: &NodeId) -> impl Future<Output = AxResult<bool>> + Send;

    /// Where an object is in its window. `None` when the application does
    /// not say, or gives it no size.
    fn location(&self, node: &NodeId) -> impl Future<Output = AxResult<Option<crate::Rect>>> + Send;

    /// How the text of a piece (as `piece_text` gives it) is written: runs
    /// one after the other, each in one style, from the start of the text to
    /// its end. `NotSupported` when the application does not say.
    fn piece_styles(&self, node: &NodeId) -> impl Future<Output = AxResult<Vec<crate::StyleRun>>> + Send;

    /// How stretches of the text of `node` are written, each from its start
    /// to its end (counted as `text_range` counts) and within one line: the
    /// runs of each, their offsets counted from where the stretch starts.
    fn stretch_styles(&self, _node: &NodeId, _stretches: &[(i32, i32)]) -> impl Future<Output = AxResult<Vec<Vec<crate::StyleRun>>>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// The process that shows `node`. `None` when it is not known.
    fn process(&self, _node: &NodeId) -> impl Future<Output = Option<u32>> + Send {
        async { None }
    }

    /// Show the long description of `node`, or of the nearest object of its
    /// document that it is inside and that has one, by what the object
    /// offers for it. False when none offers one.
    fn long_description(&self, node: &NodeId) -> impl Future<Output = AxResult<bool>> + Send;

    /// What holds the details of `node`, or of the nearest object of its
    /// document it is inside that has details (`aria-details`): its text,
    /// as NVDA's "report details" reads it. `None` when none has any.
    fn details_text(&self, _node: &NodeId) -> impl Future<Output = AxResult<Option<String>>> + Send {
        async { Ok(None) }
    }

    /// Whether the first action `node` offers is a click, by the name the
    /// application gives that action (not the translated one): an element
    /// of a page with a click handler. One question; false for an object
    /// that offers no actions.
    fn clicks(&self, node: &NodeId) -> impl Future<Output = AxResult<bool>> + Send;

    /// The language of what `node` says, as the application gives it: a
    /// tag such as `en` or `en-US`. `None` when it names none, or names the
    /// language of the program rather than of what it shows.
    fn language(&self, _node: &NodeId) -> impl Future<Output = AxResult<Option<String>>> + Send {
        async { Ok(None) }
    }

    /// Show what is selected as the selection of `document` in the
    /// application itself (NVDA's native selection mode): from a character
    /// of the text of a piece (as `piece_text` gives it) to one of the same or
    /// a later piece (as `step` gives them). What was shown before is
    /// replaced; `None` takes it away. `NotSupported` when the application
    /// takes no selection from a screen reader.
    fn show_selection(&self, document: &NodeId, selected: Option<(&TextPlace, &TextPlace)>) -> impl Future<Output = AxResult<()>> + Send;

    /// How the text of `node` is formatted at `offset`, the defaults of its
    /// paragraph included (NVDA's format fields). One question, and one more
    /// for whether it is a link. `NotSupported` when the application does
    /// not say.
    fn text_format(&self, _node: &NodeId, _offset: i32) -> impl Future<Output = AxResult<crate::TextFormat>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// The same at `place` in the text of a piece as `piece_text` gives it:
    /// of the object whose own text holds it. As one object's text by default.
    fn place_format(&self, place: &TextPlace) -> impl Future<Output = AxResult<crate::TextFormat>> + Send {
        async move { self.text_format(&place.piece, i32::try_from(place.offset).map_err(|_| AxError::Gone)?).await }
    }

    /// Where the caret of the office document `document` is, as the document
    /// says: its page, line and column, the name of its page (sheet, slide),
    /// and the title of a slide. What it does not say is left out.
    fn document_place(&self, _document: &NodeId) -> impl Future<Output = AxResult<crate::DocumentPlace>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// How many children of `node` are selected; zero when it keeps no
    /// selection. One question: the children themselves are not asked for.
    fn selection_count(&self, _node: &NodeId) -> impl Future<Output = AxResult<i64>> + Send {
        async { Ok(0) }
    }

    /// What is selected in the table of a spreadsheet: a few questions,
    /// whatever its size (never a question for every selected cell).
    fn sheet_selection(&self, _table: &NodeId) -> impl Future<Output = AxResult<crate::SheetSelection>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// What a spreadsheet's window shows of its current cell: its address,
    /// and the line where its formula is written in full. `None` when the
    /// window has no such line.
    fn input_line(&self, _window: &NodeId) -> impl Future<Output = AxResult<Option<crate::InputLine>>> + Send {
        async { Ok(None) }
    }

    /// The current cell of the table of a spreadsheet in `window`, for a
    /// sheet that says which one it is only when it changes. `None` when it
    /// cannot be told.
    fn sheet_cursor(&self, _window: &NodeId, _table: &NodeId) -> impl Future<Output = AxResult<Option<NodeId>>> + Send {
        async { Ok(None) }
    }

    /// Where a presentation is, as [`Provider::document_place`] says it,
    /// with the title of the slide it shows.
    fn slide_place(&self, document: &NodeId) -> impl Future<Output = AxResult<crate::DocumentPlace>> + Send {
        self.document_place(document)
    }

    /// The comment on the text of `node` nearest `offset`, for a paragraph of
    /// a document. `None` when there is none.
    fn comment_at(&self, _node: &NodeId, _offset: i32) -> impl Future<Output = AxResult<Option<crate::Comment>>> + Send {
        async { Ok(None) }
    }

    /// The error the spelling checker's window `dialog` shows. `None` when it
    /// is no such window, or shows none.
    fn spelling_error(&self, _dialog: &NodeId) -> impl Future<Output = AxResult<Option<crate::SpellingError>>> + Send {
        async { Ok(None) }
    }

    /// The texts of the objects inside `node`, a few levels down, joined: what
    /// a shape of a slide shows. Empty when there is none.
    fn inner_text(&self, node: &NodeId) -> impl Future<Output = AxResult<String>> + Send {
        self.content_text(node)
    }

    /// Where the user works in the office document inside `root` (a window
    /// or its root pane): the paragraph that has the caret, or the sheet.
    /// For an office program that gives the focus to its window's root pane
    /// and says nothing of where its caret is. In another program, the page
    /// that `root`, a box, has the focus for, or the field that a page edited
    /// as a whole is. `None` when none is found.
    fn caret_holder(&self, _root: &NodeId) -> impl Future<Output = AxResult<Option<NodeId>>> + Send {
        async { Ok(None) }
    }

    /// What stands for each object inside the text of `node` (each U+FFFC
    /// of it), in the order of the text. Empty when it has none.
    fn objects_in_text(&self, _node: &NodeId) -> impl Future<Output = AxResult<Vec<crate::Embedded>>> + Send {
        async { Ok(Vec::new()) }
    }

    /// The paragraphs that come after `paragraph` in the text of its office
    /// document (before it, the nearest first, when not `forward`), `most`
    /// of them at the most, those not on the screen too, those of the cells
    /// of its tables among them. `NotSupported` when the application does
    /// not say which comes next.
    fn paragraphs_from(&self, _paragraph: &NodeId, _forward: bool, _most: usize) -> impl Future<Output = AxResult<Vec<NodeId>>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// Where in the text of a paragraph of an office document something of
    /// the kind `target` stands, in the order of the text. `NotSupported`
    /// for a kind the application says nothing of.
    fn text_marks(&self, _paragraph: &NodeId, _target: crate::Target) -> impl Future<Output = AxResult<Vec<crate::TextMark>>> + Send {
        async { Err(AxError::NotSupported) }
    }

    /// The pictures beside the text of the office document `document`, from
    /// the top down: those on the screen, which are all it tells of.
    fn floating_pictures(&self, _document: &NodeId) -> impl Future<Output = AxResult<Vec<crate::Floating>>> + Send {
        async { Ok(Vec::new()) }
    }

    /// Bring a paragraph of an office document on the screen without moving
    /// the caret. True when it was not there, and the view moved.
    fn show_paragraph(&self, _paragraph: &NodeId) -> impl Future<Output = AxResult<bool>> + Send {
        async { Ok(false) }
    }

    /// Deliver [`crate::EventKind::Toggled`] for the toggle buttons of the
    /// application of `node` (`None`: of none): a key that changes how text
    /// is written is answered by a button of the application's tool bar.
    fn watch_toggles(&self, _node: Option<&NodeId>) {}

    /// Whether `node` is below a lock screen that is up (NVDA's
    /// `isBelowLockScreen`): nothing of it is read while it is.
    fn withheld(&self, _node: &NodeId) -> impl Future<Output = bool> + Send {
        async { false }
    }
}
