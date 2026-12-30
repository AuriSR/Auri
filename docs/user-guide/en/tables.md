<a id="Tables"></a>

# Tables

Auri reads tables in web pages cell by cell, and tells you where you are in the table.
The same keys move by cell in tables of LibreOffice Writer documents (see [Applications](applications.md#Applications)).

Press T and Shift+T to jump to the next or previous table.
Auri says the table's caption or name, its size, and the first line: "Prices by city, table with 4 rows and 3 columns, caption, Prices by city".

<a id="TableNavigation"></a>

## Table Navigation Keys

| Name | Key | Description |
|---|---|---|
| Next column | Control+Alt+Right Arrow | Moves to the next cell of the row. |
| Previous column | Control+Alt+Left Arrow | Moves to the previous cell of the row. |
| Next row | Control+Alt+Down Arrow | Moves to the cell below. |
| Previous row | Control+Alt+Up Arrow | Moves to the cell above. |
| First column | Control+Alt+Home | Moves to the first cell of the row. |
| Last column | Control+Alt+End | Moves to the last cell of the row. |
| First row | Control+Alt+Page Up | Moves to the first cell of the column. |
| Last row | Control+Alt+Page Down | Moves to the last cell of the column. |
| Read row | Auri+Control+Alt+Left Arrow | Reads the whole row without moving. |
| Read column | Auri+Control+Alt+Up Arrow | Reads the whole column without moving. |
| Read row from here | Auri+Control+Alt+Right Arrow | Reads the row from the current cell to its last cell, moving along. |
| Read column from here | Auri+Control+Alt+Down Arrow | Reads the column from the current cell down to its last cell, moving along. |

When you read a row or a column from here and stop the speech, you stay on the cell that was being read, and the table keys go on from there.

At the edge of the table, Auri says "Edge of table" and the cell again.
Outside a table, the table keys say "Not in a table cell".

Comma moves past the end of the table, and Shift+Comma to its start.

Some desktops, such as MATE, use Control+Alt+Arrows themselves to go to another workspace.
In an X11 session the desktop then gets these keys and Auri does not.
To use them for tables, take them away from the workspaces in the keyboard shortcuts of the desktop ("Keyboard Shortcuts" in the Control Center of MATE).

<a id="TableReporting"></a>

## What Auri Says in Tables

When you move to another cell, Auri first says what changed, then the content:

* when the row changed, the row's header and number
* when the column changed, the column's header and number: "Rent, column 2, 900"
* for a cell that covers several rows or columns, how far it reaches: "column 2, through 3"

When you enter a table, Auri says its size, and for the first cell both its row and its column.
A header cell is read like any other cell, by its place and its text.

Links and controls in the cell are said where they stand: "row 2, link, source".
Enter follows the link of the cell from there; see [Activating and Working with Controls](browse-mode.md#BrowseActivating).

This also happens when you move into a cell with the arrow keys or during say all, not only with the table keys.

When you move down through a cell that covers several columns and back up, you stay in the column you were in.

When a page says how big a table really is, for example in a long table that shows only some of its rows, Auri uses the page's numbers: "table with 100 rows and 5 columns", "row 10".
A column header that sorts the table says "sorted ascending", "sorted descending" or "sorted".

<a id="TableHeaders"></a>

## Table Headers and Coordinates

Two settings in the [Documents settings](settings.md#settings-formatting) control what you hear in a cell:

* [Headers](settings.md#formatting.table_headers): which headers are said: those of the row and the column (the default), of the row only, of the column only, or none.
* [Cell coordinates](settings.md#formatting.cell_coordinates): whether "row 2" and "column 3" are said.

With both off, a cell says only what it holds.
A table you enter still says its size.

<a id="LayoutTables"></a>

## Layout Tables

Some pages use tables only to lay out their content, not to hold data.
By default Auri does not treat these as tables: T does not find them, the table keys pass over them, and their cells are read as plain text.

To treat them as tables, turn on [Include layout tables](settings.md#browse.layout_tables).
There is also a command, "Include layout tables", without a key; it says "layout tables on" or "layout tables off" and keeps your choice.
Chromium does not report layout tables as tables at all, so there they are never tables.
