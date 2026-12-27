//! What is seen of the terminal that has focus, beside its text: which
//! program is in front in it, and in which colours its rows are drawn.
//!
//! The colours come from two sources. The screen itself tells on what every
//! cell stands, and whether a cursor is at the caret (an X session). The
//! terminal tells how its characters are drawn through the platform's
//! accessibility, which leaves out reverse video in one and is behind the
//! screen in another: where the two do not agree on the ground, the screen
//! is believed and nothing is said of the character. Without the screen the
//! terminal's word is all there is.
//!
//! Neither is asked for while a shell waits or a command writes its lines:
//! only for a program that takes single keys, and when there is something
//! below the caret.

use super::*;
use auri_ax::{Rect, StyleRun, TextStyle};
use auri_terminal::{Color, Front, Glimpse, Outside, Rows, Runs, Style};

/// How soon after a key a cursor that blinks still shows.
const SHOWN_AFTER_KEY: Duration = Duration::from_millis(400);
/// How long a cursor that blinks may be out of sight.
const BLINK: Duration = Duration::from_millis(1300);
/// How many cells from the end of a row's text on the cursor is looked for.
const AFTER_THE_END: u16 = 3;
/// Colours a screen may have before it is taken for a picture.
const MOST_COLOURS: usize = 200;
/// Terminals of which it is kept what was seen.
const MOST_KEPT: usize = 32;

type Rgb = [u8; 3];

/// What is kept of a terminal, also while the focus is elsewhere.
#[derive(Default)]
pub(in crate::core) struct Sight {
    pub(super) outside: Outside,
    pub(super) front: Option<Front>,
    /// The ground of the terminal itself, as the screen and as the terminal tell it.
    ground: Option<Rgb>,
    own_ground: Option<String>,
    /// A cursor was seen at the caret, or as many cells after the end of its
    /// row's text; since when none was.
    cursor: Option<u16>,
    unseen: Option<Tick>,
    /// The user was in a dialog when the terminal was left.
    pub(super) in_dialog: bool,
    /// The program whose cursor that is.
    program: String,
}

impl Sight {
    /// A program that takes single keys is in front.
    pub(super) fn draws(&self) -> bool {
        self.front.as_ref().is_some_and(Front::draws)
    }

    /// Whether the terminal's cursor shows, from whether one was seen now:
    /// how many cells after the caret.
    fn shows_cursor(&mut self, seen: Option<u16>, key: Option<Duration>) -> Option<u16> {
        let program = self.front.as_ref().map(|f| f.name.clone()).unwrap_or_default();
        let another = program != self.program;
        self.program = program;
        if seen.is_some() {
            self.unseen = None;
            self.cursor = seen;
        } else {
            let unseen = *self.unseen.get_or_insert_with(Tick::now);
            if another || key.is_some_and(|ago| ago < SHOWN_AFTER_KEY) || unseen.elapsed() > BLINK {
                self.cursor = None;
            }
        }
        self.cursor
    }
}

/// A colour as a toolkit names it: three numbers, up to 255 or up to 65535.
fn colour(name: &str) -> Option<Rgb> {
    let parts: Vec<u32> = name.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
    let [r, g, b] = parts[..] else { return None };
    let small = |n: u32| if [r, g, b].iter().any(|n| *n > 255) { (n / 257).min(255) as u8 } else { n as u8 };
    Some([small(r), small(g), small(b)])
}

/// True for two colours nobody tells apart.
fn near(a: Rgb, b: Rgb) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
}

fn painted(colour: Option<Rgb>, plain: Option<Rgb>) -> Color {
    match colour {
        Some([r, g, b]) if Some([r, g, b]) != plain => Color::Rgb(r, g, b),
        _ => Color::Default,
    }
}

/// How a character is drawn, as the terminal tells it: its style, and its ground as a colour.
fn told(style: &TextStyle, own: Option<Rgb>) -> (Style, Option<Rgb>) {
    let (text, ground) = (colour(&style.color), colour(&style.background));
    let mut flags = 0;
    for (has, flag) in
        [(style.bold, Style::BOLD), (style.italic, Style::ITALIC), (style.underline, Style::UNDERLINE), (style.strikethrough, Style::STRIKE)]
    {
        flags |= if has { flag } else { 0 };
    }
    if style.exchanged {
        return (Style { fg: Color::Default, bg: painted(text, None), flags }, text);
    }
    (Style { fg: painted(text, None), bg: painted(ground, own), flags }, ground)
}

