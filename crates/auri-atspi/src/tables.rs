//! Tables: the cell an object is in, with its place and headers, the cell at
//! a row and column, and the size of a table.

use super::*;

/// Layout tables inside one another that are passed over to find the cell around them.
const MAX_LAYOUT_TABLES_PASSED: usize = 4;

/// True when, after passing over `passed` layout tables inside one another,
/// the cell around the last of them is still looked for.
fn passes_over(passed: usize) -> bool {
    passed <= MAX_LAYOUT_TABLES_PASSED
}

/// The row in the name of a cell of a text document ("B12", and "B12.1.3"
/// for one of those a cell was split into).
fn row_named(name: &str) -> Option<i32> {
    let row = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let end = row.find(|c: char| !c.is_ascii_digit()).unwrap_or(row.len());
    row[..end].parse().ok().filter(|_| row.len() < name.len())
}

/// Tables kept knowing whether the page numbers them; beyond this all are forgotten.
const MAX_NUMBERED_TABLES: usize = 64;

impl AtspiProvider {
    /// The browser's own judgement that a table only lays the page out. A
    /// table whose judgement cannot be had is taken for one of data, unless
    /// its application did not answer.
    pub(super) async fn layout_table(&self, table: &NodeId) -> AxResult<bool> {
        match self.attributes(table).await {
            Ok(attributes) => Ok(attributes.get("layout-guess").is_some_and(|v| v == "true")),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(false),
        }
    }

    /// The cell `node` is or is inside of, as the cell itself tells it. A
    /// cell of a table that only lays the page out is no cell unless
    /// `layout_tables`: the cell around that table is looked for then, as
    /// NVDA passes over layout tables to the table they are in.
    pub(in crate::provider) async fn cell_around(&self, node: &NodeId, layout_tables: bool) -> AxResult<Option<auri_ax::Cell>> {
        use raw::*;
        let c = &self.caller;
        let mut from = node.clone();
        let mut tables_passed = 0;
        let (cell, table, position, row_span, column_span) = loop {
            // The innermost cell: the object itself or the nearest ancestor that is one.
            let mut cur = from.clone();
            let mut cell = None;
            // An item of a tree with columns is a cell of it in one toolkit. An
            // item of a tree that stands inside a real cell (in a page) is not:
            // the cell above it counts.
            let mut item = None;
            for _ in 0..24 {
                match self.raw_role(&cur).await? {
                    TABLE_CELL | COLUMN_HEADER | ROW_HEADER | TABLE_COLUMN_HEADER | TABLE_ROW_HEADER => {
                        cell = Some(cur.clone());
                        break;
                    }
                    TREE_ITEM if item.is_none() => item = Some(cur.clone()),
                    DOCUMENT_FRAME | DOCUMENT_WEB | TABLE | TREE_TABLE => break,
                    _ => {}
                }
                match self.parent_of(&cur).await? {
                    Some(parent) => cur = parent,
                    None => break,
                }
            }
            let Some(cell) = cell.or(item) else { return Ok(None) };
            let (position, row_span, column_span, table) = tokio::join!(
                c.property(&cell.app, &cell.path, IFACE_TABLE_CELL, "Position"),
                c.property(&cell.app, &cell.path, IFACE_TABLE_CELL, "RowSpan"),
                c.property(&cell.app, &cell.path, IFACE_TABLE_CELL, "ColumnSpan"),
                c.property(&cell.app, &cell.path, IFACE_TABLE_CELL, "Table"),
            );
            let table = match table.ok().and_then(|v| ObjRef::try_from(v).ok()).and_then(|r| self.node_of(&r)) {
                Some(t) => t,
                // A cell that does not say which table it is in: the nearest table above it.
                None => match self.table_above(&cell).await? {
                    Some(t) => t,
                    None => return Ok(None),
                },
            };
            if layout_tables || !self.layout_table(&table).await? {
                break (cell, table, position, row_span, column_span);
            }
            tables_passed += 1;
            match self.parent_of(&table).await? {
                Some(above) if passes_over(tables_passed) => from = above,
                _ => return Ok(None),
            }
        };
        let own_position = position.ok().and_then(|v| <(i32, i32)>::try_from(v).ok()).filter(|p| p.0 >= 0 && p.1 >= 0);
        let (row, column) = match own_position {
            Some(p) => p,
            // Asked of the table instead, by the place of the cell among its children.
            None => {
                let index = (self.index_in_parent(&cell).await?,);
                let (row, column) = tokio::join!(
                    c.call::<_, i32>(&table.app, &table.path, IFACE_TABLE, "GetRowAtIndex", &index),
                    c.call::<_, i32>(&table.app, &table.path, IFACE_TABLE, "GetColumnAtIndex", &index),
                );
                match (row, column) {
                    (Ok(r), Ok(col)) if r >= 0 && col >= 0 => (r, col),
                    _ => return Ok(None),
                }
            }
        };
        let span = |v: AxResult<zbus::zvariant::OwnedValue>| v.ok().and_then(|v| i32::try_from(v).ok()).filter(|s| *s >= 1).unwrap_or(1);
        // LibreOffice is never asked for the header cells of a cell: in a
        // spreadsheet with rows to repeat, that question makes it end itself
        // at the next edit, and it takes seconds. A table of a text document
        // says what heads a column; a spreadsheet's headers are the user's own.
        if self.known_libreoffice(&cell.app) {
            let sheet = self.is_sheet(&table).await;
            let column_headers = async { if sheet || row == 0 { Vec::new() } else { self.column_header_of(&table, &cell, column).await } };
            let shown_row = async { if sheet { None } else { self.row_beyond_a_page(&cell, row).await } };
            let (column_headers, shown_row) = tokio::join!(column_headers, shown_row);
            return Ok(Some(auri_ax::Cell {
                node: cell,
                table,
                row,
                column,
                row_span: span(row_span),
                column_span: span(column_span),
                row_headers: Vec::new(),
                column_headers,
                shown_row,
                shown_column: None,
                sort: None,
            }));
        }
        let (row_headers, mut column_headers, (shown_row, shown_column, sort)) = tokio::join!(
            self.header_texts(&cell, "GetRowHeaderCells"),
            self.header_texts(&cell, "GetColumnHeaderCells"),
            self.shown_place(&cell, &table)
        );
        // Toolkits whose cells know neither their place nor their headers:
        // the table says what heads a column. A cell that speaks for itself
        // (every cell of a web page) is taken at its word, also when it
        // names no header.
        if column_headers.is_empty() && own_position.is_none() {
            column_headers = self.column_header_of(&table, &cell, column).await;
        }
        Ok(Some(auri_ax::Cell {
            node: cell,
            table,
            row,
            column,
            row_span: span(row_span),
            column_span: span(column_span),
            row_headers,
            column_headers,
            shown_row,
            shown_column,
            sort,
        }))
    }

