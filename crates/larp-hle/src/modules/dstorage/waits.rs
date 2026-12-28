//! Always-on lightweight DirectStorage slow-wait telemetry (zero log output when
//! reads stay fast).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-hle/src/modules/dstorage/waits.rs`
//! (GPL-3.0-or-later).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// First class of high-priority queues (high = 2, real-time = 3).
pub(super) const HIGH_CLASS: usize = 2;
/// Thresholds above which a read wait is flagged.
const OLD: Duration = Duration::from_millis(25);
const OLD_HIGH: Duration = Duration::from_millis(8);

pub(super) fn is_old(class: usize, waited: Duration) -> bool {
    waited >= if class >= HIGH_CLASS { OLD_HIGH } else { OLD }
}

static STARTED: AtomicU64 = AtomicU64::new(0);
static WAITED_LONG: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

pub(super) fn started(class: usize, waited: Duration) {
    STARTED.fetch_add(1, Relaxed);
    if is_old(class, waited) {
        WAITED_LONG.fetch_add(1, Relaxed);
        LONGEST_US.fetch_max(waited.as_micros() as u64, Relaxed);
    }
}

pub(super) fn report() {
    let [started, old, longest_us] = [&STARTED, &WAITED_LONG, &LONGEST_US].map(|n| n.swap(0, Relaxed));
    if let Some(msg) = format_line(started, old, longest_us) {
        tracing::info!("{msg}");
    }
}

fn format_line(started: u64, old: u64, longest_us: u64) -> Option<String> {
    (old != 0).then(|| {
        format!(
            "dstorage waits: of {started} reads started, {old} waited >= {} ms ({} ms high/rt); longest {:.1} ms",
            OLD.as_millis(),
            OLD_HIGH.as_millis(),
            longest_us as f64 / 1e3,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_distinguish_normal_and_high_classes() {
        assert!(!is_old(1, Duration::from_millis(24)));
        assert!(is_old(1, Duration::from_millis(25)));
        assert!(!is_old(HIGH_CLASS, Duration::from_millis(7)));
        assert!(is_old(HIGH_CLASS, Duration::from_millis(8)));
        assert!(is_old(3, Duration::from_millis(8)));
        assert!(format_line(10, 0, 5_000).is_none());
        assert!(format_line(10, 2, 12_500).unwrap().contains("12.5 ms"));
    }
}
