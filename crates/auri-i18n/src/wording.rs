//! The words of every message, in each language.

use super::*;
use crate::catalog::get;
use crate::{context, count, say};

#[path = "wording_addons.rs"]
mod addons;
#[path = "wording_cursor.rs"]
mod cursor;
#[path = "wording_notifications.rs"]
mod notifications;
#[path = "wording_toggles.rs"]
mod toggles;

/// What is said where no further element of a kind is found: its name in
/// the commands, then for the next and the previous one.
pub(crate) const NO_MORE: &[(&str, &str, &str)] = &[
    ("heading", "No next heading", "No previous heading"),
    ("link", "No next link", "No previous link"),
    ("visited-link", "No next visited link", "No previous visited link"),
    ("unvisited-link", "No next unvisited link", "No previous unvisited link"),
    ("button", "No next button", "No previous button"),
    ("form-field", "No next form field", "No previous form field"),
    ("edit", "No next edit field", "No previous edit field"),
    ("check-box", "No next check box", "No previous check box"),
    ("radio-button", "No next radio button", "No previous radio button"),
    ("combo-box", "No next combo box", "No previous combo box"),
    ("list", "No next list", "No previous list"),
    ("list-item", "No next list item", "No previous list item"),
    ("table", "No next table", "No previous table"),
    ("landmark", "No next landmark", "No previous landmark"),
    ("graphic", "No next graphic", "No previous graphic"),
    ("block-quote", "No next block quote", "No previous block quote"),
    ("separator", "No next separator", "No previous separator"),
    ("frame", "No next frame", "No previous frame"),
    ("embedded-object", "No next embedded object", "No previous embedded object"),
    ("annotation", "No next annotation", "No previous annotation"),
    ("error", "No next error", "No previous error"),
    ("slider", "No next slider", "No previous slider"),
    ("article", "No next article", "No previous article"),
    ("grouping", "No next grouping", "No previous grouping"),
    ("tab", "No next tab", "No previous tab"),
    ("figure", "No next figure", "No previous figure"),
    ("menu-item", "No next menu item", "No previous menu item"),
    ("toggle-button", "No next toggle button", "No previous toggle button"),
    ("progress-bar", "No next progress bar", "No previous progress bar"),
    ("math", "No next math formula", "No previous math formula"),
    ("text-paragraph", "No next text paragraph", "No previous text paragraph"),
    ("clickable", "No next clickable element", "No previous clickable element"),
    ("vertical-paragraph", "No next vertically aligned paragraph", "No previous vertically aligned paragraph"),
    ("same-style", "No next same style text", "No previous same style text"),
    ("different-style", "No next different style text", "No previous different style text"),
    ("reference", "No next reference", "No previous reference"),
    ("focusable", "No next element that takes focus", "No previous element that takes focus"),
    ("element", "No next element", "No previous element"),
];

/// What a kind of container is called, as the established Windows screen
/// reader calls it: "list", "block quote", "main landmark".
fn container_name(language: Language, kind: &str) -> String {
    let fixed = |text: &'static str| get(language, text).to_string();
    match kind {
        "landmark-banner" => fixed("banner landmark"),
        "landmark-complementary" => fixed("complementary landmark"),
        "landmark-contentinfo" => fixed("content info landmark"),
        "landmark-main" => fixed("main landmark"),
        "landmark-navigation" => fixed("navigation landmark"),
        "landmark-search" => fixed("search landmark"),
        "landmark-form" => fixed("form landmark"),
        "landmark" => fixed("landmark"),
        "list" => fixed("list"),
        "list-item" => fixed("list item"),
        "table" => fixed("table"),
        "region" => fixed("region"),
        "form" => fixed("form"),
        "block-quote" => fixed("block quote"),
        "article" => fixed("article"),
        "figure" => fixed("figure"),
        "caption" => fixed("caption"),
        "frame" => fixed("frame"),
        "grouping" => fixed("grouping"),
        "tool-bar" => fixed("tool bar"),
        "menu-bar" => fixed("menu bar"),
        "menu" => fixed("menu"),
        "edit" => fixed("edit"),
        other => other.to_string(),
    }
}

/// "No next heading", "No previous heading at level 2".
fn no_more(language: Language, element: &str, forward: bool) -> String {
    let fixed = |text: &'static str| get(language, text).to_string();
    match (element.strip_prefix("heading-"), element, forward) {
        (Some(level), _, true) => say!(language, "No next heading at level {level}", level),
        (Some(level), _, false) => say!(language, "No previous heading at level {level}", level),
        (None, "text-after-links", true) => fixed("No more text after a block of links"),
        (None, "text-after-links", false) => fixed("No more text before a block of links"),
        (None, kind, _) => {
            let (_, next, previous) = NO_MORE.iter().find(|(name, _, _)| *name == kind).or(NO_MORE.last()).expect("there are elements");
            fixed(if forward { next } else { previous })
        }
    }
}

