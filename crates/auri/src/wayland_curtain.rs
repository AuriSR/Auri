//! The Screen Curtain on a Wayland desktop other than GNOME.
//!
//! Where the compositor lets a program set the gamma ramps of a screen (sway
//! and its like), they are set to black: that covers the pointer too, and a
//! picture taken for the recognition of text is as ever. A screen whose ramps
//! another program has, or that has none, gets a black sheet above everything
//! (`wayland_overlay.rs`), as every screen does in Plasma. The compositor
//! takes both back when Auri's connection ends, however Auri ended: there is
//! no guard to start.
//!
//! A sheet is in pictures of the screen too. KWin leaves a window out of them
//! that a script marks so (from Plasma 6.6 on), and Auri marks its own. Where
//! that is not possible, the user is told that text cannot be recognized
//! behind the curtain.

use crate::compositor::{turn, waker, Waker, Woken};
use crate::session::Desktop;
use crate::wayland_overlay::{Gamma, Layers, MOST_CLOSED};
use auri_core::HostNews;
use futures_util::future::BoxFuture;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use wayland_client::{EventQueue, QueueHandle};

/// How long the compositor may take until every screen is black, and until they show again.
const ANSWER: Duration = Duration::from_secs(3);
/// How long KWin may take for the script.
const SCRIPT: Duration = Duration::from_millis(700);
/// How long a script stays in KWin at most when KWin does not answer in time.
const TIDIED: Duration = Duration::from_secs(20);

/// The Screen Curtain of the compositor of the session.
pub(crate) struct WaylandCurtain(Arc<Inner>);

struct Inner {
    desktop: Desktop,
    news: UnboundedSender<HostNews>,
    kept: Mutex<Option<Keeper>>,
    /// A picture of the screen shows a sheet, and nothing behind it.
    covered: Arc<AtomicBool>,
}

/// The thread that keeps a curtain up. It ends when this is let go of.
struct Keeper {
    waker: Waker,
    stop: Arc<AtomicBool>,
    done: mpsc::Receiver<()>,
}

impl WaylandCurtain {
    /// `covered` is set while pictures of the screen show the curtain.
    pub fn new(desktop: Desktop, covered: Arc<AtomicBool>, news: UnboundedSender<HostNews>) -> WaylandCurtain {
        WaylandCurtain(Arc::new(Inner { desktop, news, kept: Mutex::new(None), covered }))
    }
}

impl auri_core::Curtain for WaylandCurtain {
    fn raise(&self) -> BoxFuture<'static, bool> {
        let inner = self.0.clone();
        Box::pin(async move {
            let raising = inner.clone();
            let raised = tokio::task::spawn_blocking(move || raising.raise()).await.unwrap_or(None);
            let Some(sheets) = raised else { return false };
            if let Some(mut sheets) = sheets {
                // The sheets there are now, and those of screens plugged in later.
                if let Ok(count) = sheets.try_recv() {
                    inner.show_in_pictures(count).await;
                }
                tokio::spawn(async move {
                    while let Some(count) = sheets.recv().await {
                        inner.show_in_pictures(count).await;
                    }
                });
            }
            true
        })
    }

    fn lower(&self) -> BoxFuture<'static, ()> {
        let inner = self.0.clone();
        Box::pin(async move {
            let _ = tokio::task::spawn_blocking(move || inner.lower()).await;
        })
    }
}

/// What a curtain that is up tells: how many sheets it has, whenever one is added, and when none is left.
type Sheets = UnboundedReceiver<usize>;

