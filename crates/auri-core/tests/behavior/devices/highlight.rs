//! NVDA's Visual Highlight, as the state owner works it: one frame around
//! the focus that is the navigator object, two once object navigation goes
//! elsewhere, places in the window where the toolkit tells none on the
//! screen, and the settings.
use auri_ax::{AxEvent, EventKind, Rect, Role, State};
use auri_control::{CoreLink, HighlightSettings};
use auri_core::{Core, CoreConfig, EventQueue, Frame, FrameKind, ScreenArea, Highlighter, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

use crate::support::profiles;

const PLAY: u32 = 12;
const BANNER: u32 = 13;
const HIDDEN: u32 = 14;

/// What was drawn, each time.
#[derive(Default)]
struct Drawn(Mutex<Vec<Vec<Frame>>>);

struct Recorder(Arc<Drawn>);

impl Highlighter for Recorder {
    fn show(&self, frames: &[Frame]) {
        self.0 .0.lock().unwrap().push(frames.to_vec());
    }
}

/// A screen that can be made black.
struct Black;

impl auri_core::Curtain for Black {
    fn raise(&self) -> futures_util::future::BoxFuture<'static, bool> {
        Box::pin(async { true })
    }
    fn lower(&self) -> futures_util::future::BoxFuture<'static, ()> {
        Box::pin(async {})
    }
}

struct Harness {
    drawn: Arc<Drawn>,
    queue: Arc<EventQueue>,
    provider: MockProvider,
    input: mpsc::UnboundedSender<UserInput>,
    link: CoreLink,
    _stop: oneshot::Sender<()>,
}

/// `offset`: where the windows are on the screen, when the toolkit says.
fn start(offset: Option<(i32, i32)>) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Options", &[]);
    p.add(node(PLAY), Some(&w), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(BANNER), Some(&w), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.add(node(HIDDEN), Some(&w), Role::CheckBox, "Hidden", &[State::Focusable]);
    p.set_rect(&node(2), 0, 0, 400, 300);
    p.set_rect(&node(PLAY), 10, 20, 120, 24);
    p.set_rect(&node(BANNER), 10, 50, 130, 24);
    if let Some((x, y)) = offset {
        p.set_screen_offset(x, y);
    }
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let visual_highlight = HighlightSettings { enabled: true, ..Default::default() };
    let cfg = CoreConfig { announce_lifecycle: false, visual_highlight, ..Default::default() };
    let drawn = Arc::new(Drawn::default());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg)
        .with_input(input_rx)
        .with_control(requests)
        .with_curtain(Arc::new(Black))
        .with_highlighter(Arc::new(Recorder(drawn.clone())));
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::spawn(core.run(async move {
        let _ = stopped.await;
    }));
    Harness { drawn, queue, provider: p, input, link, _stop: stop }
}

impl Harness {
    async fn focus(&self, id: u32) {
        self.provider.set_focus(&node(id));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(id))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn configure(&self, visual_highlight: HighlightSettings) {
        assert!(self.link.configure(auri_control::CoreSettings { visual_highlight, ..profiles::defaults() }, Duration::from_secs(5)).await);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    /// What was drawn since the last look.
    fn drawn(&self) -> Vec<Vec<Frame>> {
        std::mem::take(&mut *self.drawn.0.lock().unwrap())
    }
}

fn on_screen(kind: FrameKind, x: i32, y: i32, width: i32, height: i32) -> Frame {
    Frame { kind, place: ScreenArea::Screen(Rect::new(x, y, width, height)) }
}

#[tokio::test(start_paused = true)]
async fn the_focus_is_framed_and_the_navigator_object_apart_once_it_goes_elsewhere() {
    let h = start(Some((100, 50)));
    h.focus(PLAY).await;
    // The navigator object is the focus: one frame, solid blue, where it is on the screen.
    assert_eq!(h.drawn().last().unwrap(), &[on_screen(FrameKind::FocusNavigator, 110, 70, 120, 24)]);
    h.command("object.next").await;
    assert_eq!(h.drawn(), [vec![on_screen(FrameKind::Focus, 110, 70, 120, 24), on_screen(FrameKind::Navigator, 110, 100, 130, 24)]]);
    // Nothing moved: nothing is drawn again.
    h.command("review.current-object").await;
    assert!(h.drawn().is_empty());
    // The focus moves: the navigator object goes with it.
    h.focus(BANNER).await;
    assert_eq!(h.drawn().last().unwrap(), &[on_screen(FrameKind::FocusNavigator, 110, 100, 130, 24)]);
    // An object that is nowhere to be seen has no frame.
    h.focus(HIDDEN).await;
    assert_eq!(h.drawn().last().unwrap(), &Vec::<Frame>::new());
}

#[tokio::test(start_paused = true)]
async fn no_frame_is_drawn_above_the_screen_curtain() {
    let h = start(Some((0, 0)));
    h.focus(PLAY).await;
    h.drawn();
    h.command("screen-curtain.toggle").await;
    assert_eq!(h.drawn(), [Vec::<Frame>::new()]);
    h.focus(BANNER).await;
    assert!(h.drawn().is_empty());
    h.command("screen-curtain.toggle").await;
    assert_eq!(h.drawn(), [vec![on_screen(FrameKind::FocusNavigator, 10, 50, 130, 24)]]);
}

#[tokio::test(start_paused = true)]
async fn an_object_that_is_gone_is_framed_no_more() {
    let h = start(Some((0, 0)));
    h.focus(PLAY).await;
    h.command("object.next").await;
    h.drawn();
    h.provider.set_gone(&node(BANNER));
    h.queue.push(AxEvent::now(EventKind::Defunct(node(BANNER))));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.drawn(), [vec![on_screen(FrameKind::Focus, 10, 20, 120, 24)]]);
}

#[tokio::test(start_paused = true)]
async fn where_the_toolkit_tells_no_place_on_the_screen_the_frame_is_in_the_active_window() {
    let h = start(None);
    h.focus(PLAY).await;
    let frame = Frame { kind: FrameKind::FocusNavigator, place: ScreenArea::ActiveWindow(Rect::new(10, 20, 120, 24)) };
    assert_eq!(h.drawn().last().unwrap(), &[frame]);
}

#[tokio::test(start_paused = true)]
async fn the_settings_say_what_is_framed_and_turned_off_all_frames_go() {
    let h = start(Some((0, 0)));
    h.focus(PLAY).await;
    h.command("object.next").await;
    h.drawn();
    // Without the focus, the navigator object alone.
    h.configure(HighlightSettings { enabled: true, focus: false, ..Default::default() }).await;
    assert_eq!(h.drawn(), [vec![on_screen(FrameKind::Navigator, 10, 50, 130, 24)]]);
    h.configure(HighlightSettings { enabled: true, navigator: false, ..Default::default() }).await;
    assert_eq!(h.drawn(), [vec![on_screen(FrameKind::Focus, 10, 20, 120, 24)]]);
    h.configure(HighlightSettings { enabled: false, ..Default::default() }).await;
    assert_eq!(h.drawn(), [Vec::<Frame>::new()]);
    // Off, nothing more is drawn.
    h.focus(BANNER).await;
    assert!(h.drawn().is_empty());
}