/// The message in `language`, complete.
pub fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match *message {
        Ready => fixed("Auri ready"),
        Exiting => fixed("Auri exiting"),
        ConnectionLost => fixed("Accessibility connection lost"),
        ConnectionRestored => fixed("Accessibility connection restored"),
        CapsLock { on: true } => fixed("Caps Lock on"),
        CapsLock { on: false } => fixed("Caps Lock off"),
        NumLock { on: true } => fixed("Num Lock on"),
        NumLock { on: false } => fixed("Num Lock off"),
        ScrollLock { on: true } => fixed("Scroll Lock on"),
        ScrollLock { on: false } => fixed("Scroll Lock off"),
        KeyboardReleased => fixed("Keyboard released. Auri commands are off until Auri is restarted"),
        KeyboardLost => fixed("Auri lost the keyboard. Auri commands are off"),
        KeyboardBack => fixed("Auri commands are on"),
        NotInWayland => fixed("Not available in a Wayland session"),
        GroupNotInWayland { group } => say!(language, "{group} (not available in a Wayland session)", group),
        PassNextKey => fixed("Pass next key through"),
        KeyboardUnavailableInSession => {
            fixed("Auri keyboard commands are not available in this session")
        }
        KeyboardUnavailable => fixed("Auri keyboard commands are not available"),
        UnknownCommand => fixed("Unknown command"),
        NothingToRepeat => fixed("Nothing to repeat"),
        MenuNotAvailable => fixed("The Auri menu is not available in this version"),
        InterfaceNotStarted => fixed("The Auri menu could not be opened"),
        // NVDA's words when one of its questions waits for an answer (blockAction).
        DialogRequiresResponse => {
            fixed("Action unavailable while a dialog requires a response")
        }
        WindowBehind => fixed("The window is open behind other windows. Press Alt+Tab to go to it"),
        NotRestarted => fixed("Auri could not be restarted"),
        DebugMode { file } => say!(language, "Debug mode. What Auri does is written to {file}", file),
        DebugModeWithoutFile => fixed("Debug mode, but the log could not be saved in a file"),
        // NVDA's words when the synthesizer chosen cannot be loaded, and those of its Turkish catalog.
        SynthesizerNotLoaded { name } => say!(language, "Could not load the {name} synthesizer.", name),
        // NVDA's words and those of its Turkish catalog.
        SpeechViewerEnabled => fixed("speech viewer enabled"),
        SpeechViewerDisabled => fixed("speech viewer disabled"),
        SecureContext => fixed("Action unavailable in secure context"),
        AddonNotRunning | AddonFailed { .. } => addons::text(language, message),
        NoNotifications | NotificationsTop | NotificationsBottom | Ago { .. } | NotificationsCount { .. } => notifications::text(language, message),
        ConfigurationReset => fixed("Configuration restored to factory defaults"),
        CommandNotAvailable => fixed("That command is not available in this version"),
        NotResponding { application: Some(name) } => say!(language, "{name} is not responding", name),
        NotResponding { application: None } => fixed("Application is not responding"),
        ApplicationNotResponding => fixed("The application is not responding"),
        NoTitle => fixed("No title"),
        NoStatusBar => fixed("No status bar found"),
        StatusBarEmpty => fixed("The status bar is empty"),
        NoName => fixed("No name"),
        Copied => fixed("Copied to clipboard"),
        ClipboardUnavailable => fixed("The clipboard is not available"),
        NoFocus => fixed("No focus"),
        Blank => fixed("blank"),
        Hidden => fixed("hidden"),
        HiddenCount { count } => count!(language, count, "hidden, 1 character", "hidden, {count} characters"),
        Inserted { count } => count!(language, count, "1 character inserted", "{count} characters inserted"),
        Deleted { count } => count!(language, count, "1 character deleted", "{count} characters deleted"),
        Selected { text } => say!(language, "{text} selected", text),
        Unselected { text } => say!(language, "{text} unselected", text),
        BlankSelected => fixed("blank selected"),
        BlankUnselected => fixed("blank unselected"),
        CountSelected { count } => count!(language, count, "1 character selected", "{count} characters selected"),
        CountUnselected { count } => count!(language, count, "1 character unselected", "{count} characters unselected"),
        SelectionIs { text } => say!(language, "selected {text}", text),
        SelectionIsBlank => fixed("selected blank"),
        Percent { value } => say!(language, "{value} percent", value),
        BrowseMode => fixed("Browse mode"),
        FocusMode => fixed("Focus mode"),
        NotInDocument => fixed("Not in a document"),
        NotInTableCell => fixed("Not in a table cell"),
        EdgeOfTable => fixed("Edge of table"),
        Row { number } => say!(language, "row {number}", number),
        Column { number } => say!(language, "column {number}", number),
        ThroughRow { last } => say!(language, context!("row", "through {last}"), last),
        ThroughColumn { last } => say!(language, context!("column", "through {last}"), last),
        ThroughRowColumn { row, column } => say!(language, "through row {row} column {column}", row, column),
        TableSize { rows, columns } => say!(
            language,
            "with {rows} and {columns}",
            rows = count!(language, rows, "1 row", "{count} rows"),
            columns = count!(language, columns, "1 column", "{count} columns")
        ),
        NothingToActivate => fixed("Nothing to activate here"),
        WithItems { count } => count!(language, count, "with 1 item", "with {count} items"),
        NoNext { element } => no_more(language, element, true),
        NoPrevious { element } => no_more(language, element, false),
        NoTextHere => fixed("No text here"),
        NoSelection => fixed("No selection"),
        MoreSelected { count } => say!(language, "more than {count} characters selected", count),
        MoreUnselected { count } => say!(language, "more than {count} characters unselected", count),
        SelectionRemoved => fixed("selection removed"),
        CopiedFirst { count } => say!(language, "Copied the first {count} characters to the clipboard", count),
        SingleLetterNavigation { on: true } => fixed("Single letter navigation on"),
        SingleLetterNavigation { on: false } => fixed("Single letter navigation off"),
        NotInContainer => fixed("Not in a container"),
        Bottom => fixed("Bottom"),
        // Text to edit says, where it is entered, that it has more than one line.
        Container { kind: "edit" } => fixed("edit multi line"),
        Container { kind } => container_name(language, kind),
        OutOf { kind } => say!(language, "out of {container}", container = container_name(language, kind)),
        Clickable => fixed("clickable"),
        ScreenLayout { on: true } => fixed("Use screen layout on"),
        ScreenLayout { on: false } => fixed("Use screen layout off"),
        ElementsList => fixed("Elements list"),
        ElementsKind { kind, count } => {
            let kind = match kind {
                "link" => fixed("Links"),
                "heading" => fixed("Headings"),
                "form-field" => fixed("Form fields"),
                "button" => fixed("Buttons"),
                "annotation" => fixed("Annotations"),
                "error" => fixed("Errors"),
                _ => fixed("Landmarks"),
            };
            match count {
                0 => say!(language, "{kind}, no items", kind),
                count => count!(language, count, "{kind}, 1 item", "{kind}, {count} items", kind),
            }
        }
        NoItems => fixed("No items"),
        FindPrompt => fixed("Type the text you wish to find"),
        NotFound { text } => say!(language, "text \"{text}\" not found", text),
        NotSupportedInDocument => fixed("Not supported in this document"),
        NoLongDescription => fixed("No long description"),
        Actions { count } => count!(language, count, "1 action", "{count} actions"),
        NotificationActions => fixed("Notification actions"),
        // NVDA's words.
        NoActions => fixed("No action"),
        ActionGone => fixed("Action no longer available"),
        NoDetails => fixed("No additional details"),
        // The words of the Touch Cursor and the Auri Cursor.
        TouchCursor => fixed("touch cursor"),
        PcCursor => fixed("PC cursor"),
        TouchCursorUnavailable => fixed("touch cursor not available"),
        CannotActivate => fixed("cannot activate"),
        NoNextElement => fixed("no next"),
        NoPreviousElement => fixed("no previous"),
        NoParentElement => fixed("no parent"),
        NoChildElement => fixed("no child"),
        AdvancedNavigation { on: true } => fixed("advanced navigation on"),
        AdvancedNavigation { on: false } => fixed("advanced navigation off"),
        UnnamedElement => fixed("unnamed element"),
        TouchKind { kind } => {
            match kind {
                "region" => fixed("regions"),
                "heading" => fixed("headings"),
                "list-item" => fixed("list items"),
                "button" => fixed("buttons"),
                "link" => fixed("links"),
                "group" => fixed("groups"),
                "landmark" => fixed("landmarks"),
                _ => fixed("form fields"),
            }
        }
        CouldNotRoute => fixed("could not route"),
        ActiveCursor { cursor } => {
            match cursor {
                "browse" => fixed("virtual cursor active"),
                "forms" => fixed("forms mode, PC cursor active"),
                "touch" => fixed("touch cursor active"),
                "touch-advanced" => fixed("touch cursor active, advanced navigation on"),
                _ => fixed("PC cursor active"),
            }
        }
        LayoutTables { on: true } => fixed("layout tables on"),
        LayoutTables { on: false } => fixed("layout tables off"),
        NativeSelectionUnsupported => {
            fixed("Native selection mode unsupported in this browse mode document")
        }
        Beep => fixed("beep"),
        // NVDA's "Speech mode {mode}", with its names of the modes (`speechModes`).
        SpeechMode { mode } => {
            let mode = match mode {
                "off" => fixed(context!("speech mode", "off")),
                "beeps" => fixed(context!("speech mode", "beeps")),
                "on-demand" => fixed(context!("speech mode", "on-demand")),
                _ => fixed(context!("speech mode", "talk")),
            };
            say!(language, "Speech mode {mode}", mode)
        }
        // NVDA's "%s %s": the setting's name ("synth setting") and its value.
        RingSetting { setting, value } => {
            let name = match setting {
                "voice" => fixed(context!("setting", "Voice")),
                "variant" => fixed(context!("setting", "Variant")),
                "rate-boost" => fixed(context!("setting", "Rate boost")),
                "pitch" => fixed(context!("setting", "Pitch")),
                "inflection" => fixed(context!("setting", "Inflection")),
                "volume" => fixed(context!("setting", "Volume")),
                _ => fixed(context!("setting", "Rate")),
            };
            format!("{name} {value}")
        }
        NativeSelectionFailed => fixed("Native selection mode unsupported in this document"),
        NativeSelection { on: true } => fixed("Native app selection mode enabled"),
        NativeSelection { on: false } => fixed("Native app selection mode disabled"),
        SearchStopped => fixed("The search stopped before the end; repeat it to go on"),
        MoreNotListed => fixed("there are more that are not listed"),
        TextCutOff => fixed("the rest of this text is too long to be read here"),
        LoadingDocument => fixed("Loading document..."),
        StillLoading => fixed("Loading"),
        Refreshed => fixed("Refreshed"),
        ReviewNotIn
        | WhiteSpace
        | Top
        | Left
        | Right
        | ReviewMode { .. }
        | NoNextReviewMode
        | NoPreviousReviewMode
        | MoveToFocus
        | MoveToPointer
        | NoContainingObject
        | NoObjectsInside
        | NoNextObject
        | NoPreviousObject
        | NoNavigatorObject
        | Activate
        | NoAction
        | CopiedToClipboard => cursor::text(language, message),
        // NVDA's "Symbol level %s", with its names of the levels (pgettext "symbolLevel").
        NoSynthSettings
        | SleepMode { .. }
        | InputHelp { .. }
        | Time { .. }
        | Date { .. }
        | DefaultVoice
        | NoVariant
        | OnOff { .. }
        | SymbolLevel { .. }
        | CldrReporting { .. }
        | DelayedDescriptions { .. }
        | TypedCharacters { .. }
        | TypedWords { .. }
        | SpeakCommandKeys { .. }
        | DynamicContent { .. }
        | ProgressBarOutput { .. }
        | FollowCaret { .. }
        | FollowFocus { .. }
        | BrailleTethered { .. }
        | SettingNow { .. }
        | AutomaticScrolling { .. }
        | ScrollRate { .. }
        | OrcaAlongside { .. }
        | NotALink
        | LinkNoDestination
        | LinkDestinationUnavailable
        | Graphic
        | LinkDestinationTitle { .. }
        | PowerUnknown
        | NoSystemBattery
        | PluggedIn
        | Unplugged
        | BatteryLeft { .. }
        | NoClipboardText
        | ClipboardTooLong { .. }
        | NothingToReview
        | ReviewPartial
        | ReviewCopied
        | ReviewAppended
        | LocationUnchanged
        | Unicode { .. } => toggles::text(language, message),
        StartMarked | NoStartMarker | PressTwiceToCopy | NoTextToCopy | CannotSelectText | CannotSelectFromBraille | SelectionNotSupported | SimpleReviewMode { .. } => cursor::text(language, message),
        NoLocation | ObjectEdges { .. } | TextLocation { .. } | TextPercent { .. } | CopiedText { .. } | UnableToCopy => cursor::text(language, message),
        LeftClick | RightClick | PointerUnavailable => cursor::text(language, message),
        AutomationObserve => {
            fixed("Automation is on: programs may read what Auri says")
        }
        AutomationControl => fixed("Automation is on: programs may control Auri"),
        SafeMode => {
            fixed("Auri started in safe mode: the configuration file was not read")
        }
        ConfigurationProblems { count } => count!(
            language,
            count,
            "The configuration file has 1 problem. Run auri config check to hear it",
            "The configuration file has {count} problems. Run auri config check to hear them"
        ),
        StartedBeforeAuri { application } => say!(language, "{application} is not accessible because it was started before Auri. Close it and start it again.", application),
        NoAccessibility { application } => say!(language, "{application} does not provide accessibility information.", application),
    }
}
