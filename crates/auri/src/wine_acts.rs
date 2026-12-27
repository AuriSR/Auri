//! What Auri does in Windows programs through their host, and what is where
//! on the screen there (`wine/access_act.c`, `wine/access_text.c`): the
//! focus put on an object, the object at a point, the window shown in an X
//! window, where a character of a field is, the character at a point, and
//! text put in a field. Windows gives places on the screen: a Windows
//! program's window lies at the corner of the screen as Auri counts.
use crate::wine_access::{node, parts, Ask, Reader, WineAccess};
use auri_ax::{AxError, AxResult, NodeId, Rect, Rgb, ScreenWindow, TextFormat, TextPosition};

/// A point as the host is asked it, in the item's place: `x` in the low half, `y` in the high.
pub(crate) fn point(x: i32, y: i32) -> i64 {
    (u64::from(x as u32) | (u64::from(y as u32) << 32)) as i64
}

/// How a rich edit control's character is written, as the host read it (`CHARFORMAT2`'s effects, height in
/// twips and `COLORREF`s), as NVDA's format fields of one have it: the size in whole points.
pub(crate) fn format_of(offset: i32, effects: u32, height: i32, color: u32, background: u32, font: String) -> TextFormat {
    const BOLD: u32 = 0x1;
    const ITALIC: u32 = 0x2;
    const UNDERLINE: u32 = 0x4;
    const STRIKEOUT: u32 = 0x8;
    const LINK: u32 = 0x20;
    const SUBSCRIPT: u32 = 0x1_0000;
    const SUPERSCRIPT: u32 = 0x2_0000;
    let rgb = |c: u32| -> Rgb { (c as u8, (c >> 8) as u8, (c >> 16) as u8) };
    TextFormat {
        start: offset,
        end: offset + 1,
        font: (!font.is_empty()).then_some(font),
        size: (height > 0).then(|| (height / 20).to_string()),
        bold: effects & BOLD != 0,
        italic: effects & ITALIC != 0,
        underline: effects & UNDERLINE != 0,
        strikethrough: effects & STRIKEOUT != 0,
        position: if effects & SUBSCRIPT != 0 {
            TextPosition::Subscript
        } else if effects & SUPERSCRIPT != 0 {
            TextPosition::Superscript
        } else {
            TextPosition::Baseline
        },
        color: Some(rgb(color)),
        background: Some(rgb(background)),
        link: effects & LINK != 0,
        ..TextFormat::default()
    }
}

/// The least rectangle that holds both.
pub(crate) fn bounding(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, width: (a.x + a.width).max(b.x + b.width) - x, height: (a.y + a.height).max(b.y + b.height) - y }
}

/// What a question whose object went answers: nothing, rather than an error.
fn gone_is<T>(answer: AxResult<T>, nothing: T) -> AxResult<T> {
    match answer {
        Err(AxError::Gone) => Ok(nothing),
        other => other,
    }
}

/// How long a host is given to tell its window in front itself, once the X server's window in front is one of its
/// programs'.
const FRONT_TOLD_WITHIN: std::time::Duration = std::time::Duration::from_millis(400);

impl WineAccess {
    /// The X server's window in front is one of the Linux process `pid`, which a host serves. Wine makes a window
    /// it is given the focus of the one in front, and the host tells it; where it does not (another prefix's
    /// window had been in front, and Wine's own window in front of this one never changed), its host is asked
    /// for its window in front and its focus, which are told as come there.
    pub async fn x_front(&self, pid: u32) {
        let links = self.links_serving(pid);
        if links.is_empty() {
            return;
        }
        let this = self.activated();
        tokio::time::sleep(FRONT_TOLD_WITHIN).await;
        if self.locked() || self.front().as_ref().and_then(parts).is_some_and(|(l, ..)| links.contains(&l)) {
            return;
        }
        // The prefix's host on each desktop is asked in turn: the window in front is on one of them. Another
        // window come to the front meanwhile is the one in front.
        for link in links {
            if self.activation() != this || self.front_while(link, Some(this)).await {
                return;
            }
        }
    }