/// Takes the cell at `caret` for a cursor when it stands on what the text
/// before it is lit with, and nothing after it is: a block cursor has the
/// colour of a bar that is reversed. So a pager has its own words at the
/// left of a row; a bar that ends in a blank of its own begins with one
/// too, but in the `last` row of the screen, where nothing is chosen.
fn cursor_ends_bar(grounds: &mut [Rgb], line: &auri_terminal::Line, caret: usize, last: bool) -> bool {
    if caret == 0 || line.width() != caret || caret >= grounds.len() || grounds[caret - 1] != grounds[caret] {
        return false;
    }
    let lit = grounds[caret];
    let from = grounds[..caret].iter().rposition(|g| *g != lit).map_or(0, |at| at + 1);
    let after = grounds.get(caret + 1).copied().filter(|g| *g != lit);
    match after {
        Some(after) if from == 0 && (last || line.at(0) != ' ') => {
            grounds[caret] = after;
            true
        }
        _ => false,
    }
}

/// Characters drawn over the whole of their cell: what is seen there is not what they stand on.
fn covers(c: char) -> bool {
    matches!(c, '\u{2580}'..='\u{259f}' | '\u{e0a0}'..='\u{e0d7}')
}

/// The commonest of some values; of two as common, the lesser.
fn commonest<T: std::hash::Hash + Ord>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut counts: HashMap<T, usize> = HashMap::new();
    values.for_each(|v| *counts.entry(v).or_default() += 1);
    counts.into_iter().max_by(|(a, n), (b, m)| n.cmp(m).then_with(|| b.cmp(a))).map(|(v, _)| v)
}

/// The runs of a row, from what the screen shows (`seen`, a colour for each
/// column) and what the terminal tells (`styles`, by the characters of the row).
fn runs_of(line: &auri_terminal::Line, seen: Option<&[Rgb]>, styles: &[StyleRun], ground: Option<Rgb>, own: Option<Rgb>, columns: usize) -> Runs {
    // By column, what the terminal tells of the character there.
    let mut by_column: Vec<Option<(Style, Option<Rgb>)>> = vec![None; columns];
    for run in styles {
        let style = told(&run.style, own);
        let (from, to) = (line.column_of(run.start), line.column_of(run.end));
        by_column[from.min(columns)..to.min(columns)].fill(Some(style));
    }
    let mut runs: Runs = Vec::new();
    let mut beside = ground;
    // One terminal tells its own ground of every character, whatever they stand on.
    let mut believed = true;
    for (column, known) in by_column.iter().enumerate() {
        let style = match seen.map(|row| row[column]) {
            None => known.map_or(Style::default(), |(style, _)| style),
            Some(_) if covers(line.at(column)) => {
                known.filter(|_| believed).map_or(Style { bg: painted(beside, ground), ..Style::default() }, |(style, _)| style)
            }
            Some(shown) => {
                beside = Some(shown);
                believed = known.is_none_or(|(_, told)| told.or(ground) == Some(shown));
                let bg = painted(Some(shown), ground);
                match known {
                    // What the terminal says of a character on another ground is not what is on the screen.
                    Some((style, told)) if told.or(ground) == Some(shown) => Style { bg, ..*style },
                    _ => Style { bg, ..Style::default() },
                }
            }
        };
        if runs.last().is_none_or(|(_, last)| *last != style) {
            runs.push((column as u16, style));
        }
    }
    runs.push((columns as u16, Style::default()));
    runs
}

impl<P: Provider> Core<P> {
    /// Ask the system which program is in front in the terminal.
    pub(super) async fn terminal_program(&self, node: &NodeId) -> Option<TerminalFront> {
        let host = self.host.clone().filter(|_| self.cfg.terminal_programs)?;
        let process = self.provider.process(node).await?;
        // A key pressed before the focus came to the terminal went elsewhere.
        let key = self.last_key.map(|k| k.pressed.elapsed());
        let typed_in = self.text.as_ref().map(|t| t.adopted.elapsed()).filter(|came| key.is_some_and(|ago| ago < *came));
        host.terminal_front(TerminalAsk { node: node.clone(), process, typed_in }).await
    }