impl Inner {
    /// Make every screen black. `None` when that could not be done; `Some(None)` when it was done already.
    fn raise(&self) -> Option<Option<Sheets>> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        // Up, unless its thread ended since (the curtain was lost).
        if kept.as_ref().is_some_and(|keeper| matches!(keeper.done.try_recv(), Err(mpsc::TryRecvError::Empty))) {
            return Some(None);
        }
        *kept = None;
        self.covered.store(false, Ordering::Relaxed);
        let (waker, woken) = waker().ok()?;
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready) = mpsc::channel();
        let (done_tx, done) = mpsc::channel();
        let (sheets_tx, sheets) = unbounded_channel();
        let (stopped, news) = (stop.clone(), self.news.clone());
        let spawned = std::thread::Builder::new().name("auri-curtain".into()).spawn(move || {
            let lost = keep(&stopped, &woken, &ready_tx, &sheets_tx);
            // The last word: nothing is in pictures of the screen any more.
            let _ = sheets_tx.send(0);
            let _ = done_tx.send(());
            if let Some(why) = lost {
                tracing::warn!("Screen Curtain lifted: {why}");
                let _ = news.send(HostNews::CurtainLost);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "the Screen Curtain's thread could not start");
            return None;
        }
        let why = match ready.recv_timeout(ANSWER) {
            Ok(Ok(())) => {
                *kept = Some(Keeper { waker, stop, done });
                return Some(Some(sheets));
            }
            Ok(Err(why)) => why,
            Err(_) => format!("the compositor did not make every screen black within {} s", ANSWER.as_secs()),
        };
        tracing::warn!("the Screen Curtain could not be raised: {why}");
        stop.store(true, Ordering::Relaxed);
        waker.wake();
        None
    }

    fn lower(&self) {
        let Some(keeper) = self.kept.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
        keeper.stop.store(true, Ordering::Relaxed);
        keeper.waker.wake();
        if keeper.done.recv_timeout(ANSWER).is_err() {
            tracing::warn!("the compositor did not answer as the Screen Curtain was lifted; it is lifted once it answers");
        }
        self.covered.store(false, Ordering::Relaxed);
    }

    /// Have KWin leave the `count` sheets there are out of pictures of the screen.
    async fn show_in_pictures(&self, count: usize) {
        self.covered.store(count > 0, Ordering::Relaxed);
        if count == 0 {
            return;
        }
        if self.desktop != Desktop::Kde {
            return;
        }
        let own = std::process::id();
        let asked = async move {
            let bus = zbus::Connection::session().await.ok()?;
            crate::kwin_script::ask(&bus, &crate::kwin_script::folder()?, "pictures", SCRIPT, |to, at| kwin_script(to, at, own)).await
        };
        // A task of its own: it takes its script out of KWin also when it is waited for no more.
        let asked = tokio::spawn(tokio::time::timeout(TIDIED, asked));
        let said = tokio::time::timeout(2 * SCRIPT, asked).await.ok().and_then(|ended| ended.ok()?.ok()?);
        let left_out = said.and_then(|said| said.parse::<usize>().ok());
        if left_out.is_some_and(|left_out| left_out >= count) {
            self.covered.store(false, Ordering::Relaxed);
        } else {
            tracing::info!("this KWin has the Screen Curtain in pictures of the screen: no text is recognized behind it");
        }
    }
}

/// Mark the windows of the process `own` as not to be in pictures, and say
/// how many are: none when one of them cannot be marked.
fn kwin_script(to: &str, at: &str, own: u32) -> String {
    format!(
        r#"(function () {{
    const all = (workspace.stackingOrder || []).filter(w => w.pid === {own});
    all.forEach(function (w) {{
        if (w.excludeFromCapture !== undefined) {{
            w.excludeFromCapture = true;
        }}
    }});
    const said = "" + (all.every(w => w.excludeFromCapture === true) ? all.length : 0);
    callDBus("{to}", "{at}", "{interface}", "Told", said);
}})();
"#,
        interface = crate::kwin_script::INTERFACE
    )
}

/// Make each screen black that is not. False while one is not yet.
fn cover(layers: &mut Layers, queue: &QueueHandle<Layers>) -> Result<bool, String> {
    let offers = layers.offers();
    let screens: Vec<u32> = layers.screens.all.keys().copied().collect();
    let mut all = true;
    for name in screens {
        match layers.gamma.get(&name) {
            Some(Gamma::Black(_)) => {
                // The ramps are black now, and the sheet from before is not needed.
                if let Some(sheet) = layers.sheets.remove(&name) {
                    sheet.destroy();
                }
                continue;
            }
            Some(Gamma::Asked(_)) => {
                all = false;
                continue;
            }
            None if offers.gamma => {
                layers.take_gamma(name, queue).ok_or("a screen went")?;
                all = false;
                continue;
            }
            Some(Gamma::Refused) | None => {}
        }
        match layers.sheets.get(&name).map(|sheet| (sheet.ready, sheet.surface.clone())) {
            Some((true, surface)) => {
                let black = layers.picture((1, 1), |_, _| 0xFF00_0000, queue).ok_or("there is no memory for a black picture")?;
                surface.attach(Some(&black), 0, 0);
                surface.damage(0, 0, i32::MAX, i32::MAX);
                surface.commit();
            }
            Some((false, _)) => all = false,
            None => {
                if !offers.sheets {
                    return Err("a screen has no gamma ramps to set, and nothing can be put above the windows".into());
                }
                layers.put_sheet(name, "curtain", queue).ok_or("a sheet could not be made")?;
                all = false;
            }
        }
    }
    Ok(all)
}