    /// The window in front of host `link`'s and its focus, asked for and told as come there; whether it has one.
    #[cfg(test)]
    pub(crate) async fn front_from(&self, link: u32) -> bool {
        self.front_while(link, None).await
    }

    /// [`Self::front_from`], told only while no other window came to the front since activation `this`.
    async fn front_while(&self, link: u32, this: Option<u64>) -> bool {
        let Ok(body) = self.ask_link(link, Ask::Foreground, 0, 0).await else { return false };
        let mut r = Reader(&body);
        let Some(((window, _), pid)) = r.object().zip(r.u32()) else { return false };
        if this.is_some_and(|this| self.activation() != this) {
            return true;
        }
        let front = node(link, pid, window, 0);
        self.came_to_front(front.clone());
        if let Ok(Some(focus)) = self.focused_within(&front).await {
            self.tell(auri_ax::EventKind::FocusGained(focus));
        }
        true
    }

    /// Where on the screen Windows' places of `node` start: the corner of the virtual desktop of Wine's it is in,
    /// which its host names and the X server places; the screen's own corner elsewhere.
    pub async fn screen_corner(&self, node: &NodeId) -> (i32, i32) {
        let Some((link, _, window, _)) = parts(node) else { return (0, 0) };
        let Ok(body) = self.ask_link(link, Ask::Desktop, window, 0).await else { return (0, 0) };
        let Some(desktop) = Reader(&body).u64().and_then(|w| u32::try_from(w).ok()).filter(|w| *w != 0) else { return (0, 0) };
        tokio::task::spawn_blocking(move || crate::x11_windows::corner_of(desktop)).await.ok().flatten().unwrap_or((0, 0))
    }

    pub async fn grab_focus(&self, node: &NodeId) -> AxResult<bool> {
        gone_is(self.ask(node, Ask::GrabFocus).await.map(|_| true), false)
    }

    /// The object of the window `root` is in at a point of the screen.
    pub async fn object_at(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        let (link, pid, window, _) = parts(root).ok_or(AxError::Gone)?;
        let body = self.ask_link(link, Ask::At, window, point(x, y)).await?;
        let mut r = Reader(&body);
        // The process of the window found: in a virtual desktop, not the desktop's.
        Ok(r.object().map(|(window, item)| node(link, r.u32().unwrap_or(pid), window, item)))
    }

    /// The window of a Windows program shown in the X window `window`, and where it lies (the corner of the
    /// screen); `None` when no host serves its process or it shows none.
    pub async fn window_at(&self, window: &ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        // Each host serving the process (one a virtual desktop) is asked; one that cannot answer leaves the others.
        let mut failed = None;
        for link in window.pid.map(|pid| self.links_serving(pid)).unwrap_or_default() {
            let body = match gone_is(self.ask_link(link, Ask::XWindow, u64::from(window.id), 0).await.map(Some), None) {
                Ok(body) => body,
                Err(e) => {
                    failed.get_or_insert(e);
                    continue;
                }
            };
            let mut r = Reader(body.as_deref().unwrap_or_default());
            let Some((pid, (shown, item))) = r.u32().zip(r.object()) else { continue };
            // A virtual desktop's windows lie where it does; others' places are the screen's.
            let corner = if r.u8() == Some(1) { (window.area.x, window.area.y) } else { (0, 0) };
            return Ok(Some((node(link, pid, shown, item), corner)));
        }
        failed.map_or(Ok(None), Err)
    }

    /// What a question about the text of `node` that the host could not answer means: an object with no text
    /// (an item, a button) has none to ask about; a field, none there.
    async fn text_failed(&self, node: &NodeId, failed: AxError) -> AxError {
        let has_text = failed == AxError::Gone && self.ask(node, Ask::Text).await.is_ok();
        match failed {
            AxError::Gone if !has_text => AxError::NotSupported,
            other => other,
        }
    }