    /// What was kept of this terminal, or a beginning.
    pub(super) fn kept_sight(&mut self, node: &NodeId) -> Sight {
        self.sights.remove(node).unwrap_or_default()
    }

    pub(super) fn keep_sight(&mut self, node: &NodeId, sight: Sight) {
        if self.sights.len() >= MOST_KEPT {
            self.sights.clear();
        }
        self.sights.insert(node.clone(), sight);
    }

    /// Where the rows are on the screen: from the places of three of their characters.
    async fn cells_ask(&self, node: &NodeId, rows: &Rows, base: i32, columns: usize) -> Option<CellsAsk> {
        let place = |row: usize, column: usize| (row, column, base + (rows.starts[row] + rows.lines[row].offset_of(column)) as i32);
        let wide = (0..rows.lines.len()).max_by_key(|r| rows.lines[*r].width()).filter(|r| rows.lines[*r].width() > 1)?;
        let last = (0..rows.lines.len()).rev().find(|r| rows.lines[*r].width() > 0)?;
        let end = rows.lines[wide].column_of(rows.lines[wide].offset_of(rows.lines[wide].width()) - 1);
        let (first, across, down) =
            (place(wide, 0), place(wide, end), place(if last == wide { rows.lines.iter().position(|l| l.width() > 0)? } else { last }, 0));
        let ask = |at: (usize, usize, i32)| self.provider.character_extents(node, at.2);
        let (a, b, c) = tokio::join!(ask(first), ask(across), ask(down));
        let (a, b, c) = (a.ok()?, b.ok()?, c.ok()?);
        // The places are what the terminal says: in numbers that hold any of them.
        let count = rows.lines.len() as i64;
        let far = |to: i32, from: i32| i64::from(to) - i64::from(from);
        let width = far(b.x, a.x) * columns as i64 / (across.1 as i64).max(1);
        let between = down.0 as i64 - first.0 as i64;
        let height = if between == 0 { i64::from(a.height) * count } else { far(c.y, a.y) * count / between };
        let y = i64::from(a.y) - first.0 as i64 * height / count;
        let area = Rect { x: a.x, y: i32::try_from(y).ok()?, width: i32::try_from(width).ok()?, height: i32::try_from(height).ok()? };
        let area = self.on_the_screen(node, area).await?;
        let caret = rows.cursor;
        let goes_on = rows.lines.get(caret.0 as usize).is_some_and(|line| line.width() > caret.1 as usize);
        Some(CellsAsk { area, columns: columns as u16, rows: count as u16, caret, look: if goes_on { 1 } else { AFTER_THE_END } })
    }

