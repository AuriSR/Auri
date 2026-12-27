//! Table mode in a terminal: the table keys in what a command wrote.
use crate::support::terminal;
use terminal::*;

const DOCKER: &str = "docker ps -a\r\n\
CONTAINER ID   IMAGE          CREATED        STATUS                    NAMES\r\n\
3f2a1b9c0d1e   nginx:latest   2 hours ago    Up 2 hours                web\r\n\
9a8b7c6d5e4f   postgres:16    3 days ago     Exited (0) 5 hours ago    db\r\n$ ";

/// A terminal in which the shell ran a command, `shows` what stands after its prompt then.
async fn ran(shows: &str) -> Harness {
    let mut h = start(100, 12).await;
    h.key(KeyCause::Enter);
    h.draws(shows.as_bytes(), shell()).await;
    h
}

#[tokio::test(start_paused = true)]
async fn the_table_keys_say_the_cell_below_and_the_header_of_another_column() {
    let h = ran(DOCKER).await;
    // Off, they are no keys for a terminal.
    assert_eq!(h.command("table.next-row", 1).await, "Not in a table cell");
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 2 rows and 5 columns. CONTAINER ID 3f2a1b9c0d1e");
    assert_eq!(h.command("table.next-column", 1).await, "IMAGE nginx:latest");
    assert_eq!(h.command("table.next-row", 1).await, "postgres:16");
    assert_eq!(h.command("table.next-row", 1).await, "Edge of table. postgres:16");
    assert_eq!(h.command("table.last-column", 1).await, "NAMES db");
    assert_eq!(h.command("table.previous-column", 1).await, "STATUS Exited (0) 5 hours ago");
    assert_eq!(h.command("table.first-row", 1).await, "Up 2 hours");
    assert_eq!(h.command("table.read-row", 1).await, "3f2a1b9c0d1e, nginx:latest, 2 hours ago, Up 2 hours, web");
    assert_eq!(h.command("table.read-column", 1).await, "Up 2 hours, Exited (0) 5 hours ago");
    assert_eq!(h.command("table.first-column", 1).await, "CONTAINER ID 3f2a1b9c0d1e");
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode off");
    assert_eq!(h.command("table.next-row", 1).await, "Not in a table cell");
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_goes_along_and_the_table_keys_go_on_from_it() {
    let h = ran(DOCKER).await;
    h.command("terminal.table-mode", 1).await;
    h.command("table.next-column", 1).await;
    h.command("table.next-row", 1).await;
    assert_eq!(h.command("review.current-word", 1).await, "postgres:16");
    assert_eq!(h.command("review.next-word", 1).await, "3");
    // On "3 days ago" now, in the next column.
    assert_eq!(h.command("table.next-column", 1).await, "STATUS Exited (0) 5 hours ago");
    h.command("review.previous-line", 1).await;
    assert_eq!(h.command("table.next-column", 1).await, "IMAGE nginx:latest");
}

#[tokio::test(start_paused = true)]
async fn blanks_before_the_first_value_do_not_change_the_column() {
    let h = ran("list\r\n       PID USER     NAME\r\n         1 root     init\r\n        24 tester   sleep\r\n$ ").await;
    h.command("terminal.table-mode", 1).await;
    assert_eq!(h.command("table.next-column", 1).await, "USER root");
    assert_eq!(h.command("review.current-word", 1).await, "root");
    assert_eq!(h.command("table.next-row", 1).await, "tester");
}

#[tokio::test(start_paused = true)]
async fn the_user_says_which_line_and_which_column_name_the_others() {
    let h = ran("cat\r\nfruit   color    taste\r\napple   red      sweet\r\nlemon   yellow   sour\r\n$ ").await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 3 rows and 3 columns. column 1 fruit");
    assert_eq!(h.command("table.set-column-headers", 1).await, "Column headers: fruit, color, taste");
    assert_eq!(h.command("table.next-column", 1).await, "color red");
    assert_eq!(h.command("table.next-row", 1).await, "yellow");
    // The first column names the rows.
    h.command("table.first-column", 1).await;
    assert_eq!(h.command("table.set-row-headers", 1).await, "Row headers: fruit");
    assert_eq!(h.command("table.last-column", 1).await, "taste sour");
    assert_eq!(h.command("table.previous-row", 1).await, "apple sweet");
    assert_eq!(h.command("table.set-row-headers", 2).await, "No row headers");
    assert_eq!(h.command("table.set-column-headers", 2).await, "No column headers");
    assert_eq!(h.command("table.next-row", 1).await, "sour");
}

#[tokio::test(start_paused = true)]
async fn a_header_off_the_top_still_names_the_columns_until_the_next_command() {
    let mut h = ran(DOCKER).await;
    h.command("terminal.table-mode", 1).await;
    h.key(KeyCause::Enter);
    h.draws(b"ps\r\nUSER       PID COMMAND\r\ntester     100 sleep 0\r\n", shell()).await;
    let rows: String = (1..=20).map(|n| format!("tester   {:>5} sleep {n}\r\n", 100 + n)).collect();
    h.draws(rows.as_bytes(), shell()).await;
    h.draws(b"$ ", shell()).await;
    // A new table: its first cell on the screen, and how large it is there.
    assert_eq!(h.command("table.next-row", 1).await, "table with 11 rows and 3 columns. USER tester");
    assert_eq!(h.command("table.last-column", 1).await, "COMMAND sleep 10");
    assert_eq!(h.command("table.last-row", 1).await, "sleep 20");
    // More is written: the user stays on the row, wherever it is now.
    h.draws(b"\r\n$ \r\n$ ", shell()).await;
    assert_eq!(h.command("table.previous-row", 1).await, "sleep 19");
}

#[tokio::test(start_paused = true)]
async fn without_a_table_that_is_said() {
    let h = ran("echo done\r\ndone\r\n$ ").await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on. No table");
    assert_eq!(h.command("table.next-row", 1).await, "No table");
}

#[tokio::test(start_paused = true)]
async fn a_long_list_of_files_has_columns_with_names() {
    let h =
        ran("ls -l\r\ntotal 8\r\ndrwxr-xr-x 2 tester users 4096 Nov  5 16:36 music\r\n-rw-r--r-- 1 tester users  812 Dec 23 09:01 read me.txt\r\n$ ")
            .await;
    h.command("terminal.table-mode", 1).await;
    assert_eq!(h.command("table.last-column", 1).await, "Name music");
    assert_eq!(h.command("table.next-row", 1).await, "read me.txt");
    assert_eq!(h.command("table.previous-column", 1).await, "Modified Dec 23 09:01");
}

#[tokio::test(start_paused = true)]
async fn names_that_went_off_the_top_unseen_are_those_of_the_command() {
    let mut h = start(100, 12).await;
    h.draws(b"ps aux", shell()).await;
    h.key(KeyCause::Enter);
    let rows: String = (1..=30).map(|n| format!("tester     {:>5}  0.0  0.1   9440  2356 pts/0    S    10:01   0:00 sleep {n}\r\n", 100 + n)).collect();
    let header = "USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND";
    h.draws(format!("\r\n{header}\r\n{rows}$ ").as_bytes(), shell()).await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 11 rows and 11 columns. USER tester");
    assert_eq!(h.command("table.next-column", 1).await, "PID 120");
    assert_eq!(h.command("table.last-column", 1).await, "COMMAND sleep 20");
    // Another command is typed, and not run yet: the table is the same.
    h.draws(b"wc", shell()).await;
    assert_eq!(h.command("table.next-row", 1).await, "sleep 21");
    assert_eq!(h.command("table.previous-column", 1).await, "TIME 0:00");
}

#[tokio::test(start_paused = true)]
async fn the_first_lines_of_a_command_are_kept_with_table_mode_off() {
    let mut h = start(100, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"stats\r\nPID    STATE    NOTE\r\n101    idle     one\r\n", shell()).await;
    let rows: String = (2..=20).map(|n| format!("{}    idle     n{n}\r\n", 100 + n)).collect();
    h.draws(rows.as_bytes(), shell()).await;
    h.draws(b"$ ", shell()).await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 11 rows and 3 columns. PID 110");
    assert_eq!(h.command("table.last-column", 1).await, "NOTE n10");
}

#[tokio::test(start_paused = true)]
async fn a_list_of_names_and_values_says_the_name_with_the_value() {
    let h = ran("cat a\r\nMemTotal:       98252748 kB\r\nMemFree:        57306700 kB\r\nCached:         34469300 kB\r\n$ ").await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 3 rows and 2 columns. Name MemTotal");
    assert_eq!(h.command("table.next-row", 1).await, "MemFree");
    assert_eq!(h.command("table.next-column", 1).await, "Value 57306700 kB");
    assert_eq!(h.command("table.next-row", 1).await, "Cached 34469300 kB");
    // Not wanted: the key for row headers, pressed twice.
    assert_eq!(h.command("table.set-row-headers", 2).await, "No row headers");
    assert_eq!(h.command("table.previous-row", 1).await, "57306700 kB");
}

#[tokio::test(start_paused = true)]
async fn a_row_wider_than_the_terminal_is_one_row() {
    let wide = |a: &str, b: &str, c: &str| format!("{a:40}{b:50}{c}\n");
    let shows = [wide("NAME", "IMAGE", "STATE"), wide("web", "nginx:latest", "running"), wide("db", "postgres:16", "stopped")].concat();
    let h = start(60, 12).await;
    // Some terminals give each line of the screen as one, with its blanks where the row goes on.
    let part = |line: &str| line.as_bytes().chunks(60).map(|part| String::from_utf8_lossy(part).into_owned()).collect::<Vec<_>>().join("\n");
    let shown = format!("$ list\n{}\n$ ", shows.lines().map(part).collect::<Vec<_>>().join("\n"));
    let caret = shown.chars().count() as i32;
    h.provider.set_text(&node(TERMINAL), &shown, caret);
    h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TERMINAL), offset: caret }));
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 2 rows and 3 columns. NAME web");
    assert_eq!(h.command("table.last-column", 1).await, "STATE running");
    // The Auri Cursor is on the second line of the row.
    assert_eq!(h.command("review.current-word", 1).await, "running");
    assert_eq!(h.command("table.next-row", 1).await, "stopped");
    assert_eq!(h.command("table.previous-row", 1).await, "running");
    h.command("review.current-word", 1).await;
    assert_eq!(h.command("review.previous-word", 1).await, "nginx:latest");
    assert_eq!(h.command("table.next-row", 1).await, "postgres:16");
    assert_eq!(h.command("table.last-column", 1).await, "STATE stopped");
}

