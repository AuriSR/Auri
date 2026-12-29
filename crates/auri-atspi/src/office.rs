//! What office documents say beyond what every object says, as LibreOffice
//! (and toolkits that name text attributes the same way) says it: how text
//! is formatted, where the caret of a document is, what is selected in a
//! spreadsheet, the line of a spreadsheet's window with the formula of the
//! current cell, comments, and the error a spelling checker's window shows.

use super::document::{IFACE_TABLE, IFACE_TABLE_CELL};
use super::*;
use auri_ax::{Alignment, DocumentPlace, LineSpacing, SheetSelection, TextFormat, TextPosition};
use futures_util::future::join_all;

/// Rows or columns selected whole that are listed one by one.
const MAX_LISTED_LINES: i32 = 512;
/// Children of a document asked for its slide title, and objects inside a comment.
pub(super) const MAX_SMALL_CHILDREN: i32 = 64;
/// Characters of a comment, a title, a line that are kept.
const MAX_OFFICE_TEXT: usize = 2000;
/// Links of one paragraph looked at for whether the caret is in one.
const MAX_LINKS: i32 = 32;

/// True for the name LibreOffice gives its application on the bus (with
/// GTK, and with Qt).
pub(super) fn is_libreoffice(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    name == "soffice" || name == "soffice.bin" || name.starts_with("libreoffice")
}

/// The kind of an office document, by the platform's role.
pub(super) fn kind_of(raw_role: u32) -> Option<auri_ax::OfficeKind> {
    match raw_role {
        92 => Some(auri_ax::OfficeKind::Spreadsheet),
        93 => Some(auri_ax::OfficeKind::Presentation),
        94 => Some(auri_ax::OfficeKind::Text),
        _ => None,
    }
}

/// True for what a walk for the focus passes over in LibreOffice: its menus,
/// menu bars and status bar hold hundreds of objects, and never the focus
/// when it is looked for. Its tool bars, the same for a document's search.
pub(super) fn passed_over(raw_role: u32) -> bool {
    matches!(raw_role, 33 | 34 | 54)
}

/// True for what a walk for the focus looks into last in LibreOffice: its
/// tool bars, which hold the focus only now and then (its Find bar).
pub(super) fn looked_at_last(raw_role: u32) -> bool {
    raw_role == 63
}

/// True for the role of the box LibreOffice puts around the input line of a
/// spreadsheet. It says that it is gone as long as it stands there: the
/// line in it, which can have the focus, would be in no window. What really
/// went, LibreOffice takes off the bus.
pub(super) fn stands_though_defunct(raw_role: u32) -> bool {
    raw_role == super::document::raw::PANEL
}

/// What an object of LibreOffice says beyond what every object says: a
/// cell's address, formula and comment, and a document's name without the
/// address of its file.
pub(super) fn libreoffice_snapshot(s: &mut Snapshot, attributes: &HashMap<String, String>) {
    cell_attributes(s, attributes);
    // A paragraph written as a quotation is one of the text like any other.
    if s.role == Some(Role::from_atspi(super::document::raw::BLOCK_QUOTE, false)) {
        s.role = Some(Role::Paragraph);
        s.page_part = Some(auri_ax::PagePart::BlockQuote);
    }
    if s.office_kind.is_some() {
        s.name = document_name(&s.name);
    }
}

/// Fill in what a cell of a LibreOffice spreadsheet says of itself in its
/// attributes: its address, its formula, and the comment on it. A cell of a
/// text document's table says it holds an empty formula: that is none.
fn cell_attributes(s: &mut Snapshot, attributes: &HashMap<String, String>) {
    let get = |key: &str| attributes.get(key).map(|v| unescape(v)).filter(|v| !v.trim().is_empty());
    if let (Some(column), Some(row)) = (get("colindextext"), get("rowindextext")) {
        s.coordinates = Some(format!("{}{}", column.trim(), row.trim()));
    }
    s.formula = get("Formula");
    s.note = get("Note").map(|v| v.trim().to_string());
}

