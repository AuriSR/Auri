//! Auri's toolkit-neutral accessibility object model.
//!
//! Everything above the platform layer is written against these types:
//! node identity, normalized roles and states, immutable snapshots, normalized
//! events, the provider trait, and the quirk records that repair known toolkit
//! defects before any rule sees the data. This crate performs no I/O.

mod browse;
mod event;
mod geometry;
mod items;
mod node;
mod office;
mod provider;
pub mod quirks;
mod role;
mod snapshot;
mod state;
mod text;

pub use browse::{is_icon, only_icons, Cell, Inline, PagePart, PieceText, StyleRun, Target, TextPlace, TextStyle, OBJECT_CHAR};
pub use event::{AxEvent, EventKind, ChangedText};
pub use geometry::{Outline, Pointed, PointedAt, PointedTop, PointerAction, PointerButton, PointerInWindow, Rect, ScreenWindow};
pub use items::{ItemList, Pressed, Went};
pub use node::NodeId;
pub use office::{
    cell_address, column_letters, Alignment, Comment, DocumentPlace, Embedded, Floating, InputLine, LineSpacing, ListItem, MarkKind, OfficeKind,
    Rgb, SheetSelection, SpellingError, TextFormat, TextMark, TextPosition,
};
pub use provider::{AxError, AxResult, Provider};
pub use role::Role;
pub use snapshot::{written_to_be_heard, Current, Details, NameSource, Protection, Snapshot, Sort, Toolkit, Value};
pub use state::{State, StateSet};
pub use text::{TextSpan, TextState, TextUnit};