#[tokio::test(start_paused = true)]
async fn columns_that_a_command_does_not_name_have_names() {
    let h = ran("wc a.txt b.txt\r\n  23   83 1167 a.txt\r\n   4    9   80 b.txt\r\n  27   92 1247 total\r\n$ ").await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 3 rows and 4 columns. Lines 23");
    assert_eq!(h.command("table.last-column", 1).await, "File a.txt");
    assert_eq!(h.command("table.next-row", 1).await, "b.txt");
}

#[tokio::test(start_paused = true)]
async fn a_header_seen_when_the_command_is_off_the_top_still_names_the_columns() {
    let mut h = ran(DOCKER).await;
    h.command("terminal.table-mode", 1).await;
    h.key(KeyCause::Enter);
    let rows = |from: usize, to: usize| (from..=to).map(|n| format!("tester   {:>5} sleep {n}\r\n", 100 + n)).collect::<String>();
    // The command and its first lines went by before the terminal was looked at.
    let first = format!("report\r\nreading\r\nwriting\r\n\r\nUSER       PID COMMAND\r\n{}", rows(1, 9));
    h.draws(first.as_bytes(), shell()).await;
    h.draws(rows(10, 30).as_bytes(), shell()).await;
    h.draws(b"$ ", shell()).await;
    assert_eq!(h.command("table.next-row", 1).await, "table with 11 rows and 3 columns. USER tester");
    assert_eq!(h.command("table.last-column", 1).await, "COMMAND sleep 20");
}

