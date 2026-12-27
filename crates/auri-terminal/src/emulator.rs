//! What a program writes to a terminal, carried out on a [`Screen`].

use crate::cell::{Color, Style};
use crate::screen::{Charset, Modes, Screen};
use vte::{Params, Perform};

/// A terminal: the bytes a program writes go in, its screen is read.
pub struct Emulator {
    parser: vte::Parser,
    screen: Screen,
}

impl Emulator {
    pub fn new(columns: usize, rows: usize) -> Emulator {
        Emulator { parser: vte::Parser::new(), screen: Screen::new(columns, rows) }
    }

    /// What the program wrote.
    pub fn write(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut Performer(&mut self.screen), bytes);
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        self.screen.resize(columns, rows);
    }
}

struct Performer<'a>(&'a mut Screen);

/// The first number of each parameter, with `default` for one left out or zero.
fn number(params: &Params, index: usize, default: u16) -> usize {
    params.iter().nth(index).and_then(|p| p.first().copied()).filter(|n| *n != 0).unwrap_or(default) as usize
}

fn raw(params: &Params, index: usize) -> u16 {
    params.iter().nth(index).and_then(|p| p.first().copied()).unwrap_or(0)
}

impl Perform for Performer<'_> {
    fn print(&mut self, c: char) {
        self.0.print(c);
    }

    fn execute(&mut self, byte: u8) {
        let s = &mut *self.0;
        match byte {
            0x08 => s.backspace(),
            0x09 => s.tab(1),
            0x0a..=0x0c => {
                s.index();
                if s.modes.linefeed_returns {
                    s.carriage_return();
                }
            }
            0x0d => s.carriage_return(),
            0x0e => s.cursor.shifted = true,
            0x0f => s.cursor.shifted = false,
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        let s = &mut *self.0;
        match (intermediates, byte) {
            ([], b'7') => s.save_cursor(),
            ([], b'8') => s.restore_cursor(),
            ([], b'D') => s.index(),
            ([], b'E') => {
                s.index();
                s.carriage_return();
            }
            ([], b'H') => s.set_tab(),
            ([], b'M') => s.reverse_index(),
            ([], b'c') => s.reset(),
            ([b'#'], b'8') => s.fill_with_e(),
            ([b'('], set) => s.cursor.charsets[0] = if set == b'0' { Charset::Graphics } else { Charset::Ascii },
            ([b')'], set) => s.cursor.charsets[1] = if set == b'0' { Charset::Graphics } else { Charset::Ascii },
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        let s = &mut *self.0;
        match (intermediates, action) {
            ([], '@') => s.insert_blank(number(params, 0, 1)),
            ([], 'A') => s.up(number(params, 0, 1)),
            ([], 'B' | 'e') => s.down(number(params, 0, 1)),
            ([], 'C' | 'a') => s.forward(number(params, 0, 1)),
            ([], 'D') => s.back(number(params, 0, 1)),
            ([], 'E') => {
                s.down(number(params, 0, 1));
                s.carriage_return();
            }
            ([], 'F') => {
                s.up(number(params, 0, 1));
                s.carriage_return();
            }
            ([], 'G' | '`') => s.go_to_column(number(params, 0, 1) - 1),
            ([], 'H' | 'f') => s.go_to(number(params, 0, 1) - 1, number(params, 1, 1) - 1),
            ([], 'I') => s.tab(number(params, 0, 1)),
            ([], 'J') => s.erase_in_display(raw(params, 0)),
            ([b'?'], 'J') => s.erase_in_display(raw(params, 0)),
            ([], 'K') => s.erase_in_line(raw(params, 0)),
            ([b'?'], 'K') => s.erase_in_line(raw(params, 0)),
            ([], 'L') => s.insert_lines(number(params, 0, 1)),
            ([], 'M') => s.delete_lines(number(params, 0, 1)),
            ([], 'P') => s.delete_chars(number(params, 0, 1)),
            ([], 'S') => s.scroll_up(s.top, s.bottom, number(params, 0, 1)),
            ([], 'T') => s.scroll_down(s.top, s.bottom, number(params, 0, 1)),
            ([], 'X') => s.erase_chars(number(params, 0, 1)),
            ([], 'Z') => s.back_tab(number(params, 0, 1)),
            ([], 'b') => s.repeat(number(params, 0, 1)),
            ([], 'd') => s.go_to_row(number(params, 0, 1) - 1),
            ([], 'g') => s.clear_tabs(raw(params, 0)),
            ([], 'h') => params.iter().for_each(|p| mode(s, p[0], true)),
            ([], 'l') => params.iter().for_each(|p| mode(s, p[0], false)),
            ([b'?'], 'h') => params.iter().for_each(|p| private_mode(s, p[0], true)),
            ([b'?'], 'l') => params.iter().for_each(|p| private_mode(s, p[0], false)),
            ([], 'm') => sgr(&mut s.cursor.style, params),
            ([], 'r') => {
                let bottom = number(params, 1, s.rows as u16);
                s.set_region(number(params, 0, 1) - 1, bottom);
            }
            ([], 's') => s.save_cursor(),
            ([], 'u') => s.restore_cursor(),
            ([b'!'], 'p') => {
                // A soft reset: modes and the region, not what is shown.
                s.modes = Modes::default();
                s.top = 0;
                s.bottom = s.rows;
                s.cursor.style = Style::default();
                s.cursor.origin = false;
                s.cursor.charsets = Default::default();
                s.cursor.shifted = false;
            }
            _ => {}
        }
    }
}

fn mode(s: &mut Screen, number: u16, on: bool) {
    match number {
        4 => s.modes.insert = on,
        20 => s.modes.linefeed_returns = on,
        _ => {}
    }
}

fn private_mode(s: &mut Screen, number: u16, on: bool) {
    match number {
        6 => {
            s.cursor.origin = on;
            s.go_to(0, 0);
        }
        7 => s.modes.autowrap = on,
        25 => s.modes.cursor_visible = on,
        47 | 1047 => s.show_alternate(on, on && number == 1047),
        1048 => {
            if on {
                s.save_cursor();
            } else {
                s.restore_cursor();
            }
        }
        1049 => {
            if on {
                s.save_cursor();
                s.show_alternate(true, true);
            } else {
                s.show_alternate(false, false);
                s.restore_cursor();
            }
        }
        _ => {}
    }
}

/// A colour given at length: `5;n` or `2;r;g;b` after 38 or 48, the parts
/// in parameters of their own or in one parameter, divided by colons.
fn long_color(first: &[u16], rest: &mut dyn Iterator<Item = &[u16]>) -> Option<Color> {
    let byte = |n: u16| n.min(255) as u8;
    if first.len() > 1 {
        return match first[1] {
            5 => Some(Color::Indexed(byte(*first.get(2)?))),
            // With or without the empty place for a colour space.
            2 if first.len() >= 6 => Some(Color::Rgb(byte(first[3]), byte(first[4]), byte(first[5]))),
            2 if first.len() == 5 => Some(Color::Rgb(byte(first[2]), byte(first[3]), byte(first[4]))),
            _ => None,
        };
    }
    match rest.next()?.first()? {
        5 => Some(Color::Indexed(byte(*rest.next()?.first()?))),
        2 => {
            let mut part = || rest.next().and_then(|p| p.first().copied()).map(byte);
            Some(Color::Rgb(part()?, part()?, part()?))
        }
        _ => None,
    }
}

/// How what follows is drawn (SGR).
fn sgr(style: &mut Style, params: &Params) {
    let mut params = params.iter();
    let mut any = false;
    while let Some(param) = params.next() {
        any = true;
        let set = |style: &mut Style, flag: u16| style.flags |= flag;
        let unset = |style: &mut Style, flag: u16| style.flags &= !flag;
        match param[0] {
            0 => *style = Style::default(),
            1 => set(style, Style::BOLD),
            2 => set(style, Style::DIM),
            3 => set(style, Style::ITALIC),
            // 4:0 is no underline; every other kind of it is one.
            4 if param.get(1) == Some(&0) => unset(style, Style::UNDERLINE),
            4 | 21 => set(style, Style::UNDERLINE),
            5 | 6 => set(style, Style::BLINK),
            7 => set(style, Style::INVERSE),
            8 => set(style, Style::HIDDEN),
            9 => set(style, Style::STRIKE),
            22 => unset(style, Style::BOLD | Style::DIM),
            23 => unset(style, Style::ITALIC),
            24 => unset(style, Style::UNDERLINE),
            25 => unset(style, Style::BLINK),
            27 => unset(style, Style::INVERSE),
            28 => unset(style, Style::HIDDEN),
            29 => unset(style, Style::STRIKE),
            n @ 30..=37 => style.fg = Color::Indexed((n - 30) as u8),
            38 => {
                if let Some(color) = long_color(param, &mut params) {
                    style.fg = color;
                }
            }
            39 => style.fg = Color::Default,
            n @ 40..=47 => style.bg = Color::Indexed((n - 40) as u8),
            48 => {
                if let Some(color) = long_color(param, &mut params) {
                    style.bg = color;
                }
            }
            49 => style.bg = Color::Default,
            // The colour of the underline: taken, and not kept.
            58 => {
                long_color(param, &mut params);
            }
            n @ 90..=97 => style.fg = Color::Indexed((n - 90 + 8) as u8),
            n @ 100..=107 => style.bg = Color::Indexed((n - 100 + 8) as u8),
            _ => {}
        }
    }
    if !any {
        *style = Style::default();
    }
}
