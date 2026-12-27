//! What Auri says in terminals: of the tables commands write there.

use crate::Language::{self, English, Turkish};

/// Something Auri says in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalMessage {
    /// Table mode switched on or off.
    TableMode {
        on: bool,
    },
    /// A table was found, and its size.
    Table {
        rows: usize,
        columns: usize,
    },
    NoTable,
    /// What names the columns: the names, one after the other.
    ColumnHeaders(String),
    NoColumnHeaders,
    /// What names the rows: the name of the column that does.
    RowHeaders(String),
    NoRowHeaders,
    /// What a command writes is not said until the prompt, or is again.
    Quiet {
        on: bool,
    },
    /// Lines of the terminal that change without a word, counted from one.
    QuietRegion {
        first: usize,
        last: usize,
    },
    NoLongerQuiet {
        first: usize,
        last: usize,
    },
    NoQuietRegion,
    NotInTerminal,
}

/// "line 3" or "lines 3 to 5".
fn lines(language: Language, first: usize, last: usize) -> String {
    match language {
        English if first == last => format!("line {first}"),
        English => format!("lines {first} to {last}"),
        Turkish if first == last => format!("satır {first}"),
        Turkish => format!("satır {first} ile {last} arası"),
    }
}

/// The words for `message` in `language`.
pub fn terminal_text(language: Language, message: TerminalMessage) -> String {
    use TerminalMessage::*;
    match (message, language) {
        (TableMode { on: true }, English) => "Table mode on".into(),
        (TableMode { on: true }, Turkish) => "Tablo kipi açık".into(),
        (TableMode { on: false }, English) => "Table mode off".into(),
        (TableMode { on: false }, Turkish) => "Tablo kipi kapalı".into(),
        (Table { rows, columns }, English) => {
            let (row, column) = (if rows == 1 { "row" } else { "rows" }, if columns == 1 { "column" } else { "columns" });
            format!("table with {rows} {row} and {columns} {column}")
        }
        (Table { rows, columns }, Turkish) => format!("tablo, {rows} satır ve {columns} sütun"),
        (NoTable, English) => "No table".into(),
        (NoTable, Turkish) => "Tablo yok".into(),
        (ColumnHeaders(names), English) => format!("Column headers: {names}"),
        (ColumnHeaders(names), Turkish) => format!("Sütun başlıkları: {names}"),
        (NoColumnHeaders, English) => "No column headers".into(),
        (NoColumnHeaders, Turkish) => "Sütun başlığı yok".into(),
        (RowHeaders(name), English) => format!("Row headers: {name}"),
        (RowHeaders(name), Turkish) => format!("Satır başlıkları: {name}"),
        (NoRowHeaders, English) => "No row headers".into(),
        (NoRowHeaders, Turkish) => "Satır başlığı yok".into(),
        (Quiet { on: true }, English) => "Quiet until the prompt".into(),
        (Quiet { on: true }, Turkish) => "Komut istemine kadar sessiz".into(),
        (Quiet { on: false }, English) => "No longer quiet".into(),
        (Quiet { on: false }, Turkish) => "Artık sessiz değil".into(),
        (QuietRegion { first, last }, English) => format!("Quiet region, {}", lines(language, first, last)),
        (QuietRegion { first, last }, Turkish) => format!("Sessiz bölge, {}", lines(language, first, last)),
        (NoLongerQuiet { first, last }, English) => format!("No longer quiet, {}", lines(language, first, last)),
        (NoLongerQuiet { first, last }, Turkish) => format!("Artık sessiz değil, {}", lines(language, first, last)),
        (NoQuietRegion, English) => "No quiet region".into(),
        (NoQuietRegion, Turkish) => "Sessiz bölge yok".into(),
        (NotInTerminal, English) => "Not in a terminal".into(),
        (NotInTerminal, Turkish) => "Bir uçbirimde değil".into(),
    }
}

/// The names of the columns that commands write without a name, in the order
/// `auri_terminal::Known` has them.
pub const KNOWN_COLUMNS: [(&str, &str); 51] = [
    ("Permissions", "İzinler"),
    ("Links", "Bağlantılar"),
    ("Owner", "Sahip"),
    ("Group", "Grup"),
    ("Size", "Boyut"),
    ("Modified", "Değiştirilme"),
    ("Name", "Ad"),
    ("Value", "Değer"),
    ("Time", "Zaman"),
    ("Computer", "Bilgisayar"),
    ("Program", "Program"),
    ("Message", "İleti"),
    ("Lines", "Satırlar"),
    ("Words", "Sözcükler"),
    ("Characters", "Karakterler"),
    ("Bytes", "Baytlar"),
    ("File", "Dosya"),
    ("Line", "Satır"),
    ("Text", "Metin"),
    ("Count", "Sayı"),
    ("Number", "Numara"),
    ("Command", "Komut"),
    ("Device", "Aygıt"),
    ("Mount point", "Bağlama noktası"),
    ("Type", "Tür"),
    ("Options", "Seçenekler"),
    ("Dump", "Yedekleme"),
    ("Check", "Denetim"),
    ("User", "Kullanıcı"),
    ("Password", "Parola"),
    ("User ID", "Kullanıcı kimliği"),
    ("Group ID", "Grup kimliği"),
    ("Comment", "Açıklama"),
    ("Home folder", "Ev klasörü"),
    ("Shell", "Kabuk"),
    ("Members", "Üyeler"),
    ("Address", "Adres"),
    ("Interface", "Arayüz"),
    ("State", "Durum"),
    ("Commit", "İşleme"),
    ("Subject", "Konu"),
    ("Added", "Eklenen"),
    ("Removed", "Silinen"),
    ("Package", "Paket"),
    ("Version", "Sürüm"),
    ("New version", "Yeni sürüm"),
    ("Checksum", "Sağlama"),
    ("Bus", "Veri yolu"),
    ("ID", "Kimlik"),
    ("Terminal", "Uçbirim"),
    ("From", "Nereden"),
];

/// The name of a column that a command writes without one, by its place in [`KNOWN_COLUMNS`].
pub fn known_column_name(language: Language, column: usize) -> &'static str {
    let (english, turkish) = KNOWN_COLUMNS.get(column).copied().unwrap_or_default();
    match language {
        English => english,
        Turkish => turkish,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_is_said_in_both_languages() {
        use TerminalMessage::*;
        let all = [
            TableMode { on: true },
            TableMode { on: false },
            Table { rows: 2, columns: 3 },
            NoTable,
            ColumnHeaders("a".into()),
            NoColumnHeaders,
            RowHeaders("a".into()),
            NoRowHeaders,
            Quiet { on: true },
            Quiet { on: false },
            QuietRegion { first: 3, last: 3 },
            QuietRegion { first: 3, last: 5 },
            NoLongerQuiet { first: 3, last: 5 },
            NoQuietRegion,
            NotInTerminal,
        ];
        for message in all {
            let (english, turkish) = (terminal_text(English, message.clone()), terminal_text(Turkish, message));
            assert!(!english.is_empty() && !turkish.is_empty() && english != turkish);
        }
        assert_eq!(terminal_text(English, Table { rows: 1, columns: 2 }), "table with 1 row and 2 columns");
        assert_eq!(terminal_text(English, QuietRegion { first: 3, last: 5 }), "Quiet region, lines 3 to 5");
        assert!(KNOWN_COLUMNS.iter().all(|(english, turkish)| !english.is_empty() && !turkish.is_empty()));
    }
}
