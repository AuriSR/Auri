//! NVDA's Visual Highlight on a Wayland desktop that lets Auri put sheets
//! above everything (`wayland_overlay.rs`).
//!
//! On each screen with a frame on it lies a sheet that is seen through, and
//! on that the lines of the frames: a surface each for the line at the top,
//! at the bottom and at the sides, so that a frame around a large window
//! costs little memory. They are drawn anew when a frame moves, and appear
//! together. Without a frame there is no sheet.

use crate::compositor::{turn, waker, Waker, Woken};
use crate::visual_highlight::{outline, style, Style, KINDS};
use crate::wayland_overlay::{Layers, MOST_CLOSED};
use auri_ax::Rect;
use auri_core::{Frame, FrameKind, Highlighter, ScreenArea};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::{mpsc, Mutex, PoisonError};
use wayland_client::protocol::{wl_subsurface::WlSubsurface, wl_surface::WlSurface};
use wayland_client::QueueHandle;

/// NVDA's Visual Highlight on the compositor of the session.
#[derive(Default)]
pub(crate) struct LayerHighlighter {
    /// What the drawing thread is told; `None` before it started, and after it ended.
    thread: Mutex<Option<(mpsc::Sender<Vec<Frame>>, Waker)>>,
}

impl Highlighter for LayerHighlighter {
    fn show(&self, frames: &[Frame]) {
        let mut thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((tell, waker)) = thread.as_ref() {
            if tell.send(frames.to_vec()).is_ok() {
                return waker.wake();
            }
        }
        *thread = None;
        if frames.is_empty() {
            return;
        }
        let Ok((waker, woken)) = waker() else { return };
        let (tell, told) = mpsc::channel();
        let _ = tell.send(frames.to_vec());
        match std::thread::Builder::new().name("auri-highlight".into()).spawn(move || draw(&told, &woken)) {
            Ok(_) => *thread = Some((tell, waker)),
            Err(e) => tracing::warn!(error = %e, "the visual highlight could not be started"),
        }
    }
}

/// A line of a frame: where it is, and the parts of it that have the colour, from its corner.
type Line = (Rect, Vec<Rect>);

/// The lines of the frame around `rect` on `screen`: top, bottom, left and right.
fn lines(rect: Rect, style: Style, screen: Rect) -> [Option<Line>; 4] {
    let (frame, pieces) = outline(rect, style);
    let pieces: Vec<Rect> =
        pieces.iter().map(|p| Rect::new(frame.x + i32::from(p.x), frame.y + i32::from(p.y), i32::from(p.width), i32::from(p.height))).collect();
    let t = style.width.min(frame.width / 2).min(frame.height / 2).max(1);
    let between = (frame.y + t, frame.height - 2 * t);
    [
        Rect::new(frame.x, frame.y, frame.width, t),
        Rect::new(frame.x, frame.bottom() - t, frame.width, t),
        Rect::new(frame.x, between.0, t, between.1),
        Rect::new(frame.right() - t, between.0, t, between.1),
    ]
    .map(|line| {
        // What is off the screen would be on the next one.
        let line = line.intersection(&screen)?;
        let inside = pieces.iter().filter_map(|piece| piece.intersection(&line));
        Some((line, inside.map(|p| Rect::new(p.x - line.x, p.y - line.y, p.width, p.height)).collect()))
    })
}

/// The screen most of `rect` is on.
fn screen_of(rect: Rect, screens: impl Iterator<Item = (u32, Rect)>) -> Option<(u32, Rect, Rect)> {
    let on = screens.filter_map(|(name, screen)| Some((name, screen, rect.intersection(&screen)?)));
    on.max_by_key(|(.., part)| i64::from(part.width) * i64::from(part.height))
}

/// A line drawn on a sheet.
struct Drawn {
    surface: WlSurface,
    place: WlSubsurface,
}

impl Drawn {
    fn destroy(self) {
        self.place.destroy();
        self.surface.destroy();
    }
}

/// The lines on the sheets, by the screen, the frame and the side.
type AllDrawn = HashMap<(u32, FrameKind, usize), Drawn>;

/// Take the sheet of the screen `name` away, with what is on it.
fn clear(layers: &mut Layers, drawn: &mut AllDrawn, name: u32) {
    let gone: Vec<_> = drawn.keys().filter(|(on, ..)| *on == name).copied().collect();
    gone.iter().filter_map(|key| drawn.remove(key)).for_each(Drawn::destroy);
    if let Some(sheet) = layers.sheets.remove(&name) {
        sheet.destroy();
    }
}