    pub async fn character_extents(&self, node: &NodeId, offset: i32) -> AxResult<Rect> {
        let body = match self.ask_text(node, Ask::CharacterArea, i64::from(offset.max(0)), &[]).await {
            Ok(body) => body,
            Err(e) => return Err(self.text_failed(node, e).await),
        };
        let mut r = Reader(&body);
        let mut number = || r.u32().map(|n| n as i32).ok_or(AxError::Gone);
        Ok(Rect { x: number()?, y: number()?, width: number()?, height: number()? })
    }

    /// The area of the characters from `start` to `end`: from where the first is to where the last is.
    pub async fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> AxResult<Rect> {
        let first = self.character_extents(node, start).await?;
        if end - 1 <= start {
            return Ok(first);
        }
        Ok(match self.character_extents(node, end - 1).await {
            Ok(last) => bounding(first, last),
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => first,
        })
    }

    pub async fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        match self.ask_text(node, Ask::OffsetAt, point(x, y), &[]).await {
            Ok(body) => Reader(&body).u32().and_then(|o| i32::try_from(o).ok()).ok_or(AxError::Gone),
            // A field with no character at the point.
            Err(e) => match self.text_failed(node, e).await {
                AxError::Gone => Ok(-1),
                other => Err(other),
            },
        }
    }

    /// How the text of a rich edit control is written at `offset`; a plain edit control's has no formatting.
    pub async fn text_format(&self, node: &NodeId, offset: i32) -> AxResult<TextFormat> {
        let body = match self.ask_text(node, Ask::Format, i64::from(offset.max(0)), &[]).await {
            Ok(body) => body,
            Err(AxError::Gone) => return Err(AxError::NotSupported),
            Err(e) => return Err(e),
        };
        let mut r = Reader(&body);
        let (effects, height, color, background) = (r.u32(), r.i32(), r.u32(), r.u32());
        let (Some(effects), Some(height), Some(color), Some(background), Some(font)) = (effects, height, color, background, r.text()) else {
            return Err(AxError::Gone);
        };
        Ok(format_of(offset.max(0), effects, height, color, background, font))
    }

    /// Text put in a field at `offset`, as typed there: false of a field that cannot be written in.
    pub async fn insert_text(&self, node: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        // The host takes at most this much with a request (and the offset).
        if text.is_empty() || text.len() > 4096 - 8 {
            return Ok(false);
        }
        let asked = self.ask_text(node, Ask::Insert, i64::from(offset.max(0)), text.as_bytes()).await;
        gone_is(asked.map(|_| true), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_asked_in_halves_of_the_items_place() {
        assert_eq!(point(10, 20), 10 | (20 << 32));
        // Left of or above the screen's corner: each half is the point's own.
        let asked = point(-5, 7) as u64;
        assert_eq!(((asked & 0xffff_ffff) as u32 as i32, (asked >> 32) as u32 as i32), (-5, 7));
    }

    #[test]
    fn a_rich_edit_controls_format_is_nvdas() {
        // Bold, underlined, superscript, 11.5 points (230 twips), red on white, as Windows gives them.
        let format = format_of(4, 0x1 | 0x4 | 0x2_0000, 230, 0x0000_00ff, 0x00ff_ffff, "Arial".into());
        assert_eq!((format.start, format.end), (4, 5));
        assert_eq!((format.font.as_deref(), format.size.as_deref()), (Some("Arial"), Some("11")));
        assert!(format.bold && format.underline && !format.italic && !format.strikethrough && !format.link);
        assert_eq!(format.position, TextPosition::Superscript);
        assert_eq!((format.color, format.background), (Some((255, 0, 0)), Some((255, 255, 255))));
    }

    #[test]
    fn a_range_spans_its_first_and_last_characters() {
        let first = Rect { x: 10, y: 20, width: 8, height: 16 };
        assert_eq!(bounding(first, Rect { x: 50, y: 20, width: 6, height: 16 }), Rect { x: 10, y: 20, width: 46, height: 16 });
        // Its last character on the line below, further left.
        assert_eq!(bounding(first, Rect { x: 2, y: 36, width: 8, height: 16 }), Rect { x: 2, y: 20, width: 16, height: 32 });
    }
}
