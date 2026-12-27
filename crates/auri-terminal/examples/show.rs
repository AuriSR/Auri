//! Shows the frames of a recording: `cargo run -p auri-terminal --example show -- NAME [FIRST [LAST]]`.
//! Under each row, a letter for the ground of each place (`.` for the terminal's own).

#[path = "../tests/support/mod.rs"]
mod support;

use auri_terminal::{Emulator, Frame, Ground};
use support::Step;

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().expect("the name of a recording");
    let first: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let last: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
    let cast = support::load(&name);
    let mut emulator = Emulator::new(cast.columns, cast.rows);
    for (index, step) in cast.steps.iter().enumerate() {
        match step {
            Step::Key(key) => {
                if (first..=last).contains(&index) {
                    println!("== {index}: key {key}");
                }
            }
            Step::Out(bytes) => {
                emulator.write(bytes);
                if !(first..=last).contains(&index) {
                    continue;
                }
                let frame = Frame::of(emulator.screen());
                println!("== {index}: cursor {:?} shown {} alternate {:?}", frame.cursor, frame.cursor_visible, frame.alternate);
                let mut grounds: Vec<Ground> = vec![Ground::Of(auri_terminal::Color::Default)];
                for (row, line) in frame.lines.iter().enumerate() {
                    if line.width() == 0 {
                        continue;
                    }
                    println!("{row:3} {}", line.text(0, line.width()));
                    let marks: String = (0..line.width())
                        .map(|c| {
                            let g = line.style(c).ground();
                            let at = grounds.iter().position(|known| *known == g).unwrap_or_else(|| {
                                grounds.push(g);
                                grounds.len() - 1
                            });
                            if at == 0 {
                                '.'
                            } else {
                                (b'a' + ((at - 1) % 26) as u8) as char
                            }
                        })
                        .collect();
                    if marks.chars().any(|c| c != '.') {
                        println!("    {marks}");
                    }
                }
            }
        }
    }
}
