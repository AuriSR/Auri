//! Konsole, and the terminals of it that other programs of KDE have in their
//! windows (Kate, Dolphin).
//!
//! What such a terminal tells screen readers is of little use. Its text is
//! the first screen of all that was ever written in it, and stays that when
//! the terminal scrolls. Its rows are cut off where they end, while the caret
//! and the places of its characters are counted in the cells of whole rows,
//! and the places are those in the terminal, not in its window.
//!
//! The program offers the rows it shows on the session bus as well. The text
//! is put together from these, with the caret where the terminal says it is,
//! and every question about the text is answered from that. Where the rows
//! are not offered, the terminal is read as any other. A program that does
//! not answer in time on the session bus hangs, and is asked nothing more
//! for a while on the accessibility bus either: it is the same program.

use super::geometry::COORD_WINDOW;
use super::*;
use auri_ax::{Rect, TextState};
use unicode_width::UnicodeWidthChar;
use zbus::Connection;

/// The raw role of a terminal.
const TERMINAL: u32 = 60;
/// Rows and columns of a terminal at most: more is nonsense.
const MOST: usize = 1000;
/// Windows of one program looked at.
const MOST_WINDOWS: usize = 32;

/// What is known beside the terminals themselves.
#[derive(Default)]
pub(super) struct Konsole {
    /// The session bus, once a terminal was asked about.
    session: tokio::sync::OnceCell<Connection>,
    /// The object asked about last, and whether it is such a terminal.
    asked: Mutex<Option<(NodeId, bool)>>,
}

impl Konsole {
    /// The accessibility bus is another one now: no object from before is one there.
    pub(super) fn forget(&self) {
        *self.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

/// What a terminal shows.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Screen {
    text: String,
    /// How many characters lie before each row.
    starts: Vec<usize>,
    columns: usize,
    caret: usize,
}

/// How many columns the first `characters` of a row take.
fn columns_of(row: &str, characters: usize) -> usize {
    let within: usize = row.chars().take(characters).map(|c| c.width().unwrap_or(0)).sum();
    within + characters.saturating_sub(row.chars().count())
}

/// How many characters of a row lie before a column.
fn characters_before(row: &str, column: usize) -> usize {
    let mut at = 0;
    row.chars()
        .take_while(|c| {
            at += c.width().unwrap_or(0);
            at <= column
        })
        .count()
}

impl Screen {
    /// The screen that shows `rows`, of `cells` cells in all, with the caret in the cell `caret`.
    fn of(mut rows: Vec<String>, cells: usize, caret: usize) -> Option<Screen> {
        let columns = cells.checked_div(rows.len()).filter(|columns| (1..=MOST).contains(columns))?;
        if rows.len() > MOST || !cells.is_multiple_of(rows.len()) {
            return None;
        }
        let (row, column) = (caret / columns, caret % columns);
        // The caret stands behind the end of its row: the blanks between are part of the text.
        let missing = rows.get(row).map_or(0, |r| column.saturating_sub(columns_of(r, r.chars().count())));
        if let Some(row) = rows.get_mut(row) {
            row.extend(std::iter::repeat_n(' ', missing));
        }
        let mut starts = Vec::with_capacity(rows.len());
        let mut length = 0;
        for row in &rows {
            starts.push(length);
            length += row.chars().count() + 1;
        }
        let caret = rows.get(row).map_or(length - 1, |r| starts[row] + characters_before(r, column));
        Some(Screen { text: rows.join("\n"), starts, columns, caret })
    }

    fn row(&self, row: usize) -> &str {
        self.text.split('\n').nth(row).unwrap_or_default()
    }

    /// The row and the column of a character.
    fn cell(&self, offset: usize) -> (usize, usize) {
        let row = self.starts.partition_point(|start| *start <= offset).saturating_sub(1);
        (row, columns_of(self.row(row), offset - self.starts[row]))
    }

    pub(super) fn state(&self) -> TextState {
        TextState { caret: self.caret as i32, length: self.text.chars().count() as i32, selection: None }
    }

    /// The characters `start..end`; to the end of the text when `end` is negative.
    pub(super) fn range(&self, start: i32, end: i32) -> String {
        let end = usize::try_from(end).unwrap_or(usize::MAX);
        auri_text::slice(&self.text, start.max(0) as usize, end).to_string()
    }