    /// The number of the row of a cell in a table that goes over pages, of
    /// which LibreOffice makes a table on each page, counting its rows from
    /// the first there: the cell is named by its place in the whole one
    /// ("A23"). `None` where the row counted in the table is that number.
    async fn row_beyond_a_page(&self, cell: &NodeId, row: i32) -> Option<i32> {
        let name = self.caller.property(&cell.app, &cell.path, IFACE_ACCESSIBLE, "Name").await.ok()?;
        row_named(&String::try_from(name).ok()?).filter(|named| *named > row + 1)
    }

    /// What the table says heads `column`: its header cell (not `cell`
    /// itself), else the column's description.
    async fn column_header_of(&self, table: &NodeId, cell: &NodeId, column: i32) -> Vec<String> {
        let c = &self.caller;
        let header: AxResult<ObjRef> = c.call(&table.app, &table.path, IFACE_TABLE, "GetColumnHeader", &(column,)).await;
        let named = match header.ok().and_then(|r| self.node_of(&r)).filter(|h| h != cell) {
            // A cell of LibreOffice is called by its address; what it says is in its paragraphs.
            Some(h) if self.known_libreoffice(&h.app) => Some(self.texts_inside(&h, 3).await),
            Some(h) => self.text_of(&h, 1).await.ok(),
            None => c.call::<_, String>(&table.app, &table.path, IFACE_TABLE, "GetColumnDescription", &(column,)).await.ok(),
        };
        named.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).into_iter().collect()
    }

    /// True for the table of a spreadsheet, or one that cannot be told from
    /// one: only a table inside a text document is known not to be a sheet.
    /// A sheet is asked nothing of its headers, so what cannot be decided
    /// is taken for one.
    pub(in crate::provider) async fn is_sheet(&self, table: &NodeId) -> bool {
        match self.parent_of(table).await {
            Ok(Some(parent)) => !matches!(self.raw_role(&parent).await, Ok(94)),
            _ => true,
        }
    }

    /// The numbers the page gives the row and the column of `cell`, counted
    /// from one (`rowindex`, `colindex`), as NVDA prefers them, and how the
    /// cell sorts what it heads (`sort`): the row's number is the cell's
    /// own, or its row's, which Chromium gives the cell and Firefox the row.
    /// One question, and one more for the row of a cell numbered by its
    /// column alone.
    async fn shown_place(&self, cell: &NodeId, table: &NodeId) -> (Option<i32>, Option<i32>, Option<auri_ax::Sort>) {
        let number = |attributes: &HashMap<String, String>, key: &str| attributes.get(key).and_then(|v| v.trim().parse::<i32>().ok()).filter(|n| *n >= 1);
        let Ok(own) = self.caller.call::<_, HashMap<String, String>>(&cell.app, &cell.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await else {
            return (None, None, None);
        };
        let sort = own.get("sort").and_then(|v| auri_ax::Sort::from_attribute(v));
        let (row, column) = (number(&own, "rowindex"), number(&own, "colindex"));
        // The row is asked for its number only in a table the page numbers.
        if row.is_some() || (column.is_none() && !self.numbered_table(table, cell).await) {
            return (row, column, sort);
        }
        (self.row_number(cell).await, column, sort)
    }

    /// The number the page gives the row `cell` is in (`rowindex`, which
    /// Firefox gives the row), counted from one.
    async fn row_number(&self, cell: &NodeId) -> Option<i32> {
        match self.parent_of(cell).await {
            Ok(Some(parent)) if matches!(self.raw_role(&parent).await, Ok(raw::TABLE_ROW)) => {
                let attributes: HashMap<String, String> =
                    self.caller.call(&parent.app, &parent.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await.unwrap_or_default();
                attributes.get("rowindex").and_then(|v| v.trim().parse::<i32>().ok()).filter(|n| *n >= 1)
            }
            _ => None,
        }
    }

    /// Whether the page numbers the rows or columns of `table` itself: it
    /// says how many it has, or the row of `cell`, the first cell asked,
    /// has a number of its own (NVDA takes the row's number in any table).
    /// Asked once for each table, and kept.
    async fn numbered_table(&self, table: &NodeId, cell: &NodeId) -> bool {
        if let Some(known) = self.numbered_tables.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(table) {
            return *known;
        }
        // Saying a size it does not know (-1) is numbering too.
        let attributes: HashMap<String, String> =
            self.caller.call(&table.app, &table.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await.unwrap_or_default();
        let numbered = attributes.contains_key("rowcount") || attributes.contains_key("colcount") || self.row_number(cell).await.is_some();
        let mut known = self.numbered_tables.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if known.len() >= MAX_NUMBERED_TABLES {
            known.clear();
        }
        known.insert(table.clone(), numbered);
        numbered
    }

    /// The number of rows and of columns the page says the table has
    /// (`rowcount`, `colcount`; -1 is a number it does not know). One question.
    pub(in crate::provider) async fn shown_size_of_table(&self, table: &NodeId) -> AxResult<(Option<i32>, Option<i32>)> {
        let attributes: HashMap<String, String> = self.caller.call(&table.app, &table.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await?;
        let number = |key: &str| attributes.get(key).and_then(|v| v.trim().parse::<i32>().ok()).filter(|n| *n >= 1);
        Ok((number("rowcount"), number("colcount")))
    }

    async fn table_above(&self, cell: &NodeId) -> AxResult<Option<NodeId>> {
        let mut cur = cell.clone();
        for _ in 0..8 {
            let Some(parent) = self.parent_of(&cur).await? else { return Ok(None) };
            if matches!(self.raw_role(&parent).await?, raw::TABLE | raw::TREE_TABLE | raw::TREE) {
                return Ok(Some(parent));
            }
            cur = parent;
        }
        Ok(None)
    }

    /// What the header cells of a cell say. A cell is not its own header.
    async fn header_texts(&self, cell: &NodeId, method: &str) -> Vec<String> {
        let headers: Vec<ObjRef> = self.caller.call(&cell.app, &cell.path, IFACE_TABLE_CELL, method, &()).await.unwrap_or_default();
        let nodes: Vec<NodeId> = headers.iter().filter_map(|r| self.node_of(r)).filter(|h| h != cell).take(4).collect();
        let mut texts = Vec::new();
        for h in &nodes {
            if let Ok(text) = self.text_of(h, 1).await {
                let text = text.trim().to_string();
                if !text.is_empty() {
                    texts.push(text);
                }
            }
        }
        texts
    }

    pub(in crate::provider) async fn cell_in(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        let found: ObjRef = self.caller.call(&table.app, &table.path, IFACE_TABLE, "GetAccessibleAt", &(row, column)).await?;
        Ok(self.node_of(&found))
    }

    pub(in crate::provider) async fn size_of_table(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        let c = &self.caller;
        let (rows, columns) =
            tokio::join!(c.property(&table.app, &table.path, IFACE_TABLE, "NRows"), c.property(&table.app, &table.path, IFACE_TABLE, "NColumns"));
        let number = |v: AxResult<zbus::zvariant::OwnedValue>| v.ok().and_then(|v| i32::try_from(v).ok()).unwrap_or(0);
        Ok((number(rows), number(columns)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_is_read_from_the_name_of_a_cell() {
        assert_eq!(row_named("A1"), Some(1));
        assert_eq!(row_named("AB123"), Some(123));
        assert_eq!(row_named("B12.1.3"), Some(12));
        for none in ["", "A", "12", "Total", "A99999999999"] {
            assert_eq!(row_named(none), None, "{none}");
        }
    }

    #[test]
    fn as_many_layout_tables_as_the_bound_names_are_passed_over() {
        let passed = (1..10).take_while(|n| passes_over(*n)).count();
        assert_eq!(passed, MAX_LAYOUT_TABLES_PASSED);
    }
}
