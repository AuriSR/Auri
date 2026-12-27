//! Following the editor of a page, or a page edited as a whole, whose text
//! is reported by what is inside it, or by nobody.

use super::super::webkit;
use super::*;
use crate::PlatformCounters;
use auri_ax::AxEvent;
use std::time::Duration;
use tokio::sync::mpsc;

/// Reports from inside the editor waiting at most; more are dropped.
const MAX_WAITING: usize = 256;
/// How long nothing was reported before an editor that was read in pieces is read whole.
const PAUSE: Duration = Duration::from_millis(500);

/// The follower: takes what the editor reported, a few reports at once, and
/// passes it on as the editor's own through `sink`.
pub(crate) fn spawn_follower(
    provider: Arc<AtspiProvider>,
    sink: Arc<dyn Fn(AxEvent) + Send + Sync>,
    counters: Arc<PlatformCounters>,
) -> mpsc::Sender<Inside> {
    let (tx, mut rx) = mpsc::channel::<Inside>(MAX_WAITING);
    tokio::spawn(async move {
        // When the text of an edited page of WebKitGTK is looked at next, and
        // how often still: it tells of a key before all of it is done, or not
        // at all. Keys that follow one another do not put the look off.
        let (mut looks, mut next) = (0u8, None);
        // When an editor read in pieces is read whole, and when the last report of it came.
        let mut check: Option<(tokio::time::Instant, Instant)> = None;
        let pass_on = |(kind, arrival)| {
            counters.forwarded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            sink(AxEvent { kind, arrival });
        };
        loop {
            let look = async {
                match next {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            // Given up when anything is reported meanwhile: that is said first.
            let whole = async {
                match check {
                    Some((due, at)) => {
                        tokio::time::sleep_until(due).await;
                        provider.editor_checked(at).await
                    }
                    None => std::future::pending().await,
                }
            };
            let mut batch = tokio::select! {
                biased;
                report = rx.recv() => match report {
                    Some(report) => vec![report],
                    None => break,
                },
                () = look => {
                    looks = looks.saturating_sub(1);
                    next = None;
                    Vec::new()
                }
                () = provider.edited_page_key.notified() => {
                    provider.edited_page_key_came();
                    looks = webkit::LOOKS_AFTER_KEY;
                    next = next.or_else(|| Some(tokio::time::Instant::now() + webkit::LOOK_AGAIN));
                    continue;
                }
                said = whole => {
                    check = None;
                    said.into_iter().for_each(&pass_on);
                    continue;
                }
            };
            while let Ok(more) = rx.try_recv() {
                batch.push(more);
            }
            if !batch.is_empty() && provider.followed_edited_page().is_some() {
                looks = looks.max(1);
            }
            if looks > 0 {
                next = next.or_else(|| Some(tokio::time::Instant::now() + webkit::LOOK_AGAIN));
            }
            provider.editor_said(&batch).await.into_iter().for_each(&pass_on);
            if let Some(last) = batch.last().map(Inside::arrival) {
                check = provider.is_pieced_editor().then(|| (tokio::time::Instant::now() + PAUSE, last));
            }
        }
    });
    tx
}
