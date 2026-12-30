use auri_ax::{AxEvent, EventKind, NodeId};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tokio::sync::{watch, Notify};

/// The bounded queue between the platform layer and the state owner.
///
/// Producers never block and never wait: when the queue is full an event is
/// shed. Focus-lost events go first, then the oldest change report (the object
/// is read again at the next one), then the oldest text event, then the
/// oldest focus event (they supersede one another); lifecycle events (window, application gone,
/// disconnect) are shed last. Shed events are counted.
pub struct EventQueue {
    inner: Mutex<VecDeque<(u64, AxEvent)>>,
    capacity: usize,
    notify: Notify,
    /// Bumped, with the node, on every focus-gained push: lets a running job
    /// learn that it has been superseded without polling the queue.
    focus_tx: watch::Sender<(u64, Option<NodeId>)>,
    shed: AtomicU64,
    received: AtomicU64,
    popped: AtomicU64,
}

impl EventQueue {
    pub fn new(capacity: usize) -> Self {
        let (focus_tx, _) = watch::channel((0, None));
        EventQueue {
            inner: Mutex::new(VecDeque::new()),
            capacity: capacity.max(8),
            notify: Notify::new(),
            focus_tx,
            shed: AtomicU64::new(0),
            received: AtomicU64::new(0),
            popped: AtomicU64::new(0),
        }
    }

    /// Add an event. Never blocks.
    pub fn push(&self, ev: AxEvent) {
        let number = self.received.fetch_add(1, Ordering::Relaxed) + 1;
        let focus_node = match &ev.kind {
            EventKind::FocusGained(n) => Some(n.clone()),
            _ => None,
        };
        {
            let mut q = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if q.len() >= self.capacity {
                let victim = q
                    .iter()
                    .position(|(_, e)| matches!(e.kind, EventKind::FocusLost(_)))
                    .or_else(|| {
                        q.iter().position(|(_, e)| {
                            matches!(
                                e.kind,
                                EventKind::Changed(_)
                                    | EventKind::ActiveDescendantChanged { .. }
                                    | EventKind::SelectedChildrenChanged(_)
                                    | EventKind::Announcement { .. }
                                    | EventKind::Appeared(_)
                                    | EventKind::Notified(_)
                                    | EventKind::StopSpeech(_)
                                    | EventKind::ProgressChanged(_)
                                    | EventKind::PageCaretMoved { .. }
                            )
                        })
                    })
                    .or_else(|| {
                        q.iter().position(|(_, e)| {
                            matches!(
                                e.kind,
                                EventKind::CaretMoved { .. }
                                    | EventKind::TextInserted { .. }
                                    | EventKind::TextDeleted { .. }
                                    | EventKind::SelectionChanged(_)
                            )
                        })
                    })
                    .or_else(|| q.iter().position(|(_, e)| matches!(e.kind, EventKind::FocusGained(_))))
                    .unwrap_or(0);
                q.remove(victim);
                self.shed.fetch_add(1, Ordering::Relaxed);
            }
            q.push_back((number, ev));
        }
        if let Some(n) = focus_node {
            self.focus_tx.send_modify(|v| *v = (v.0 + 1, Some(n)));
        }
        self.notify.notify_one();
    }

    /// Wait for the next event.
    pub async fn pop(&self) -> AxEvent {
        loop {
            if let Some((_, ev)) = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front() {
                self.popped.fetch_add(1, Ordering::Relaxed);
                return ev;
            }
            self.notify.notified().await;
        }
    }

    /// True when a focus-gained event is waiting behind the one being handled.
    pub fn has_pending_focus(&self) -> bool {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|(_, e)| matches!(e.kind, EventKind::FocusGained(_)))
    }

    /// True when an event matching `wanted` is waiting behind the one being handled.
    pub fn any_pending(&self, wanted: impl Fn(&EventKind) -> bool) -> bool {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|(_, e)| wanted(&e.kind))
    }

    /// What `count` makes of the events waiting behind the one being handled, added up.
    pub fn sum_pending(&self, count: impl Fn(&EventKind) -> i64) -> i64 {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().map(|(_, e)| count(&e.kind)).sum()
    }

    /// A receiver that changes on every focus-gained push.
    pub fn focus_watch(&self) -> watch::Receiver<(u64, Option<NodeId>)> {
        self.focus_tx.subscribe()
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Events shed because the queue was full.
    pub fn shed(&self) -> u64 {
        self.shed.load(Ordering::Relaxed)
    }

    /// Events ever pushed.
    pub fn received(&self) -> u64 {
        self.received.load(Ordering::Relaxed)
    }

    /// Events that left the queue: handed to the state owner, or shed.
    /// Equal to `received` exactly when nothing is waiting.
    pub fn taken(&self) -> u64 {
        self.popped.load(Ordering::Relaxed) + self.shed.load(Ordering::Relaxed)
    }

    /// True when one of the first `number` events ever pushed is still
    /// waiting. Counting what left the queue does not answer this: events
    /// that arrive later may be shed while older ones wait.
    pub fn waiting_up_to(&self, number: u64) -> bool {
        // Removal keeps the order, so the oldest waiting event is in front.
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).front().is_some_and(|(n, _)| *n <= number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(i: u32) -> NodeId {
        NodeId::new(":1.1", format!("/n/{i}"), 0)
    }

    #[tokio::test]
    async fn events_shed_later_do_not_count_as_older_ones_handled() {
        let q = EventQueue::new(8);
        q.push(AxEvent::now(EventKind::FocusGained(n(1))));
        q.push(AxEvent::now(EventKind::FocusGained(n(2))));
        let mark = q.received();
        q.pop().await;
        // A burst fills the queue and sheds itself.
        for i in 0..40 {
            q.push(AxEvent::now(EventKind::FocusLost(n(100 + i))));
        }
        assert!(q.shed() > 0);
        assert!(q.waiting_up_to(mark), "the second focus event has not been handled");
        q.pop().await;
        assert!(!q.waiting_up_to(mark));
    }

    #[tokio::test]
    async fn overflow_sheds_oldest_focus_and_keeps_lifecycle_events() {
        let q = EventQueue::new(8);
        q.push(AxEvent::now(EventKind::WindowActivated(n(0))));
        for i in 1..=20 {
            q.push(AxEvent::now(EventKind::FocusGained(n(i))));
        }
        assert_eq!(q.len(), 8);
        assert_eq!(q.shed(), 13);
        assert_eq!(q.received(), 21);
        assert_eq!(q.taken(), 13);
        // the window event survived; the newest focus event is last
        assert_eq!(q.pop().await.kind, EventKind::WindowActivated(n(0)));
        let mut last = None;
        while !q.is_empty() {
            last = Some(q.pop().await.kind);
        }
        assert_eq!(last, Some(EventKind::FocusGained(n(20))));
        assert_eq!(q.taken(), q.received());
    }

    #[tokio::test]
    async fn focus_watch_reports_supersession() {
        let q = EventQueue::new(8);
        let mut w = q.focus_watch();
        w.borrow_and_update();
        q.push(AxEvent::now(EventKind::FocusLost(n(1))));
        assert!(!w.has_changed().unwrap());
        q.push(AxEvent::now(EventKind::FocusGained(n(2))));
        assert!(w.has_changed().unwrap());
        assert_eq!(w.borrow_and_update().1, Some(n(2)));
    }
}
