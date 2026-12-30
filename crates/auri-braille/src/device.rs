//! The display, kept: a task that takes it from BRLTTY whenever BRLTTY
//! offers one, writes what the state owner shows with the cursor blinking
//! as NVDA's does, and tells the state owner of the display and its keys.
//!
//! While BRLTTY is not running, or drives no display, the task looks again
//! every few seconds, without a word: most computers have no display, and
//! one plugged in later is found then.

use crate::brlapi::{self, Address, Auth, Display};
use crate::keys::{self, Key};
use std::time::Duration;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

/// How long between looks for a display.
pub const RETRY: Duration = Duration::from_secs(3);
/// How long the cursor is shown, and then not, until a frame says otherwise.
const BLINK: Duration = Duration::from_millis(500);

/// What the display is to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub cells: Vec<u8>,
    /// The cell of the cursor, and its dots.
    pub cursor: Option<(usize, u8)>,
    /// How long the cursor is shown, and then not; `None`: it does not blink.
    pub blink: Option<Duration>,
}

impl Frame {
    /// The cells with the cursor drawn in them, or not.
    fn drawn(&self, cursor_up: bool) -> Vec<u8> {
        let mut cells = self.cells.clone();
        if let (Some((at, dots)), true) = (self.cursor, cursor_up || self.blink.is_none()) {
            if let Some(cell) = cells.get_mut(at) {
                *cell |= dots;
            }
        }
        cells
    }
}

/// What the state owner sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// Take a display when there is one (true), or let it go and stop looking.
    Use(bool),
    Show(Frame),
    /// The ranges of key codes to take from BRLTTY from now on ([`crate::keys::accepted`]).
    Keys(Vec<(u64, u64)>),
}

/// What the task tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayNews {
    /// A display was taken: what it shows is to be sent anew, for its size.
    Connected(Display),
    /// It was lost (unplugged, BRLTTY stopped), or let go.
    Lost,
    Key(Key),
}

/// Where the display is and how to take it.
#[derive(Clone, Debug)]
pub struct Source {
    pub address: Address,
    pub auth: Auth,
    pub tty: Vec<u32>,
}

impl Source {
    /// As BrlAPI's client library finds them: `BRLAPI_HOST`, `BRLAPI_AUTH`, and the session's terminal.
    pub fn from_env() -> Source {
        Source { address: Address::from_env(), auth: Auth::from_env(), tty: brlapi::tty_path() }
    }
}

/// Start the task; it ends when the sender is dropped.
pub fn spawn(source: Source) -> (UnboundedSender<Out>, UnboundedReceiver<DisplayNews>) {
    let (out, rx) = mpsc::unbounded_channel();
    let (news, told) = mpsc::unbounded_channel();
    tokio::spawn(keep(source, rx, news));
    (out, told)
}

async fn keep(source: Source, mut rx: UnboundedReceiver<Out>, news: UnboundedSender<DisplayNews>) {
    let mut wanted = false;
    let mut said_why = None::<String>;
    // NVDA's keys, until told otherwise.
    let built_in: Vec<&str> = keys::BUILT_IN.iter().map(|(name, _)| *name).collect();
    let mut asked = keys::accepted(&built_in, false);
    loop {
        if !wanted {
            match rx.recv().await {
                Some(Out::Use(w)) => wanted = w,
                Some(Out::Keys(k)) => asked = k,
                Some(Out::Show(_)) => {}
                None => return,
            }
            continue;
        }
        match brlapi::connect(&source.address, &source.auth, &source.tty, &asked).await {
            Ok((link, taken, keys)) => {
                tracing::info!(driver = %taken.driver, columns = taken.columns, rows = taken.rows, "braille display taken");
                said_why = None;
                if news.send(DisplayNews::Connected(taken)).is_err() {
                    return link.close().await;
                }
                match drive(link, keys, &mut rx, &news, &mut asked).await {
                    Ended::Gone => {
                        tracing::info!("braille display lost");
                        let _ = news.send(DisplayNews::Lost);
                    }
                    Ended::LetGo => {
                        wanted = false;
                        let _ = news.send(DisplayNews::Lost);
                    }
                    Ended::Done => return,
                }
            }
            Err(e) => {
                let why = e.to_string();
                if said_why.as_deref() != Some(&why) {
                    tracing::debug!(error = %why, "no braille display");
                    said_why = Some(why);
                }
                // Wait to look again, hearing meanwhile whether to stop.
                let wait = tokio::time::sleep(RETRY);
                tokio::pin!(wait);
                loop {
                    tokio::select! {
                        _ = &mut wait => break,
                        out = rx.recv() => match out {
                            Some(Out::Use(false)) => { wanted = false; break }
                            Some(Out::Keys(k)) => asked = k,
                            Some(_) => {}
                            None => return,
                        },
                    }
                }
            }
        }
    }
}