    /// The colours of the rows, and whether a cursor shows (how many cells
    /// after the caret), where that can be known.
    async fn terminal_colours(
        &self,
        node: &NodeId,
        sight: &mut Sight,
        rows: &Rows,
        base: i32,
        columns: usize,
    ) -> (Option<Vec<Runs>>, Option<Option<u16>>) {
        let ask = match &self.host {
            Some(_) => self.cells_ask(node, rows, base, columns).await,
            None => None,
        };
        tracing::debug!(?ask, "the screen is asked for the colours of a terminal");
        let cells = match (&self.host, ask) {
            (Some(host), Some(ask)) => host.terminal_cells(ask).await,
            _ => None,
        };
        let mut cells = cells.filter(|cells| cells.grounds.len() == rows.lines.len() * columns);
        if let (Some(cells), Some(line)) = (cells.as_mut().filter(|c| c.cursor.is_none()), rows.lines.get(rows.cursor.0 as usize)) {
            let start = rows.cursor.0 as usize * columns;
            let last = rows.cursor.0 as usize + 1 == rows.lines.len();
            cells.cursor = cursor_ends_bar(&mut cells.grounds[start..start + columns], line, rows.cursor.1 as usize, last).then_some(rows.cursor.1);
        }
        tracing::debug!(seen = cells.is_some(), cursor = ?cells.as_ref().map(|c| c.cursor), "the screen was asked");
        let key = self.last_key.map(|k| k.pressed.elapsed());
        let cursor = cells.as_ref().map(|cells| sight.shows_cursor(cells.cursor.map(|at| at.saturating_sub(rows.cursor.1)), key));
        let mut cells = cells.filter(|cells| cells.grounds.iter().collect::<std::collections::HashSet<_>>().len() <= MOST_COLOURS);
        if let Some(cells) = cells.as_ref().filter(|_| sight.ground.is_none()) {
            sight.ground = commonest(cells.grounds.iter().copied());
        }
        // The shadow of a title bar on the first row is no colour of its own.
        if let (Some(cells), Some(ground)) = (cells.as_mut(), sight.ground) {
            cells.grounds.iter_mut().filter(|g| near(**g, ground)).for_each(|g| *g = ground);
        }
        // Which rows hold characters, and where in the text these are.
        let held: Vec<usize> = (0..rows.lines.len()).filter(|r| !rows.lines[*r].is_blank()).collect();
        let stretch = |row: &usize| {
            let (line, start) = (&rows.lines[*row], base + rows.starts[*row] as i32);
            (start, start + line.offset_of(line.width()) as i32)
        };
        let stretches: Vec<(i32, i32)> = held.iter().map(stretch).collect();
        let told = self.provider.stretch_styles(node, &stretches).await.ok().filter(|told| told.len() == held.len());
        if cells.is_none() && told.is_none() {
            return (None, cursor);
        }
        let mut styles: Vec<Vec<StyleRun>> = vec![Vec::new(); rows.lines.len()];
        for (row, runs) in held.iter().zip(told.unwrap_or_default()) {
            styles[*row] = runs;
        }
        if sight.own_ground.is_none() {
            let grounds = styles.iter().flatten().flat_map(|run| std::iter::repeat_n(run.style.background.clone(), run.end - run.start));
            sight.own_ground = commonest(grounds);
        }
        let own = sight.own_ground.as_deref().and_then(colour);
        let runs = rows
            .lines
            .iter()
            .enumerate()
            .map(|(row, line)| {
                let seen = cells.as_ref().map(|cells| &cells.grounds[row * columns..(row + 1) * columns]);
                runs_of(line, seen, &styles[row], sight.ground, own, columns)
            })
            .collect();
        (Some(runs), cursor)
    }

