//! Every message Auri says by itself.

use crate::Language;

/// A message, with the values that go into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message<'a> {
    Ready,
    Exiting,
    ConnectionLost,
    /// The connection lost was made again.
    ConnectionRestored,
    CapsLock {
        on: bool,
    },
    /// Num Lock was switched by its key (NVDA says the state of a toggle key as it is pressed).
    NumLock {
        on: bool,
    },
    ScrollLock {
        on: bool,
    },
    KeyboardReleased,
    KeyboardLost,
    /// Keys are captured after all (what serves them came later, or came back).
    KeyboardBack,
    /// What an X server does and a Wayland session has no way to: the pointer.
    NotInWayland,
    /// The name of a group of settings that do nothing in this session.
    GroupNotInWayland {
        group: &'a str,
    },
    /// The next key pressed goes to the application whatever Auri would do with it.
    PassNextKey,
    KeyboardUnavailableInSession,
    KeyboardUnavailable,
    UnknownCommand,
    NothingToRepeat,
    MenuNotAvailable,
    /// Auri's interface (menu, settings, shortcuts) could not be started.
    InterfaceNotStarted,
    /// A window of Auri's was asked for while a question of Auri's waits for an answer.
    DialogRequiresResponse,
    /// A window of Auri's came up, and the desktop did not give it the keyboard.
    WindowBehind,
    /// Auri was to be started again, and no new one came.
    NotRestarted,
    /// Auri started in debug mode; where its log is.
    DebugMode {
        file: &'a str,
    },
    /// The same, when no folder took the log.
    DebugModeWithoutFile,
    /// The synthesizer chosen could not start; the one before speaks on.
    SynthesizerNotLoaded {
        name: &'a str,
    },
    /// NVDA's speech viewer was turned on, or off.
    SpeechViewerEnabled,
    SpeechViewerDisabled,
    /// NVDA's words for what is not done in secure mode, on the login screen.
    SecureContext,
    /// The add-on a command belongs to does not run.
    AddonNotRunning,
    /// An add-on stopped working (`started`), or could not be started.
    AddonFailed {
        name: &'a str,
        started: bool,
    },
    /// Orca's notification presenter: no notification was said yet, or they were cleared.
    NoNotifications,
    /// The oldest notification is said again: there is none before it.
    NotificationsTop,
    /// The newest notification is said again: there is none after it.
    NotificationsBottom,
    /// How long ago a notification came: "5 seconds ago".
    Ago {
        seconds: u64,
    },
    /// The title of the list of notifications: "3 notifications".
    NotificationsCount {
        count: usize,
    },
    /// Every setting was put back to its default.
    ConfigurationReset,
    CommandNotAvailable,
    /// An application stopped answering; `None` when its name is not known.
    NotResponding {
        application: Option<&'a str>,
    },
    /// The answer to a command that could not ask the application.
    ApplicationNotResponding,
    NoTitle,
    NoStatusBar,
    StatusBarEmpty,
    NoName,
    Copied,
    ClipboardUnavailable,
    NoFocus,
    /// Nothing there: an empty line, the end of a line.
    Blank,
    Hidden,
    HiddenCount {
        count: i32,
    },
    Inserted {
        count: i32,
    },
    Deleted {
        count: i32,
    },
    /// The selection grew by `text`.
    Selected {
        text: &'a str,
    },
    Unselected {
        text: &'a str,
    },
    BlankSelected,
    BlankUnselected,
    CountSelected {
        count: i32,
    },
    CountUnselected {
        count: i32,
    },
    /// The answer to "read selection".
    SelectionIs {
        text: &'a str,
    },
    SelectionIsBlank,
    Percent {
        value: i64,
    },
    BrowseMode,
    FocusMode,
    NotInDocument,
    NothingToActivate,
    NotInTableCell,
    EdgeOfTable,
    /// "row 3"; rows and columns are said counting from one.
    Row {
        number: i32,
    },
    Column {
        number: i32,
    },
    /// A cell that covers several rows: "through 4".
    ThroughRow {
        last: i32,
    },
    ThroughColumn {
        last: i32,
    },
    /// A cell that covers several rows and columns.
    ThroughRowColumn {
        row: i32,
        column: i32,
    },
    /// The size of a table: "with 3 rows and 2 columns".
    TableSize {
        rows: i32,
        columns: i32,
    },
    /// The size of a list: "with 3 items".
    WithItems {
        count: i32,
    },
    /// Nothing of this kind further on in the document. `element` is the
    /// identifier of the kind (`heading`, `heading-2`, `link`, …).
    NoNext {
        element: &'a str,
    },
    NoPrevious {
        element: &'a str,
    },
    NoTextHere,
    NoSelection,
    /// More was selected than could be read in time: at least `count` characters.
    MoreSelected {
        count: i32,
    },
    MoreUnselected {
        count: i32,
    },
    /// What was selected no longer is, and is not read out.
    SelectionRemoved,
    /// The selection was too large to copy whole.
    CopiedFirst {
        count: usize,
    },
    SingleLetterNavigation {
        on: bool,
    },
    NotInContainer,
    /// The end of the document, reached by leaving the last container.
    Bottom,
    /// The reading came into a container of a kind: `list`, `table`,
    /// `landmark-main`, `block-quote`, `edit` ("list", "main landmark",
    /// "edit multi line").
    Container {
        kind: &'a str,
    },
    /// The reading left a container of a kind: "out of list".
    OutOf {
        kind: &'a str,
    },
    /// The reading came into an element that does something when it is
    /// clicked, and says nothing else of itself.
    Clickable,
    /// Links and controls are read in the line they stand in on screen; off,
    /// each is a line of its own.
    ScreenLayout {
        on: bool,
    },
    /// Auri's list of the elements of a document was opened.
    ElementsList,
    /// The kind of element the list shows (`link`, `heading`, `form-field`,
    /// `button`, `landmark`), and how many there are.
    ElementsKind {
        kind: &'a str,
        count: usize,
    },
    NoItems,
    /// Asking for the text to look for in the document.
    FindPrompt,
    NotFound {
        text: &'a str,
    },
    /// A search through a document was given up before its end.
    SearchStopped,
    /// What was asked for cannot be found in this kind of document.
    NotSupportedInDocument,
    /// Nothing at the reading has a long description.
    NoLongDescription,
    /// How many things a notification offers to do, said after it.
    Actions {
        count: usize,
    },
    /// The list of them.
    NotificationActions,
    NoActions,
    ActionGone,
    /// Nothing at the reading, nor the focus, has details (NVDA's "No additional details").
    NoDetails,
    /// The Touch Cursor was turned on.
    TouchCursor,
    /// The cursors of Auri were left for the system's: "PC".
    PcCursor,
    /// The Touch Cursor cannot go where focus is.
    TouchCursorUnavailable,
    /// What the Touch Cursor is on does nothing when pressed, nor takes focus.
    CannotActivate,
    /// No element that way.
    NoNextElement,
    NoPreviousElement,
    /// Advanced navigation of the Touch Cursor: no element above, or inside.
    NoParentElement,
    NoChildElement,
    AdvancedNavigation {
        on: bool,
    },
    /// An element of the Touch Cursor that is called nothing and is nothing said.
    UnnamedElement,
    /// The kind of element the Touch Cursor's Up and Down go to: "headings".
    TouchKind {
        kind: &'a str,
    },
    /// Something could not be brought somewhere.
    CouldNotRoute,
    /// The cursor that is active: "pc", "browse", "forms", "touch", "touch-advanced".
    ActiveCursor {
        cursor: &'a str,
    },
    /// Tables that only lay the page out are tables to the reader (on) or not (off).
    LayoutTables {
        on: bool,
    },
    /// The browser's own selection cannot follow Auri's in this document.
    NativeSelectionUnsupported,
    /// What a cue of the speech mode of beeps is, in words.
    Beep,
    /// The speech mode switched to: `mode` is "off", "beeps", "talk" or "on-demand".
    SpeechMode {
        mode: &'a str,
    },
    /// A setting of the synth settings ring and its value: `setting` is
    /// "voice", "variant", "rate", "rate-boost", "pitch", "inflection" or
    /// "volume"; `value` what it is set to.
    RingSetting {
        setting: &'a str,
        value: &'a str,
    },
    /// The synth settings ring has nothing in it.
    NoSynthSettings,
    /// The voice is as the speech server is set up.
    DefaultVoice,
    /// The voice is spoken in no variant.
    NoVariant,
    /// A setting of the synth settings ring that is on or off (NVDA's rate boost).
    OnOff {
        on: bool,
    },
    /// Sleep mode of the application focus is in, on or off.
    SleepMode {
        on: bool,
    },
    /// Input help on (with the shortcut that turns it off) or off.
    InputHelp {
        on: bool,
        gesture: &'a str,
    },
    /// The time, as the clock of the system says it, without seconds.
    Time {
        hour: u8,
        minute: u8,
    },
    /// The date, written out: `weekday` 0 is Monday, `month` 1 is January.
    Date {
        weekday: u8,
        day: u8,
        month: u8,
        year: i16,
    },
    /// The browser's own selection could not be set when the mode was asked for.
    NativeSelectionFailed,
    /// Native selection mode switched on or off.
    NativeSelection {
        on: bool,
    },
    /// A list holds more than is listed.
    MoreNotListed,
    /// A text is longer than what is read of it.
    TextCutOff,
    /// A page browse mode came to is still loading a second later.
    LoadingDocument,
    /// In place of "no next heading" while the page is still loading.
    StillLoading,
    /// The page was read anew.
    Refreshed,
    /// The Auri Cursor has read nothing yet that could be copied.
    ReviewNotIn,
    /// Only spaces and tabs where the review is.
    WhiteSpace,
    /// The first line or word of what the Auri Cursor reviews: nothing before it.
    Top,
    /// The first and the last character of a line of the Auri Cursor (NVDA's "Left" and "Right").
    Left,
    Right,
    /// The review mode of the Auri Cursor: "object", "document", "screen" (NVDA's).
    ReviewMode {
        mode: &'a str,
    },
    NoNextReviewMode,
    NoPreviousReviewMode,
    /// The Auri Cursor was brought to the focus (NVDA's "Move to focus").
    MoveToFocus,
    /// The Auri Cursor was brought to the object under the pointer (NVDA's "Move navigator object to mouse").
    MoveToPointer,
    /// NVDA's object navigation at an edge of the tree.
    NoContainingObject,
    NoObjectsInside,
    NoNextObject,
    NoPreviousObject,
    /// There is no object to navigate from.
    NoNavigatorObject,
    /// The navigator object was pressed; nothing could be.
    Activate,
    NoAction,
    /// The name and value of the navigator object are on the clipboard.
    CopiedToClipboard,
    /// NVDA's "Symbol level %s": `none`, `some`, `most`, `all`.
    SymbolLevel {
        level: &'a str,
    },
    /// NVDA's "report CLDR characters on" / "off".
    CldrReporting {
        on: bool,
    },
    /// NVDA's "delayed character descriptions on" / "off".
    DelayedDescriptions { on: bool },
    /// NVDA's "Speak typed characters {mode}" (NVDA+2): only in edit controls, or off.
    TypedCharacters {
        on: bool,
    },
    /// NVDA's "Speak typed words {mode}" (NVDA+3).
    TypedWords {
        on: bool,
    },
    /// NVDA+4: the names of command keys said, or not.
    SpeakCommandKeys {
        on: bool,
    },
    /// NVDA's "report dynamic content changes on" / "off" (NVDA+5).
    DynamicContent {
        on: bool,
    },
    /// NVDA's "Braille tethered automatically" / "to focus" / "to review"
    /// (NVDA+Control+T); `to` is the value of the setting: `auto`, `focus`, `review`.
    BrailleTethered {
        to: &'a str,
    },
    /// A setting that a command changed: what it is called, and what it is now.
    SettingNow {
        name: &'a str,
        value: &'a str,
    },
    /// The braille display scrolls by itself from now on, or not any more.
    AutomaticScrolling {
        on: bool,
    },
    /// How fast it does, in cells a second.
    ScrollRate {
        cells: u8,
    },
    /// NVDA's progress bar output (NVDA+U): "No progress bar updates", "Speak progress bar updates", …
    ProgressBarOutput {
        speak: bool,
        beep: bool,
    },
    /// NVDA's "caret moves review cursor on" / "off" (NVDA+6).
    FollowCaret {
        on: bool,
    },
    /// NVDA's "focus moves navigator object on" / "off" (NVDA+7).
    FollowFocus {
        on: bool,
    },
    /// Orca runs too, in a Wayland session; `switch` is the desktop's
    /// shortcut that starts and stops it, when it is known.
    OrcaAlongside {
        switch: Option<&'a str>,
    },
    /// NVDA+K where there is no link.
    NotALink,
    /// NVDA+K on a link that leads nowhere.
    LinkNoDestination,
    /// NVDA+K on a link whose destination cannot be had.
    LinkDestinationUnavailable,
    /// The name of a link that has none in the title of the window of its destination.
    Graphic,
    /// The title of the window of a link's destination (NVDA+K twice).
    LinkDestinationTitle {
        name: &'a str,
    },
    /// NVDA's power status (NVDA+Shift+B): it cannot be known.
    PowerUnknown,
    /// The computer has no battery.
    NoSystemBattery,
    /// The computer runs on its charger.
    PluggedIn,
    /// The computer runs on its battery.
    Unplugged,
    /// How long the battery lasts: "1 hour and 34 minutes remaining".
    BatteryLeft {
        hours: u64,
        minutes: u64,
    },
    /// NVDA+C, with no text on the clipboard.
    NoClipboardText,
    /// NVDA+C, with a text too long to read: its length in characters.
    ClipboardTooLong {
        length: usize,
    },
    /// There is nothing on the screen to review.
    NothingToReview,
    /// The window holds more than review could look at in its time.
    ReviewPartial,
    ReviewCopied,
    ReviewAppended,
    /// Focus or the caret could not be brought to where the review is.
    LocationUnchanged,
    /// The code of a character, in hexadecimal digits.
    Unicode {
        code: &'a str,
    },
    LeftClick,
    RightClick,
    /// The pointer cannot be put where the review is.
    PointerUnavailable,
    // NVDA's start marker of the review cursor, and its select then copy.
    StartMarked,
    NoStartMarker,
    PressTwiceToCopy,
    NoTextToCopy,
    /// The text from the start marker cannot be selected in the application: it can be copied.
    CannotSelectText,
    /// The keys of a braille display were to select what is no text.
    CannotSelectFromBraille,
    /// The application lets no one select its text from outside.
    SelectionNotSupported,
    /// NVDA's simple review mode was switched on or off.
    SimpleReviewMode {
        on: bool,
    },
    // NVDA's reports of locations: each value is a number written out (`20.0`).
    NoLocation,
    /// Where an object is on the screen, in percent of the screen.
    ObjectEdges {
        left: &'a str,
        top: &'a str,
        width: &'a str,
        height: &'a str,
    },
    /// Where a character of a text is: how far into the text, in percent, and the point on the screen.
    TextLocation {
        percent: &'a str,
        x: &'a str,
        y: &'a str,
    },
    /// How far into a text a place is, where its point on the screen cannot be had.
    TextPercent {
        percent: &'a str,
    },
    /// NVDA's notice of a copy: what was copied (its length when it is long), or that it could not be.
    CopiedText {
        text: &'a str,
    },
    UnableToCopy,
    AutomationObserve,
    AutomationControl,
    SafeMode,
    ConfigurationProblems {
        count: usize,
    },
    StartedBeforeAuri {
        application: &'a str,
    },
    NoAccessibility {
        application: &'a str,
    },
}

#[path = "messages_keys.rs"]
mod keys;
#[path = "messages_samples.rs"]
mod samples;
#[path = "wording.rs"]
mod wording;
pub(crate) use wording::NO_MORE;
pub use wording::text;
