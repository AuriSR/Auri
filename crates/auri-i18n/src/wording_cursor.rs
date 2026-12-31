//! The words of the messages of NVDA's review cursor that came with its
//! start marker, its simple review mode and its reports of locations: in
//! NVDA's words, the Turkish of its catalog. And those of the clicks made
//! where the cursor is.

use super::*;
use crate::catalog::get;
use crate::{count, say};

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match *message {
        LeftClick => fixed("Left click"),
        RightClick => fixed("Right click"),
        PointerUnavailable => fixed("The pointer cannot be used here"),
        StartMarked => fixed("Start marked"),
        NoStartMarker => fixed("No start marker set"),
        PressTwiceToCopy => fixed("Press twice to copy or reset the start marker"),
        NoTextToCopy => fixed("No text to copy"),
        CannotSelectText => fixed("Can't select text, press twice to copy"),
        CannotSelectFromBraille => fixed("Cannot select from braille routing keys"),
        SelectionNotSupported => fixed("Selection not supported here"),
        SimpleReviewMode { on: true } => fixed("Simple review mode on"),
        SimpleReviewMode { on: false } => fixed("Simple review mode off"),
        NoLocation => fixed("No location information"),
        ObjectEdges { left, top, width, height } => say!(language, "Object edges positioned {left} percent from left edge of screen, {top} percent from top edge of screen, width is {width} percent of screen, height is {height} percent of screen", left, top, width, height),
        TextLocation { percent, x, y } => say!(language, "{percent}%, at {x}, {y}", percent, x, y),
        TextPercent { percent } => say!(language, "{percent}%", percent),
        // NVDA's ui.reportTextCopiedToClipboard: a long text by its length.
        CopiedText { text } => {
            let count = text.chars().count();
            let said = if count < 1024 { text.to_string() } else { count!(language, count, "1 character", "{count} characters") };
            say!(language, "Copied to clipboard: {said}", said)
        }
        UnableToCopy => fixed("Unable to copy"),
        // The Auri Cursor (NVDA's review cursor): the words of NVDA's Turkish catalog, Orca's where NVDA has none.
        ReviewNotIn => fixed("Nothing was read with the Auri cursor."),
        WhiteSpace => fixed("white space"),
        Top => fixed("Top"),
        Left => fixed("Left"),
        Right => fixed("Right"),
        ReviewMode { mode } => {
            match mode {
                "document" => fixed("Document review"),
                "screen" => fixed("Screen review"),
                _ => fixed("Object review"),
            }
        }
        NoNextReviewMode => fixed("No next review mode"),
        NoPreviousReviewMode => fixed("No previous review mode"),
        MoveToFocus => fixed("Move to focus"),
        MoveToPointer => fixed("Move navigator object to mouse"),
        // NVDA's object navigation, in the words of its Turkish catalog.
        NoContainingObject => fixed("No containing object"),
        NoObjectsInside => fixed("No objects inside"),
        NoNextObject => fixed("No next"),
        NoPreviousObject => fixed("No previous"),
        NoNavigatorObject => fixed("No navigator object"),
        Activate => fixed("Activate"),
        NoAction => fixed("No action"),
        CopiedToClipboard => fixed("Copied to clipboard"),
        _ => String::new(),
    }
}