/// Raise the curtain and keep it up until told to stop; why it could not be, when it was lost.
fn keep(stop: &AtomicBool, woken: &Woken, ready: &mpsc::Sender<Result<(), String>>, sheets: &UnboundedSender<usize>) -> Option<String> {
    let Some((mut queue, mut layers)) = Layers::connect() else {
        let _ = ready.send(Err("there is no compositor to ask".into()));
        return None;
    };
    let kept = watch(stop, woken, (&mut queue, &mut layers), ready, sheets);
    // What the connection held is taken back as it ends. The compositor has done so once it answers.
    std::mem::take(&mut layers.sheets).into_values().for_each(|sheet| sheet.destroy());
    for gamma in std::mem::take(&mut layers.gamma).into_values() {
        if let Gamma::Asked(control) | Gamma::Black(control) = gamma {
            control.destroy();
        }
    }
    let _ = queue.roundtrip(&mut layers);
    match kept {
        Ok(()) => None,
        Err((why, false)) => {
            let _ = ready.send(Err(why));
            None
        }
        Err((why, true)) => Some(why),
    }
}

/// The work of [`keep`]. The error says whether the curtain was up before.
fn watch(
    stop: &AtomicBool,
    woken: &Woken,
    (queue, layers): (&mut EventQueue<Layers>, &mut Layers),
    ready: &mpsc::Sender<Result<(), String>>,
    sheets: &UnboundedSender<usize>,
) -> Result<(), (String, bool)> {
    let handle = queue.handle();
    let (mut up, mut told, mut closed) = (false, 0, 0);
    let started = Instant::now();
    layers.changed = true;
    while !stop.load(Ordering::Relaxed) {
        for name in std::mem::take(&mut layers.closed) {
            closed += 1;
            if let Some(sheet) = layers.sheets.remove(&name) {
                sheet.destroy();
            }
            if !layers.screens.all.contains_key(&name) {
                if let Some(Gamma::Asked(control) | Gamma::Black(control)) = layers.gamma.remove(&name) {
                    control.destroy();
                }
            }
            told = told.min(layers.sheets.len());
        }
        if closed > MOST_CLOSED {
            return Err(("the compositor takes the black sheets away".into(), up));
        }
        if std::mem::take(&mut layers.changed) && cover(layers, &handle).map_err(|why| (why, up))? {
            // Nothing is black before the compositor has done it, and it may refuse yet.
            queue.roundtrip(layers).map_err(|e| (e.to_string(), up))?;
            if layers.changed {
                continue;
            }
            if layers.sheets.len() > told || (told > 0 && layers.sheets.is_empty()) {
                let _ = sheets.send(layers.sheets.len());
            }
            told = layers.sheets.len();
            if !up && ready.send(Ok(())).is_err() {
                return Ok(());
            }
            up = true;
        }
        if !up && started.elapsed() > ANSWER {
            return Ok(());
        }
        let patience = if up { None } else { Some(ANSWER) };
        turn(queue, layers, Some(woken), patience).map_err(|why| (why, up))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_picture_shows_the_curtain_only_while_there_is_a_sheet() {
        let (covered, (news, _told)) = (Arc::new(AtomicBool::new(false)), unbounded_channel());
        let curtain = WaylandCurtain::new(Desktop::Other, covered.clone(), news);
        for (sheets, seen) in [(1, true), (0, false), (2, true), (0, false)] {
            curtain.0.show_in_pictures(sheets).await;
            assert_eq!(covered.load(Ordering::Relaxed), seen);
        }
    }
}
