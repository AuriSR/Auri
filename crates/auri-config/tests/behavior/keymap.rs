//! Writing the shortcuts file over what it holds: what Auri does not take
//! away stays where it is and as it is written, and looking at the file
//! says what a start would find.
use auri_config::{inspect_keymap, load_keymap, parse_keymap, render_keymap, KeymapEntry, ProblemKind};
use std::path::PathBuf;

/// A directory of its own for one test, removed when the test ends.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("auri-config-keymap-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn bind(gesture: &str, command: &str) -> KeymapEntry {
    KeymapEntry { gesture: gesture.into(), command: command.into(), layout: None, layer: None, unbind: false }
}

#[test]
fn entries_that_are_not_auri_s_to_take_away_stay_where_they_are_and_as_they_are_written() {
    let existing = "# My shortcuts.\n[[bind]]\ngesture = \"auri+k\"\ncommand = \"read.line\"\n\n[[bind]]\ngesture = 7 # to be fixed\ncommand = \"read.line\"\n\n[[bind]]\ngesture = \"auri+j\"\ncommand = \"from.a.newer.auri\" # mine\n\n[[unbind]]\ngesture = \"auri+t\"\ncommand = \"read.window-title\"\n";
    let new = [bind("auri+l", "read.focus")];
    let text = render_keymap(Some(existing), &new, |e| e.command == "from.a.newer.auri").unwrap();
    assert_eq!(
        text,
        "schema_version = 1\n# My shortcuts.\n[[bind]]\ngesture = 7 # to be fixed\ncommand = \"read.line\"\n\n[[bind]]\ngesture = \"auri+j\"\ncommand = \"from.a.newer.auri\" # mine\n\n[[bind]]\ngesture = \"auri+l\"\ncommand = \"read.focus\"\n",
    );
    let back = parse_keymap(&text).unwrap();
    assert_eq!(back.entries, [bind("auri+j", "from.a.newer.auri"), bind("auri+l", "read.focus")]);
    assert_eq!(back.places, ["bind 2", "bind 3"], "each entry knows where it is");
    assert_eq!(back.problems.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), ["bind 1"]);
}

#[test]
fn words_above_the_first_entry_stay_when_the_entry_goes() {
    let existing = "schema_version = 1\n\n# My own note.\n[[bind]]\ngesture = \"auri+k\"\ncommand = \"read.line\"\n";
    let text = render_keymap(Some(existing), &[bind("auri+k", "read.focus")], |_| false).unwrap();
    assert_eq!(text, "schema_version = 1\n\n# My own note.\n[[bind]]\ngesture = \"auri+k\"\ncommand = \"read.focus\"\n");
    // With no entry left, the words go to the end of the file rather than away.
    let text = render_keymap(Some(existing), &[], |_| false).unwrap();
    assert!(text.contains("# My own note.") && !text.contains("[[bind]]"), "{text}");
}

#[test]
fn entries_written_as_a_list_on_one_line_stay_so() {
    let existing = "bind = [{ gesture = \"auri+k\", command = \"read.line\" }, { gesture = \"auri+j\", command = \"from.a.newer.auri\" }]\n";
    let text = render_keymap(Some(existing), &[bind("auri+l", "read.focus")], |e| e.command == "from.a.newer.auri").unwrap();
    assert!(text.starts_with("bind = [") && !text.contains("[[bind]]"), "{text}");
    assert_eq!(parse_keymap(&text).unwrap().entries, [bind("auri+j", "from.a.newer.auri"), bind("auri+l", "read.focus")]);
    // Anything else under that name is not written over.
    assert!(render_keymap(Some("bind = 1\n"), &[bind("auri+l", "read.focus")], |_| false).is_err());
}

#[test]
fn looking_at_the_shortcuts_file_says_what_a_start_would_find_and_moves_nothing() {
    let dir = Dir::new("inspect");
    let path = dir.0.join("keymap.toml");
    std::fs::write(&path, b"[[bind]]\ngesture = \"auri+\xff\"\n").unwrap();
    let looked = inspect_keymap(&path);
    assert_eq!(looked.problems.iter().map(|p| p.kind).collect::<Vec<_>>(), [ProblemKind::Unreadable]);
    assert!(looked.problems[0].message.contains("not text"), "{:?}", looked.problems);
    assert!(path.exists() && looked.set_aside.is_none(), "looking does not move the file");
    std::fs::write(&path, format!("# {}\n", "x".repeat(1024 * 1024))).unwrap();
    assert_eq!(inspect_keymap(&path).problems.len(), 1, "a file too large to be read is said");
    // A start moves a file that is not text out of the way.
    std::fs::write(&path, b"\xff").unwrap();
    assert!(load_keymap(&path).set_aside.is_some());
    assert!(!path.exists());
}