    /// The row a character is in.
    pub(super) fn line(&self, offset: i32) -> (i32, i32) {
        let line = auri_text::paragraph_at(&self.text, offset.max(0) as usize);
        (line.start as i32, line.end as i32)
    }
}

/// Where the cells of a terminal are in its window.
struct Cells {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

impl Cells {
    /// The terminal takes `whole`, one cell the size of `cell`. Its cells
    /// stand in the middle of what is left beside the scroll bar, which is
    /// less than a cell more than they need.
    fn of(whole: Rect, cell: Rect, screen: &Screen) -> Cells {
        let margin = |whole: i32, cells: usize, size: i32| (whole.saturating_sub((cells as i32).saturating_mul(size)) / 2).clamp(0, size / 2);
        Cells {
            left: whole.x.saturating_add(margin(whole.width, screen.columns, cell.width)),
            top: whole.y.saturating_add(margin(whole.height, screen.starts.len(), cell.height)),
            width: cell.width,
            height: cell.height,
        }
    }

    fn rect(&self, (row, column): (usize, usize)) -> Rect {
        let at = |edge: i32, cells: usize, size: i32| edge.saturating_add((cells as i32).saturating_mul(size));
        Rect::new(at(self.left, column, self.width), at(self.top, row, self.height), self.width, self.height)
    }
}

impl AtspiProvider {
    /// What the terminal `node` shows, when it is one of Konsole's and its program says it.
    pub(super) async fn konsole_screen(&self, node: &NodeId) -> AxResult<Option<Screen>> {
        if !self.is_konsole(node).await {
            return Ok(None);
        }
        // Asked first: a program that hangs, or that is below a lock screen, is asked nothing else.
        let (cells, caret) = tokio::join!(self.int_property(node, "CharacterCount"), self.int_property(node, "CaretOffset"));
        let (cells, caret) = (cells?, caret?);
        let rows = match self.shown_rows(node).await {
            Err(AxError::NotSupported) => {
                tracing::debug!("the rows of a terminal of KDE are not offered");
                return Ok(None);
            }
            rows => rows?,
        };
        Ok(Screen::of(rows, usize::try_from(cells).unwrap_or(0), usize::try_from(caret).unwrap_or(0)))
    }

    async fn is_konsole(&self, node: &NodeId) -> bool {
        if self.known_application(&node.app).is_none_or(|a| a.toolkit != Toolkit::Qt) {
            return false;
        }
        let asked = || self.konsole.asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let known = asked().as_ref().filter(|(n, _)| n == node).map(|(_, is)| *is);
        if let Some(known) = known {
            return known;
        }
        let Ok(role) = self.raw_role(node).await else { return false };
        *asked() = Some((node.clone(), role == TERMINAL));
        role == TERMINAL
    }

    /// The rows shown in the terminal of the program of `node` that the user
    /// is in; `NotSupported` where the program does not offer them.
    async fn shown_rows(&self, node: &NodeId) -> AxResult<Vec<String>> {
        let pid = self.caller.process(&node.app).await.ok_or(AxError::NotSupported)?;
        let program = self.known_application(&node.app).ok_or(AxError::NotSupported)?.name.to_lowercase();
        let name = format!("org.kde.{program}-{pid}");
        // That this bus takes no connection is no fault of the program.
        let connected = tokio::time::timeout(self.caller.timeout, self.konsole.session.get_or_try_init(Connection::session)).await;
        let session = connected.ok().and_then(Result::ok).ok_or(AxError::NotSupported)?;
        let asks = Asks { session, name, application: &node.app, caller: &self.caller };
        let shown = match asks.window().await? {
            Some(window) => asks.call::<_, i32>(&window, "org.kde.konsole.Window", "currentSession", &()).await?.to_string(),
            // Another program than Konsole itself: which of several is shown is not told.
            None => match &asks.children("/Sessions").await?[..] {
                [only] => only.clone(),
                _ => return Err(AxError::NotSupported),
            },
        };
        asks.call(&format!("/Sessions/{shown}"), "org.kde.konsole.Session", "getAllDisplayedTextList", &(false,)).await
    }