/// Draw `frames`, each on the screen most of it is on, on the sheets that are ready.
fn redraw(layers: &mut Layers, drawn: &mut AllDrawn, frames: &[Frame], queue: &QueueHandle<Layers>) -> Option<()> {
    let screens: Vec<(u32, Rect)> = layers.screens.all.iter().filter_map(|(name, screen)| Some((*name, screen.area()?))).collect();
    let mut on: HashMap<u32, HashMap<FrameKind, [Option<Line>; 4]>> = HashMap::new();
    for kind in KINDS {
        // The place of a window that the desktop does not tell is not known here: no frame.
        let ScreenArea::Screen(rect) = frames.iter().find(|f| f.kind == kind).map_or(ScreenArea::Screen(Rect::default()), |f| f.place) else {
            continue;
        };
        if let Some((name, screen, seen)) = screen_of(rect, screens.iter().copied()) {
            on.entry(name).or_default().insert(kind, lines(seen, style(kind), screen));
        }
    }
    for (name, screen) in screens {
        let Some(frames) = on.remove(&name) else {
            clear(layers, drawn, name);
            continue;
        };
        if !layers.sheets.contains_key(&name) {
            layers.put_sheet(name, "highlight", queue)?;
        }
        if !layers.sheets[&name].ready {
            continue;
        }
        let parent = layers.sheets[&name].surface.clone();
        for kind in KINDS {
            let mut lines = frames.get(&kind).cloned().unwrap_or_default();
            for (side, line) in lines.iter_mut().enumerate() {
                let key = (name, kind, side);
                let Some((place, pieces)) = line.take() else {
                    if let Some(gone) = drawn.remove(&key) {
                        gone.destroy();
                    }
                    continue;
                };
                if let Entry::Vacant(free) = drawn.entry(key) {
                    let surface = layers.surface(queue)?;
                    let place = layers.subcompositor.as_ref()?.get_subsurface(&surface, &parent, queue, ());
                    free.insert(Drawn { surface, place });
                }
                let (r, g, b) = style(kind).color;
                let color = u32::from_be_bytes([0xFF, r, g, b]);
                let paint = |x: i32, y: i32| if pieces.iter().any(|p| p.contains(x, y)) { color } else { 0 };
                let picture = layers.picture((place.width, place.height), paint, queue)?;
                let line = &drawn[&key];
                line.place.set_position(place.x - screen.x, place.y - screen.y);
                line.surface.attach(Some(&picture), 0, 0);
                line.surface.damage(0, 0, place.width, place.height);
                line.surface.commit();
            }
        }
        // The lines appear with the sheet they are on.
        let clear = layers.picture((1, 1), |_, _| 0, queue)?;
        parent.attach(Some(&clear), 0, 0);
        parent.damage(0, 0, i32::MAX, i32::MAX);
        parent.commit();
    }
    Some(())
}

/// Draw the frames `told`, until Auri lets go of it or the compositor ends.
fn draw(told: &mpsc::Receiver<Vec<Frame>>, woken: &Woken) {
    let Some((mut queue, mut layers)) = Layers::connect() else { return };
    let handle = queue.handle();
    let (mut drawn, mut frames, mut closed) = (AllDrawn::new(), Vec::new(), 0);
    loop {
        loop {
            match told.try_recv() {
                // Only the newest frames matter.
                Ok(newer) => (frames, layers.changed, closed) = (newer, true, 0),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        for name in std::mem::take(&mut layers.closed) {
            clear(&mut layers, &mut drawn, name);
            closed += 1;
        }
        if closed > MOST_CLOSED {
            return tracing::warn!("no visual highlight: the compositor takes it away");
        }
        if std::mem::take(&mut layers.changed) && redraw(&mut layers, &mut drawn, &frames, &handle).is_none() {
            return tracing::warn!("the visual highlight could not be drawn");
        }
        if let Err(why) = turn(&mut queue, &mut layers, Some(woken), None) {
            return tracing::info!("no visual highlight any more: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { x: 1920, y: 0, width: 1280, height: 800 };

    #[test]
    fn a_frame_is_four_lines_around_the_object() {
        let all = lines(Rect::new(2020, 100, 40, 20), style(FrameKind::FocusNavigator), SCREEN).map(Option::unwrap);
        let places = all.clone().map(|(place, _)| place);
        assert_eq!(places, [Rect::new(2012, 92, 56, 5), Rect::new(2012, 123, 56, 5), Rect::new(2012, 97, 5, 26), Rect::new(2063, 97, 5, 26)]);
        assert_eq!(all[2].1, [Rect::new(0, 0, 5, 26)], "a line that is not dashed is one piece");
        let [Some((_, top)), ..] = lines(Rect::new(2020, 100, 40, 20), style(FrameKind::Focus), SCREEN) else { panic!() };
        assert_eq!(top, [Rect::new(0, 0, 15, 5), Rect::new(20, 0, 15, 5), Rect::new(40, 0, 15, 5)]);
    }

    #[test]
    fn a_line_beside_the_screen_is_not_drawn_on_the_next_one() {
        // The whole of the screen: all lines but a part of none are outside.
        assert_eq!(lines(SCREEN, style(FrameKind::BrowseMode), SCREEN), [None, None, None, None]);
        let [top, _, left, right] = lines(Rect::new(1922, 100, 40, 20), style(FrameKind::BrowseMode), SCREEN);
        // One pixel of the line at the left is cut off, and as much at the start of the top.
        assert_eq!((top.unwrap().0, left.unwrap().0, right.unwrap().0.x), (Rect::new(1920, 97, 45, 2), Rect::new(1920, 99, 1, 22), 1963));
    }

    #[test]
    fn a_frame_is_on_the_screen_most_of_it_is_on() {
        let screens = [(1, Rect::new(0, 0, 1920, 1080)), (2, SCREEN)];
        let on = |rect| screen_of(rect, screens.into_iter());
        assert_eq!(on(Rect::new(1900, 10, 100, 20)), Some((2, SCREEN, Rect::new(1920, 10, 80, 20))));
        assert_eq!(on(Rect::new(5000, 10, 100, 20)), None);
        assert_eq!(on(Rect::default()), None);
    }
}
