//! The counters and measurements the core reports when it stops.

use super::*;

/// Counters and measurements reported when the core stops.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub events_received: u64,
    pub events_shed: u64,
    pub announcements: u64,
    pub commands_run: u64,
    /// Event arrival → speech request handed to the backend, in milliseconds.
    pub latency_ms_p50: Option<f64>,
    pub latency_ms_p95: Option<f64>,
    pub latency_ms_max: Option<f64>,
    /// The same latencies one by one, in the order they came (the first
    /// thousand): the first announcement after start-up waits for the
    /// greeting to be spoken, which a measure of the others leaves out.
    pub latency_ms_samples: Vec<f64>,
    /// False when the core stopped because the platform connection was lost.
    pub clean_exit: bool,
}

/// Latencies kept one by one for the statistics file.
const MAX_SAMPLES: usize = 1000;

impl<P: Provider> Core<P> {
    pub(super) fn stats(&self, clean_exit: bool) -> Stats {
        let log = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let samples: Vec<f64> = log.latencies().iter().take(MAX_SAMPLES).map(|d| d.as_secs_f64() * 1000.0).collect();
        let mut l: Vec<f64> = log.latencies().iter().map(|d| d.as_secs_f64() * 1000.0).collect();
        l.sort_by(|a, b| a.total_cmp(b));
        let pct = |q: f64| (!l.is_empty()).then(|| l[((l.len() - 1) as f64 * q).round() as usize]);
        Stats {
            events_received: self.queue.received(),
            events_shed: self.queue.shed(),
            announcements: self.announcements,
            commands_run: self.commands_run,
            latency_ms_p50: pct(0.5),
            latency_ms_p95: pct(0.95),
            latency_ms_max: pct(1.0),
            latency_ms_samples: samples,
            clean_exit,
        }
    }
}