#[tokio::test(start_paused = true)]
async fn enter_with_nothing_typed_leaves_the_table_its_names() {
    let mut h = start(100, 12).await;
    h.draws(b"ps aux", shell()).await;
    h.key(KeyCause::Enter);
    let rows: String = (1..=30).map(|n| format!("tester     {:>5}  0.0  0.1   9440  2356 pts/0    S    10:01   0:00 sleep {n}\r\n", 100 + n)).collect();
    h.draws(format!("\r\n{rows}$ ").as_bytes(), shell()).await;
    h.key(KeyCause::Enter);
    h.draws(b"\r\n$ ", shell()).await;
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode on, table with 10 rows and 11 columns. USER tester");
    // A command that went by unseen: what `ps` is known to write is not said of it.
    h.key(KeyCause::Enter);
    let other: String = (1..=30).map(|n| format!("{n:>3} apple\r\n")).collect();
    h.draws(format!("count\r\n{other}$ ").as_bytes(), shell()).await;
    assert_eq!(h.command("table.next-row", 1).await, "table with 11 rows and 2 columns. column 1 20");
}

#[tokio::test(start_paused = true)]
async fn a_blank_line_names_no_columns() {
    let h = ran("ls\r\none\r\ntwo\r\n\r\n$ ").await;
    h.command("terminal.table-mode", 1).await;
    h.command("review.previous-line", 1).await;
    assert_eq!(h.command("table.set-column-headers", 1).await, "No table");
    // It goes on: nothing was lost by it.
    assert_eq!(h.command("terminal.table-mode", 1).await, "Table mode off");
}

#[test]
fn every_column_that_is_known_has_its_name() {
    use auri_terminal::Known;
    let name = |known: Known| auri_i18n::KNOWN_COLUMNS[known as usize].0;
    assert_eq!(Known::COUNT, auri_i18n::KNOWN_COLUMNS.len());
    for (known, expected) in [
        (Known::Permissions, "Permissions"),
        (Known::Value, "Value"),
        (Known::Bytes, "Bytes"),
        (Known::Command, "Command"),
        (Known::MountPoint, "Mount point"),
        (Known::UserId, "User ID"),
        (Known::Members, "Members"),
        (Known::State, "State"),
        (Known::Removed, "Removed"),
        (Known::Checksum, "Checksum"),
        (Known::From, "From"),
    ] {
        assert_eq!(name(known), expected);
    }
}
