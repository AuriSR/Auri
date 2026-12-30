use super::*;
use auri_ax::Provider;

fn screen(rows: &[&str], columns: usize, (row, column): (usize, usize)) -> Screen {
    Screen::of(rows.iter().map(|r| r.to_string()).collect(), rows.len() * columns, row * columns + column).unwrap()
}

#[test]
fn the_caret_is_where_its_cell_is_among_rows_that_end_before_the_edge() {
    let s = screen(&["$ echo one", "one", "$ ab", ""], 20, (2, 3));
    assert_eq!(s.text, "$ echo one\none\n$ ab\n");
    assert_eq!(s.range(0, s.state().caret), "$ echo one\none\n$ a");
    assert_eq!(s.line(s.state().caret), (15, 19));
}

#[test]
fn the_blanks_before_a_caret_behind_the_end_of_its_row_are_text() {
    let s = screen(&["$ ls", ""], 20, (0, 6));
    assert_eq!(s.text, "$ ls  \n");
    assert_eq!(s.state().caret, 6);
}

#[test]
fn a_wide_character_takes_two_cells_and_is_one_character() {
    let s = screen(&["漢字 x", "$ "], 20, (0, 5));
    assert_eq!(s.state().caret, 3, "the caret is on the x");
    assert_eq!(s.cell(3), (0, 5));
    assert_eq!(s.cell(5), (1, 0));
}

#[test]
fn rows_that_do_not_make_the_cells_there_are_are_not_believed() {
    let rows = || vec!["a".to_string(), "b".to_string()];
    assert_eq!(Screen::of(rows(), 41, 0), None);
    assert_eq!(Screen::of(rows(), 0, 0), None);
    assert_eq!(Screen::of(Vec::new(), 40, 0), None);
    // A caret below the last row, as while the terminal gets smaller.
    assert_eq!(Screen::of(rows(), 40, 90).unwrap().state().caret, 3);
}

#[test]
fn the_cells_stand_in_the_middle_of_what_the_scroll_bar_leaves() {
    // What Konsole 26.12 said of a terminal of 110 columns and 28 rows, 904 pixels wide with its scroll bar.
    let s = screen(&["x"; 28], 110, (0, 0));
    let cells = Cells::of(Rect::new(188, 182, 904, 506), Rect::new(0, 0, 8, 18), &s);
    assert_eq!(cells.rect((0, 0)), Rect::new(192, 183, 8, 18));
    assert_eq!(cells.rect((2, 109)), Rect::new(1064, 219, 8, 18));
}

/// What the terminal says of its text to screen readers: the first screen of its history.
struct Said;

#[zbus::interface(name = "org.a11y.atspi.Text")]
impl Said {
    #[zbus(property)]
    fn character_count(&self) -> i32 {
        3 * 20
    }
    #[zbus(property)]
    fn caret_offset(&self) -> i32 {
        2 * 20 + 2
    }
    fn get_text(&self, _start: i32, _end: i32) -> String {
        "$ seq 100\n1\n2".into()
    }
}

/// A window of Konsole on the session bus: which session it shows, and whether the user is in it.
struct Window(i32);

#[zbus::interface(name = "org.kde.konsole.Window")]
impl Window {
    #[zbus(name = "currentSession")]
    fn current_session(&self) -> i32 {
        self.0
    }
}

struct Frame(bool);

#[zbus::interface(name = "org.qtproject.Qt.QWidget")]
impl Frame {
    #[zbus(property, name = "isActiveWindow")]
    fn is_active_window(&self) -> bool {
        self.0
    }
}

struct Session([&'static str; 3]);

#[zbus::interface(name = "org.kde.konsole.Session")]
impl Session {
    #[zbus(name = "getAllDisplayedTextList")]
    fn shown(&self, _without_empty_ones: bool) -> Vec<String> {
        self.0.iter().map(|row| row.to_string()).collect()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_terminal_that_scrolled_is_read_as_the_window_the_user_is_in_shows_it() {
    // Whether its program tells what it shows, and what is read then.
    for (offered, read) in [(true, "99\n100\n$ "), (false, "$ seq 100\n1\n2")] {
        let terminal = desktop_tests::Object::of_role(TERMINAL);
        let Some(d) = desktop_tests::Desktop::start("konsole", "Qt", &[("/terminal", terminal)]).await else { return };
        let objects = d.application.object_server();
        objects.at("/terminal", Said).await.unwrap();
        if offered {
            for (number, session) in [(1, 7), (2, 9)] {
                objects.at(format!("/Windows/{number}"), Window(session)).await.unwrap();
                objects.at(format!("/konsole/MainWindow_{number}"), Frame(number == 2)).await.unwrap();
            }
            objects.at("/Sessions/7", Session(["another", "", ""])).await.unwrap();
            objects.at("/Sessions/9", Session(["99", "100", "$ "])).await.unwrap();
            d.application.request_name(format!("org.kde.konsole-{}", std::process::id())).await.unwrap();
        }
        d.provider.konsole.session.set(d.daemon.connect().await).unwrap();
        let node = d.node("/terminal");
        assert_eq!(d.provider.text_range(&node, 0, 60).await.unwrap(), read);
        if offered {
            assert_eq!(d.provider.text_state(&node).await.unwrap(), TextState { caret: 9, length: 9, selection: None });
            assert_eq!(d.provider.text_unit(&node, 4, auri_ax::TextUnit::Line).await.unwrap().text, "100");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_that_hangs_on_the_session_bus_costs_one_deadline_and_is_then_known_to_hang() {
    let Some(d) = desktop_tests::Desktop::start("konsole", "Qt", &[("/terminal", desktop_tests::Object::of_role(TERMINAL))]).await else { return };
    d.application.object_server().at("/terminal", Said).await.unwrap();
    // Has the name on the session bus, and never answers.
    let hangs = d.daemon.connect().await;
    hangs.request_name(format!("org.kde.konsole-{}", std::process::id())).await.unwrap();
    d.provider.konsole.session.set(d.daemon.connect().await).unwrap();
    let node = d.node("/terminal");
    assert_eq!(d.provider.text_range(&node, 0, 60).await, Err(AxError::Unresponsive));
    assert_eq!(d.provider.caller.counters.timeouts.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(d.provider.caller.is_failing_fast(&node.app));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_object_is_asked_anew_whether_it_is_a_terminal_when_the_bus_is_another() {
    // The first program on either bus has the same name there.
    let start = async |role| desktop_tests::Desktop::start("konsole", "Qt", &[("/object", desktop_tests::Object::of_role(role))]).await;
    let (Some(before), Some(after)) = (start(TERMINAL).await, start(61).await) else { return };
    let node = before.node("/object");
    assert_eq!(node, after.node("/object"));
    assert!(before.provider.is_konsole(&node).await);
    before.provider.connection_replaced(after.daemon.connect().await);
    before.provider.ensure_application(&node.app).await;
    assert!(!before.provider.is_konsole(&node).await);
}