enum Ended {
    /// The server went away.
    Gone,
    /// Asked to let the display go.
    LetGo,
    /// The state owner is gone.
    Done,
}

async fn drive(
    mut link: brlapi::Link,
    mut keys: UnboundedReceiver<u64>,
    rx: &mut UnboundedReceiver<Out>,
    news: &UnboundedSender<DisplayNews>,
    asked: &mut Vec<(u64, u64)>,
) -> Ended {
    let mut frame = Frame::default();
    let mut cursor_up = true;
    let every = |period: Duration| {
        let mut blink = tokio::time::interval(period.max(Duration::from_millis(50)));
        blink.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        blink
    };
    let mut blink = every(BLINK);
    loop {
        tokio::select! {
            out = rx.recv() => match out {
                Some(Out::Show(f)) => {
                    frame = f;
                    // A new frame shows its cursor at once, and the blinking starts again.
                    cursor_up = true;
                    if frame.blink.is_some_and(|period| period != blink.period()) {
                        blink = every(frame.blink.unwrap_or(BLINK));
                    }
                    blink.reset();
                    if link.write(&frame.drawn(cursor_up)).await.is_err() {
                        return Ended::Gone;
                    }
                }
                Some(Out::Keys(k)) => {
                    *asked = k;
                    if link.accept(asked).await.is_err() {
                        return Ended::Gone;
                    }
                }
                Some(Out::Use(true)) => {}
                Some(Out::Use(false)) => {
                    link.close().await;
                    return Ended::LetGo;
                }
                None => {
                    link.close().await;
                    return Ended::Done;
                }
            },
            code = keys.recv() => match code {
                Some(code) => {
                    if let Some(key) = keys::decode(code) {
                        if news.send(DisplayNews::Key(key)).is_err() {
                            link.close().await;
                            return Ended::Done;
                        }
                    }
                }
                None => return Ended::Gone,
            },
            _ = blink.tick(), if frame.blink.is_some() && frame.cursor.is_some() => {
                cursor_up = !cursor_up;
                if link.write(&frame.drawn(cursor_up)).await.is_err() {
                    return Ended::Gone;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_is_drawn_when_it_is_up_or_does_not_blink() {
        let frame = Frame { cells: vec![1, 2, 3], cursor: Some((1, 0xC0)), blink: Some(BLINK) };
        assert_eq!(frame.drawn(true), [1, 0xC2, 3]);
        assert_eq!(frame.drawn(false), [1, 2, 3]);
        let steady = Frame { blink: None, ..frame };
        assert_eq!(steady.drawn(false), [1, 0xC2, 3]);
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_is_looked_for_until_asked_and_a_missing_server_is_looked_for_again_quietly() {
        let dir = std::env::temp_dir().join(format!("auri-braille-test-{}", std::process::id()));
        let source = Source { address: Address::Local(dir.join("0")), auth: Auth::default(), tty: vec![] };
        let (out, mut news) = spawn(source);
        out.send(Out::Use(true)).unwrap();
        tokio::time::sleep(RETRY * 3).await;
        assert!(news.try_recv().is_err(), "no display, nothing told");
        out.send(Out::Use(false)).unwrap();
        drop(out);
        assert_eq!(news.recv().await, None, "the task ends with its sender");
    }
}
