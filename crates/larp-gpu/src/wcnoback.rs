//! Skip GPU-to-CPU copy-back for big write-combined card copies (`LARP_WC_NO_BACK`,
//! default ON with 1 MiB cutoff; `0` restores full copy-back).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/wcnoback.rs` (GPL-3.0-or-later).
//!
//! Write-combined title memory is written by the CPU and read by the GPU; CPU
//! readback results live in cacheable memory or small (`64–256 B`) buffers.
//! Skipping compare/fetch/merge on big (`>= 1 MiB`) write-combined card buffers
//! eliminates hundreds of MB/frame of useless readbacks and avoids skinned
//! clothing/mesh stretching artifacts (`Darner #214`).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Default cutoff in KiB (1 MiB).
const DEFAULT_MIN_KB: u64 = 1024;

/// Smallest buffer size whose shader writes stay on the card, or `None` if disabled.
pub(crate) fn cutoff() -> Option<u64> {
    static CUTOFF: OnceLock<Option<u64>> = OnceLock::new();
    *CUTOFF.get_or_init(|| {
        let var = |k: &str| std::env::var(k).ok();
        let cutoff = cutoff_from(
            var("LARP_WC_NO_BACK").or_else(|| var("DARNER_WC_NO_BACK")).as_deref(),
            var("LARP_WC_NO_BACK_MIN_BYTES")
                .or_else(|| var("DARNER_WC_NO_BACK_MIN_BYTES"))
                .as_deref(),
            var("LARP_WC_NO_BACK_MIN_KB")
                .or_else(|| var("DARNER_WC_NO_BACK_MIN_KB"))
                .as_deref(),
        );
        match cutoff {
            Some(min) => tracing::info!(
                min_kb = min / 1024,
                "write-combined buffers: shader writes in big card copies stay on the card (LARP_WC_NO_BACK=0 copies back)"
            ),
            None => tracing::info!("write-combined buffers: shader writes copied back at all sizes (LARP_WC_NO_BACK=0)"),
        }
        cutoff
    })
}

fn cutoff_from(switch: Option<&str>, min_bytes: Option<&str>, min_kb: Option<&str>) -> Option<u64> {
    if switch.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")) {
        return None;
    }
    let number = |v: Option<&str>| v.and_then(|v| v.trim().parse::<u64>().ok());
    Some(number(min_bytes).unwrap_or_else(|| number(min_kb).unwrap_or(DEFAULT_MIN_KB) * 1024))
}

/// Whether shader writes into a title buffer's card copy stay on the card.
pub(crate) fn leaves(on_card: bool, start: u64, len: u64) -> bool {
    on_card && leaves_by(cutoff(), len) && crate::regions::in_wc_heap(start as usize, len as usize)
}

fn leaves_by(cutoff: Option<u64>, len: u64) -> bool {
    cutoff.is_some_and(|min| len >= min)
}

static LEFT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(crate) fn left(len: u64) {
    LEFT[0].fetch_add(len, Relaxed);
    if LEFT[1].fetch_add(1, Relaxed) == 0 {
        tracing::info!("write-combined title memory: first big buffer shader write kept on card (LARP_WC_NO_BACK)");
    }
}

#[allow(dead_code)]
pub(crate) fn counts() -> [u64; 2] {
    [LEFT[0].load(Relaxed), LEFT[1].load(Relaxed)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_by_default_with_1_mib_cutoff() {
        assert_eq!(cutoff_from(None, None, None), Some(1 << 20));
        assert_eq!(cutoff_from(Some("1"), None, None), Some(1 << 20));
        assert_eq!(cutoff_from(Some(" 0 "), None, Some("64")), None);
        assert_eq!(cutoff_from(Some("off"), None, None), None);
        assert_eq!(cutoff_from(None, None, Some("64")), Some(64 << 10));
        assert_eq!(cutoff_from(None, Some("256"), Some("64")), Some(256));
        assert_eq!(cutoff_from(None, Some("x"), None), Some(1 << 20));
    }

    #[test]
    fn only_buffers_of_the_cutoff_or_more_are_left() {
        assert!(leaves_by(Some(1 << 20), 1 << 20));
        assert!(leaves_by(Some(1 << 20), 200 << 20));
        assert!(!leaves_by(Some(1 << 20), (1 << 20) - 1));
        assert!(!leaves_by(Some(1 << 20), 256));
        assert!(!leaves_by(None, 200 << 20));
    }

    #[test]
    fn not_on_card_or_outside_wc_heap_is_copied_back() {
        assert!(!leaves(false, 0x1_0000_0000, 64 << 20));
        assert!(!leaves(true, 0x1000, 64 << 20));
    }
}
