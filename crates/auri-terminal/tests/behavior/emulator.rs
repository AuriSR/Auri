//! Auri's terminal shows what another terminal emulator shows, for what
//! real programs write: every recording is replayed through both, and the
//! screens are compared after everything a program wrote in one go.


use auri_terminal::Emulator;
use crate::support::Step;

fn theirs(parser: &vt100::Parser, rows: usize, columns: usize) -> Vec<String> {
    (0..rows)
        .map(|r| {
            let mut text = String::new();
            for c in 0..columns {
                match parser.screen().cell(r as u16, c as u16) {
                    Some(cell) if cell.is_wide_continuation() => {}
                    Some(cell) if cell.has_contents() => text.push_str(cell.contents()),
                    _ => text.push(' '),
                }
            }
            text.trim_end().to_string()
        })
        .collect()
}

/// The other emulator does not know the VT100's line-drawing characters and
/// shows the letters that stand for them.
fn undrawn(text: &str) -> String {
    const DRAWN: &str = "◆▒°±┘┐┌└┼─├┤┴┬│≤≥·";
    const LETTERS: &str = "`afgjklmnqtuvwxyz~";
    text.chars().map(|c| DRAWN.chars().position(|d| d == c).map_or(c, |i| LETTERS.as_bytes()[i] as char)).collect()
}

/// The other emulator does not know the second way of putting the cursor
/// somewhere (`CSI row ; column f`): it is given the first way (`H`).
fn first_way(bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let mut at = 0;
    while at + 1 < out.len() {
        if out[at] == 0x1b && out[at + 1] == b'[' {
            let mut end = at + 2;
            while end < out.len() && (out[end].is_ascii_digit() || out[end] == b';') {
                end += 1;
            }
            if end < out.len() && out[end] == b'f' {
                out[end] = b'H';
            }
            at = end;
        } else {
            at += 1;
        }
    }
    out
}

#[test]
fn recordings_show_the_same_screen_in_both() {
    for name in crate::support::all() {
        let cast = crate::support::load(&name);
        let mut ours = Emulator::new(cast.columns, cast.rows);
        let mut other = vt100::Parser::new(cast.rows as u16, cast.columns as u16, 0);
        for (at, step) in cast.steps.iter().enumerate() {
            let Step::Out(bytes) = step else { continue };
            ours.write(bytes);
            other.process(&first_way(bytes));
            let screen = ours.screen();
            let mine: Vec<String> = (0..screen.rows()).map(|r| screen.row(r).text()).collect();
            let expected = theirs(&other, cast.rows, cast.columns);
            for (row, (a, b)) in mine.iter().zip(&expected).enumerate() {
                assert!(a == b || undrawn(a) == *b, "{name}: row {row} after step {at}\n ours: {a:?}\ntheirs: {b:?}");
            }
            let (row, column) = screen.cursor();
            let position = other.screen().cursor_position();
            // Past the last column they count one more: the cursor waits there to go to the next row.
            let position = (position.0, position.1.min(cast.columns as u16 - 1));
            assert_eq!((row as u16, column as u16), position, "{name}: the cursor after step {at}");
            assert_eq!(screen.modes().cursor_visible, !other.screen().hide_cursor(), "{name}: the cursor shown after step {at}");
            assert_eq!(screen.is_alternate(), other.screen().alternate_screen(), "{name}: the other screen after step {at}");
        }
    }
}