    pub(super) async fn konsole_rect(&self, node: &NodeId, screen: &Screen, start: i32, end: Option<i32>) -> AxResult<Rect> {
        let cells = self.konsole_cells(node, screen).await?;
        let first = cells.rect(screen.cell(start.max(0) as usize));
        let Some(last) = end.filter(|end| *end > start + 1).map(|end| cells.rect(screen.cell(end as usize - 1))) else { return Ok(first) };
        let (left, right) = (first.x.min(last.x), first.x.max(last.x));
        let size = |from: i32, to: i32, cell: i32| to.saturating_sub(from).saturating_add(cell);
        Ok(Rect::new(left, first.y, size(left, right, cells.width), size(first.y, last.y, cells.height)))
    }

    pub(super) async fn konsole_offset_at(&self, node: &NodeId, screen: &Screen, x: i32, y: i32) -> AxResult<i32> {
        let cells = self.konsole_cells(node, screen).await?;
        let (row, column) = (y.saturating_sub(cells.top).div_euclid(cells.height), x.saturating_sub(cells.left).div_euclid(cells.width));
        match (usize::try_from(row), usize::try_from(column)) {
            (Ok(row), Ok(column)) if row < screen.starts.len() && column < screen.columns => {
                Ok((screen.starts[row] + characters_before(screen.row(row), column)) as i32)
            }
            _ => Ok(-1),
        }
    }

    async fn konsole_cells(&self, node: &NodeId, screen: &Screen) -> AxResult<Cells> {
        let (whole, cell) = tokio::join!(self.extents(node, COORD_WINDOW), self.character_rect(node, 0));
        let (whole, cell) = (whole?, cell?);
        if cell.width <= 0 || cell.height <= 0 {
            return Err(AxError::NotSupported);
        }
        Ok(Cells::of(whole, cell, screen))
    }
}

/// Questions to one program on the session bus.
struct Asks<'a> {
    session: &'a Connection,
    name: String,
    /// The same program on the accessibility bus, and what asks it there.
    application: &'a str,
    caller: &'a Caller,
}

impl Asks<'_> {
    /// `NotSupported` for every answer but the one asked for, and
    /// `Unresponsive`, which is remembered of the program, for none in time.
    async fn call<B, R>(&self, path: &str, interface: &str, method: &str, body: &B) -> AxResult<R>
    where
        B: serde::Serialize + zbus::wire::DynamicType + Sync,
        R: serde::de::DeserializeOwned + zbus::Type,
    {
        let asked = self.session.call_method(Some(self.name.as_str()), path, Some(interface), method, body);
        let Ok(answer) = tokio::time::timeout(self.caller.timeout, asked).await else {
            self.caller.missed(self.application, method);
            return Err(AxError::Unresponsive);
        };
        answer.ok().and_then(|answer| answer.body().deserialize().ok()).ok_or(AxError::NotSupported)
    }

    /// The names of the objects right below `path`.
    async fn children(&self, path: &str) -> AxResult<Vec<String>> {
        let xml: String = self.call(path, "org.freedesktop.DBus.Introspectable", "Introspect", &()).await?;
        let names = xml.split("<node name=\"").skip(1).filter_map(|rest| rest.split('"').next());
        Ok(names.filter(|n| n.bytes().all(|b| b.is_ascii_digit())).take(MOST_WINDOWS).map(str::to_string).collect())
    }

    /// The window of Konsole the user is in; `None` where the program does not tell.
    async fn window(&self) -> AxResult<Option<String>> {
        match self.active_window().await {
            Err(AxError::NotSupported) => Ok(None),
            told => told,
        }
    }

    async fn active_window(&self) -> AxResult<Option<String>> {
        let windows = self.children("/Windows").await?;
        let path = |number: &String| format!("/Windows/{number}");
        if let [only] = &windows[..] {
            return Ok(Some(path(only)));
        }
        // Which one is active is told by another object, whose number is
        // the same as long as no window was closed before the last was opened.
        for number in &windows {
            let window = format!("/konsole/MainWindow_{number}");
            let active: zbus::OwnedVariant =
                self.call(&window, "org.freedesktop.DBus.Properties", "Get", &("org.qtproject.Qt.QWidget", "isActiveWindow")).await?;
            if bool::try_from(active) == Ok(true) {
                return Ok(Some(path(number)));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "konsole_tests.rs"]
mod tests;