    /// Everything that is seen of the terminal, whose text is `text` from
    /// the character `base` on, the caret after `caret` characters of it.
    pub(super) async fn glimpse(&self, node: &NodeId, sight: &mut Sight, text: &str, base: i32, caret: usize, size: Option<(u16, u16)>) -> Glimpse {
        let columns = size.map(|(columns, _)| columns as usize).filter(|c| *c > 0);
        let mut rows = Rows::of(text, caret, columns);
        if let Some((_, most)) = size {
            rows = rows.last(most as usize);
        }
        let waits = sight.front.as_ref().is_some_and(|f| f.shell);
        // The terminal's own ground is learned while the shell has it.
        let wanted = sight.draws() || rows.below() || (waits && sight.ground.is_none() && sight.own_ground.is_none());
        let (runs, cursor) = if wanted && self.cfg.terminal_programs {
            let widest = rows.lines.iter().map(auri_terminal::Line::width).max().unwrap_or(0).max(rows.cursor.1 as usize + 1);
            self.terminal_colours(node, sight, &rows, base, columns.unwrap_or(widest)).await
        } else {
            (None, None)
        };
        if let Some(after) =
            cursor.flatten().filter(|_| rows.lines.get(rows.cursor.0 as usize).is_none_or(|line| line.width() <= rows.cursor.1 as usize))
        {
            rows.cursor.1 += after;
        }
        Glimpse { rows, columns, runs, front: sight.front.clone(), cursor: cursor.map(|c| c.is_some()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_as_toolkits_name_them() {
        assert_eq!(colour("0,0,43690"), Some([0, 0, 170]));
        assert_eq!(colour("181,189,104"), Some([181, 189, 104]));
        assert_eq!((colour("red"), colour("1,2")), (None, None));
    }

    #[test]
    fn a_block_stands_on_what_is_beside_it_where_the_terminal_tells_no_grounds() {
        let (own, dialog, lit) = ([0, 0, 0], [170, 170, 170], [170, 0, 0]);
        let line = auri_terminal::row_of_text(" Homenest ▂▄▆_  ▒ ");
        // The blocks are seen in the colour they are drawn in, not in that of their ground.
        let mut seen = vec![dialog; 18];
        seen[1..14].fill(lit);
        seen[10..13].fill([9, 9, 9]);
        seen[16] = [9, 9, 9];
        let ground = |runs: &Runs, column: u16| runs.iter().rev().find(|(from, _)| *from <= column).map(|(_, style)| style.bg);
        let told = |background: &str| [StyleRun { start: 0, end: 18, style: TextStyle { background: background.into(), ..TextStyle::default() } }];
        // One terminal says of every character that it stands on the terminal's own ground.
        let runs = runs_of(&line, Some(&seen), &told("0,0,0"), Some(own), Some(own), 18);
        for column in 1..14 {
            assert_eq!(ground(&runs, column), Some(Color::Rgb(170, 0, 0)), "{column}");
        }
        assert_eq!(ground(&runs, 16), Some(Color::Rgb(170, 170, 170)));
        // Another says what they stand on: a block is believed to stand on that.
        let seen = [vec![dialog; 16], vec![[9, 9, 9]; 2]].concat();
        let runs = runs_of(&line, Some(&seen), &told("170,170,170"), Some(own), Some(own), 18);
        assert_eq!(ground(&runs, 16), Some(Color::Rgb(170, 170, 170)));
    }

    #[test]
    fn a_cursor_after_a_bar_is_no_part_of_it() {
        let (dark, lit) = ([0, 0, 0], [170, 170, 170]);
        let bar = |text: &str, bright: std::ops::Range<usize>, last: bool| {
            let mut grounds = vec![dark; 12];
            grounds[bright].fill(lit);
            let line = auri_terminal::row_of_text(text);
            let cursor = cursor_ends_bar(&mut grounds, &line, line.width(), last);
            (cursor, grounds.iter().filter(|g| **g == lit).count())
        };
        // The name of a file at the foot of a pager, and the cursor after it.
        assert_eq!(bar("lines.txt", 0..10, false), (true, 9));
        assert_eq!(bar(" Page 1", 0..8, true), (true, 7));
        // A bar that ends in a blank of its own, one that goes on, none at all.
        assert_eq!(bar(" Display", 0..9, false), (false, 9));
        assert_eq!(bar("Display", 0..12, true), (false, 12));
        assert_eq!(bar("Display", 0..0, true), (false, 0));
        // The last word of a row of keys.
        assert_eq!(bar("F10Quit", 3..8, true), (false, 5));
    }

    #[test]
    fn the_screen_is_believed_where_the_terminal_says_something_else() {
        let line = auri_terminal::row_of_text("ab cd");
        let style = |fg: &str, bg: &str| TextStyle { color: fg.into(), background: bg.into(), ..Default::default() };
        let told = [StyleRun { start: 0, end: 5, style: style("9,9,9", "0,0,0") }];
        let (black, white) = ([0, 0, 0], [255, 255, 255]);
        let seen = [black, black, black, white, white, black];
        let runs = runs_of(&line, Some(&seen), &told, Some(black), Some(black), 6);
        let ink = Style { fg: Color::Rgb(9, 9, 9), ..Style::default() };
        assert_eq!(runs, [(0, ink), (3, Style { bg: Color::Rgb(255, 255, 255), ..Style::default() }), (5, Style::default()), (6, Style::default())]);
        // Without the screen, what the terminal says; a bar exchanged is one on another ground.
        let bar = [StyleRun { start: 0, end: 5, style: TextStyle { exchanged: true, ..style("9,9,9", "0,0,0") } }];
        assert_eq!(runs_of(&line, None, &bar, None, Some(black), 6)[0], (0, Style { bg: Color::Rgb(9, 9, 9), ..Style::default() }));
    }
}