/// The name of a document of LibreOffice, which may be the address of its
/// file in full ("file:///home/me/sales.ods - LibreOffice Spreadsheets"):
/// the file's own name stays.
fn document_name(name: &str) -> String {
    let Some(rest) = name.strip_prefix("file://") else { return name.to_string() };
    let (path, after) = match rest.find(" - ") {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let file = path.rsplit('/').next().unwrap_or(path);
    format!("{}{after}", percent_decoded(file))
}

/// `%20` and the like, as the characters they stand for.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).and_then(|b| hex(*b)), bytes.get(i + 2).and_then(|b| hex(*b))) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// True for a font weight that is bold.
pub(in crate::provider) fn is_bold(weight: &str) -> bool {
    weight.parse::<u32>().is_ok_and(|w| w >= 600) || matches!(weight.to_ascii_lowercase().as_str(), "bold" | "heavy" | "ultrabold")
}

/// An attribute's value as LibreOffice escapes it (`\:`, `\;`, `\\`): the
/// character itself. A lone backslash at the end, where the platform cut
/// the value at a colon, is dropped.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// A color as the platform writes it, "r,g,b", in eight bits a channel or
/// in sixteen (GTK).
pub(super) fn rgb(value: &str) -> Option<auri_ax::Rgb> {
    // "r,g,b", or as browsers write it, "rgb(r, g, b)" and "rgba(r, g, b, a)".
    let inner = value.trim();
    let inner = inner.strip_prefix("rgba(").or_else(|| inner.strip_prefix("rgb(")).map_or(inner, |rest| rest.trim_end_matches(')'));
    let parts: Vec<u32> = inner.split(',').take(3).map(|p| p.trim().parse::<u32>()).collect::<Result<_, _>>().ok()?;
    let [r, g, b] = parts.as_slice() else { return None };
    let wide = *r > 255 || *g > 255 || *b > 255;
    let channel = |v: u32| if wide { (v >> 8).min(255) as u8 } else { v.min(255) as u8 };
    Some((channel(*r), channel(*g), channel(*b)))
}

/// A size in points as the platform writes it: "12", "12pt", or Pango units.
fn points(value: &str) -> Option<String> {
    let value = value.trim().trim_end_matches("pt").trim();
    let number: f64 = value.parse().ok()?;
    let number = if number >= 1024.0 { number / 1024.0 } else { number };
    if number <= 0.0 {
        return None;
    }
    Some(if number.fract() == 0.0 { format!("{number:.0}") } else { format!("{number:.1}") })
}

/// How text with these attributes is formatted.
pub(super) fn format_of(attributes: &HashMap<String, String>) -> TextFormat {
    let get = |names: &[&str]| names.iter().find_map(|n| attributes.get(*n)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let lower = |names: &[&str]| get(names).map(|v| v.to_ascii_lowercase());
    let underline = lower(&["underline", "text-underline-type", "text-underline-style"]);
    let decoration = lower(&["text-decoration"]).unwrap_or_default();
    let invalid = lower(&["invalid"]).unwrap_or_default();
    // A misspelled word is underlined with a wave by some toolkits: that
    // line says the error, and is no underline the writer chose.
    let spelling_error = lower(&["text-spelling"]).is_some_and(|v| v == "misspelled")
        // `true` is a field whose value a page does not take, whatever is written in it.
        || invalid == "spelling"
        || matches!(underline.as_deref(), Some("error" | "spelling"));
    let underline = match underline.as_deref() {
        Some("error" | "spelling" | "grammar") => false,
        Some(u) => !matches!(u, "none" | "false"),
        None => decoration.contains("underline"),
    };
    let strikethrough = match lower(&["strikethrough", "text-line-through-type", "text-line-through-style"]).as_deref() {
        Some(s) => !matches!(s, "none" | "false"),
        None => decoration.contains("line-through"),
    };
    let position = match lower(&["vertical-align", "text-position"]).as_deref() {
        Some("super" | "superscript") => TextPosition::Superscript,
        Some("sub" | "subscript") => TextPosition::Subscript,
        // LibreOffice writes how far the text is raised as a part of the line.
        Some(v) if v.ends_with('%') => match v.trim_end_matches('%').trim().parse::<f32>() {
            Ok(p) if p > 0.0 => TextPosition::Superscript,
            Ok(p) if p < 0.0 => TextPosition::Subscript,
            _ => TextPosition::Baseline,
        },
        _ => match get(&["rise"]).and_then(|v| v.parse::<i32>().ok()) {
            Some(r) if r > 0 => TextPosition::Superscript,
            Some(r) if r < 0 => TextPosition::Subscript,
            _ => TextPosition::Baseline,
        },
    };
    let alignment = match lower(&["justification", "text-align"]).as_deref() {
        Some("left" | "start") => Some(Alignment::Left),
        Some("center") => Some(Alignment::Center),
        Some("right" | "end") => Some(Alignment::Right),
        Some("fill" | "justify") => Some(Alignment::Justify),
        _ => None,
    };
    let line_spacing = get(&["line-height"]).and_then(|v| {
        if let Some(p) = v.strip_suffix('%') {
            p.trim().parse::<f32>().ok().filter(|p| *p > 0.0).map(|p| LineSpacing::Proportional(p.round() as u32))
        } else {
            v.trim_end_matches("pt").trim().parse::<f32>().ok().filter(|p| *p > 0.0).map(LineSpacing::Points)
        }
    });
    // Indents are given in millimetres ("10mm", LibreOffice), or in pixels
    // with how many pixels make a millimetre.
    let ratio = get(&["mm-to-pixel-ratio"]).and_then(|v| v.parse::<f32>().ok()).filter(|r| *r > 0.0);
    let millimetres = |key: &str| {
        let value = get(&[key])?;
        match value.strip_suffix("mm") {
            Some(mm) => mm.trim().parse::<f32>().ok(),
            None => ratio.and_then(|r| value.trim_end_matches("px").trim().parse::<f32>().ok().map(|px| px / r)),
        }
    };
    TextFormat {
        start: 0,
        end: 0,
        font: get(&["family-name", "font-family"]).map(|f| f.trim_matches(['\'', '"']).to_string()).filter(|f| !f.is_empty()),
        size: get(&["size", "font-size"]).and_then(|v| points(&v)),
        bold: is_bold(&get(&["weight", "font-weight"]).unwrap_or_default()),
        italic: matches!(lower(&["style", "font-style"]).as_deref(), Some("italic" | "oblique")),
        underline,
        strikethrough,
        position,
        color: get(&["fg-color", "color"]).and_then(|v| rgb(&v)),
        background: get(&["bg-color", "background-color"]).and_then(|v| rgb(&v)),
        style: get(&["paragraph-style"]),
        alignment,
        line_spacing,
        left_indent: millimetres("left-margin"),
        right_indent: millimetres("right-margin"),
        first_line_indent: millimetres("indent"),
        spelling_error,
        grammar_error: invalid == "grammar",
        link: false,
    }
}

impl AtspiProvider {
    /// How the text of `n` is formatted at `offset`: its attribute run with
    /// the defaults of its paragraph, and whether a link is there.
    pub(in crate::provider) async fn format_at(&self, n: &NodeId, offset: i32) -> AxResult<TextFormat> {
        let c = &self.caller;
        let with_defaults = (offset.max(0), true);
        let (run, link) = tokio::join!(
            c.call::<_, (HashMap<String, String>, i32, i32)>(&n.app, &n.path, IFACE_TEXT, "GetAttributeRun", &with_defaults),
            self.in_link_at(n, offset)
        );
        let (attributes, start, end) = run?;
        let mut format = format_of(&attributes);
        (format.start, format.end) = (start, end);
        format.link = link;
        Ok(format)
    }

    /// Whether the character at `offset` of the text of `n` is in a link: by
    /// where each link of the text starts and ends (LibreOffice answers the
    /// question of which link is at an offset with the first, wherever it is).
    async fn in_link_at(&self, n: &NodeId, offset: i32) -> bool {
        let at = (offset.max(0),);
        if !self.known_libreoffice(&n.app) {
            let index: AxResult<i32> = self.caller.call(&n.app, &n.path, IFACE_HYPERTEXT, "GetLinkIndex", &at).await;
            return index.is_ok_and(|i| i >= 0);
        }
        self.link_ranges(n, MAX_LINKS).await.unwrap_or_default().iter().any(|(_, start, end)| *start <= offset && offset < *end)
    }

    /// Where the caret of an office document is, from the attributes the
    /// document keeps up to date (without saying when they change), and
    /// the title of the slide a presentation shows.
    pub(in crate::provider) async fn place_in_document(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        let attributes = self.attributes(document).await?;
        let number = |key: &str| attributes.get(key).and_then(|v| v.trim().parse::<i32>().ok()).filter(|n| *n >= 1);
        let place = DocumentPlace {
            page: number("page-number"),
            pages: number("total-pages"),
            page_name: attributes.get("page-name").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            line: number("line-number"),
            column: number("column-number"),
            title: None,
        };
        Ok(place)
    }

    /// Where a presentation is, with the title of the slide it shows.
    pub(in crate::provider) async fn slide_place(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        let (place, title) = tokio::join!(self.place_in_document(document), self.slide_title(document));
        Ok(DocumentPlace { title, ..place? })
    }

    /// The text of the title of the slide a presentation shows: the shape
    /// that says it holds the title.
    async fn slide_title(&self, document: &NodeId) -> Option<String> {
        let count: i32 =
            self.caller.property(&document.app, &document.path, IFACE_ACCESSIBLE, "ChildCount").await.ok().and_then(|v| i32::try_from(v).ok())?;
        if count > MAX_SMALL_CHILDREN {
            return None;
        }
        let shapes = self.children(document).await.ok()?;
        let attributes = join_all(shapes.iter().map(|s| self.attributes(s))).await;
        let title =
            shapes.iter().zip(attributes).find(|(_, a)| a.as_ref().is_ok_and(|a| a.get("style").is_some_and(|v| v.trim() == "Title")))?.0.clone();
        let text = self.texts_inside(&title, 2).await;
        (!text.is_empty()).then_some(text)
    }

    /// The texts of the objects inside `n`, a few levels down, joined.
    pub(in crate::provider) async fn texts_inside(&self, n: &NodeId, depth: usize) -> String {
        let mut level = vec![n.clone()];
        let mut texts = Vec::new();
        for _ in 0..depth {
            let children: Vec<NodeId> =
                join_all(level.iter().map(|p| self.children(p))).await.into_iter().filter_map(Result::ok).flatten().take(32).collect();
            if children.is_empty() {
                break;
            }
            let found = join_all(children.iter().map(|c| self.whole_text(c, MAX_OFFICE_TEXT))).await;
            level = Vec::new();
            for (child, text) in children.into_iter().zip(found) {
                match text.map(|(t, _)| t.trim().to_string()).filter(|t| !t.is_empty()) {
                    Some(t) => texts.push(t),
                    None => level.push(child),
                }
            }
        }
        texts.join(" ").chars().take(MAX_OFFICE_TEXT).collect()
    }

    /// What is selected in a spreadsheet's table, in a few questions.
    pub(in crate::provider) async fn selection_of_sheet(&self, table: &NodeId) -> AxResult<SheetSelection> {
        let c = &self.caller;
        let number = |v: AxResult<zbus::OwnedVariant>| v.ok().and_then(|v| i32::try_from(v).ok()).unwrap_or(0);
        let (cells, rows, columns) = tokio::join!(
            c.property(&table.app, &table.path, IFACE_SELECTION, "NSelectedChildren"),
            c.property(&table.app, &table.path, IFACE_TABLE, "NRows"),
            c.property(&table.app, &table.path, IFACE_TABLE, "NColumns"),
        );
        if let Err(AxError::Unresponsive) = cells {
            return Err(AxError::Unresponsive);
        }
        let cells = i64::from(number(cells));
        let mut selection = SheetSelection { cells, table_rows: number(rows), table_columns: number(columns), ..Default::default() };
        // A row selected whole is as many cells as the sheet has columns: the
        // rows (and columns) selected whole, which LibreOffice counts one by
        // one through its million, are asked only when that many cells are.
        let (whole_rows, whole_columns) = tokio::join!(
            async {
                if cells >= i64::from(selection.table_columns.max(1)) {
                    number(c.property(&table.app, &table.path, IFACE_TABLE, "NSelectedRows").await)
                } else {
                    0
                }
            },
            async {
                if cells >= i64::from(selection.table_rows.max(1)) {
                    number(c.property(&table.app, &table.path, IFACE_TABLE, "NSelectedColumns").await)
                } else {
                    0
                }
            },
        );
        (selection.rows, selection.columns) = (whole_rows, whole_columns);
        if cells > 0 {
            let last = i32::try_from(cells - 1).unwrap_or(i32::MAX);
            let (first, last) = tokio::join!(self.selected_place(table, 0), self.selected_place(table, last));
            (selection.first, selection.last) = (first, last);
        }
        let lines = |method: &'static str| async move {
            let listed: AxResult<Vec<i32>> = self.caller.call(&table.app, &table.path, IFACE_TABLE, method, &()).await;
            listed.ok()
        };
        let (listed_rows, listed_columns) = tokio::join!(
            async {
                if (1..=MAX_LISTED_LINES).contains(&selection.rows) {
                    lines("GetSelectedRows").await
                } else {
                    None
                }
            },
            async {
                if (1..=MAX_LISTED_LINES).contains(&selection.columns) {
                    lines("GetSelectedColumns").await
                } else {
                    None
                }
            },
        );
        selection.whole_rows = if selection.rows == 0 { Some(Vec::new()) } else { listed_rows };
        selection.whole_columns = if selection.columns == 0 { Some(Vec::new()) } else { listed_columns };
        Ok(selection)
    }

    /// The row and column of the `index`-th selected cell of a table.
    async fn selected_place(&self, table: &NodeId, index: i32) -> Option<(i32, i32)> {
        let cell: ObjRef = self.caller.call(&table.app, &table.path, IFACE_SELECTION, "GetSelectedChild", &(index,)).await.ok()?;
        let cell = self.node_of(&cell)?;
        let position = self.caller.property(&cell.app, &cell.path, IFACE_TABLE_CELL, "Position").await.ok()?;
        <(i32, i32)>::try_from(position).ok().filter(|(r, c)| *r >= 0 && *c >= 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn libreoffice_attributes_are_read_as_formatting() {
        let f = format_of(&attrs(&[
            ("family-name", "Liberation Serif"),
            ("size", "20"),
            ("weight", "600"),
            ("style", "italic"),
            ("underline", "single"),
            ("text-decoration", "underline"),
            ("fg-color", "255,0,0"),
            ("paragraph-style", "Heading 1"),
            ("justification", "center"),
            ("line-height", "150%"),
            ("mm-to-pixel-ratio", "4"),
            ("left-margin", "10mm"),
            ("indent", "-8"),
        ]));
        assert_eq!(f.font.as_deref(), Some("Liberation Serif"));
        assert_eq!(f.size.as_deref(), Some("20"));
        assert!(f.bold && f.italic && f.underline && !f.strikethrough);
        assert_eq!(f.color, Some((255, 0, 0)));
        assert_eq!(f.style.as_deref(), Some("Heading 1"));
        assert_eq!(f.alignment, Some(Alignment::Center));
        assert_eq!(f.line_spacing, Some(LineSpacing::Proportional(150)));
        assert_eq!(f.left_indent, Some(10.0));
        assert_eq!(f.first_line_indent, Some(-2.0));
    }

    #[test]
    fn a_misspelled_word_is_an_error_and_its_wave_no_underline() {
        assert!(format_of(&attrs(&[("text-spelling", "misspelled")])).spelling_error);
        let gtk = format_of(&attrs(&[("underline", "error")]));
        assert!(gtk.spelling_error && !gtk.underline);
        assert!(format_of(&attrs(&[("invalid", "grammar")])).grammar_error);
    }

    #[test]
    fn raised_and_lowered_text_is_superscript_and_subscript() {
        assert_eq!(format_of(&attrs(&[("vertical-align", "14000%")])).position, TextPosition::Superscript);
        assert_eq!(format_of(&attrs(&[("vertical-align", "-14000%")])).position, TextPosition::Subscript);
        assert_eq!(format_of(&attrs(&[("vertical-align", "baseline")])).position, TextPosition::Baseline);
        assert_eq!(format_of(&attrs(&[("rise", "3000")])).position, TextPosition::Superscript);
    }

    #[test]
    fn colors_of_sixteen_bits_are_brought_to_eight() {
        assert_eq!(rgb("65535,0,32768"), Some((255, 0, 128)));
        assert_eq!(rgb("0,0,128"), Some((0, 0, 128)));
        assert_eq!(rgb("red"), None);
        assert_eq!(rgb("rgb(255, 0, 0)"), Some((255, 0, 0)));
        assert_eq!(rgb("rgba(0, 128, 0, 0.5)"), Some((0, 128, 0)));
    }

    #[test]
    fn a_document_called_by_the_address_of_its_file_is_called_by_its_file() {
        assert_eq!(document_name("file:///tmp/x/My%20sales.ods - LibreOffice Spreadsheets"), "My sales.ods - LibreOffice Spreadsheets");
        assert_eq!(document_name("writer - LibreOffice Document"), "writer - LibreOffice Document");
    }

    #[test]
    fn escaped_values_are_read_as_written_and_a_cut_is_dropped() {
        assert_eq!(unescape(r"SUM(B2\"), "SUM(B2");
        assert_eq!(unescape(r"a\;b\:c"), "a;b:c");
        let mut s = Snapshot::default();
        cell_attributes(&mut s, &attrs(&[("colindextext", "B"), ("rowindextext", "4"), ("Formula", "B2*2"), ("Note", "Cheap pens")]));
        assert_eq!(s.coordinates.as_deref(), Some("B4"));
        assert_eq!(s.formula.as_deref(), Some("B2*2"));
        assert_eq!(s.note.as_deref(), Some("Cheap pens"));
        let mut writer = Snapshot::default();
        cell_attributes(&mut writer, &attrs(&[("Formula", "")]));
        assert_eq!(writer.formula, None);
    }
}
