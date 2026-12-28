//! Per-command-list stencil-plane / UAV twin equality tracking (`LARP_TWIN_SAME`,
//! default ON; `0` disables).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/twins.rs` (GPL-3.0-or-later).
//!
//! When a depth-stencil texture transitions into or out of unordered access,
//! its stencil plane and UAV twin become identical after the first copy. Within
//! the same command list, subsequent copies are elided until:
//! - a UAV stencil view is bound ([`Planes::stored`]),
//! - an image-storing shader with unseen bindings runs ([`Planes::stored_unseen`]),
//! - the depth texture itself is written ([`Planes::used`]),
//! - a discard / UNDEFINED / partial-range barrier invalidates it ([`Planes::lost`]),
//! - or the command list closes/resets ([`Planes::clear`]).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const DEPTH_READ: u32 = 0x20;
const SHADER_READ: u32 = 0x40 | 0x80;
const COPY_READ: u32 = 0x800 | 0x2000;
/// Legacy states that write the texture itself: RT, depth-write, copy/resolve dest.
const WRITES: u32 = 0x4 | 0x10 | 0x400 | 0x1000;

const READ: u8 = 1;
const TESTED: u8 = 2;
const WRITTEN: u8 = 4;
const COPIED: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Plane {
    texture: usize,
    same: bool,
    inside: bool,
    since: u8,
}

#[derive(Debug, Default)]
pub(crate) struct Planes(Vec<Plane>);

impl Planes {
    fn find(&mut self, texture: usize) -> Option<&mut Plane> {
        self.0.iter_mut().find(|p| p.texture == texture)
    }

    pub(crate) fn enter(&mut self, texture: usize) -> (bool, Option<u8>) {
        let Some(p) = self.find(texture) else {
            self.0.push(Plane { texture, same: true, inside: true, since: 0 });
            return (true, None);
        };
        let answer = (!p.same, (!p.inside).then_some(p.since));
        (p.same, p.inside, p.since) = (true, true, 0);
        answer
    }

    pub(crate) fn leave(&mut self, texture: usize) -> bool {
        let Some(p) = self.find(texture) else {
            self.0.push(Plane { texture, same: true, inside: false, since: 0 });
            return true;
        };
        let copy = !p.same;
        (p.same, p.inside, p.since) = (true, false, 0);
        copy
    }

    pub(crate) fn stored(&mut self, texture: usize) {
        if let Some(p) = self.find(texture) {
            p.same = false;
        }
    }

    pub(crate) fn stored_unseen(&mut self) {
        for p in self.0.iter_mut().filter(|p| p.inside) {
            p.same = false;
        }
    }

    pub(crate) fn used(&mut self, texture: usize, wanted: u32) {
        let Some(p) = self.find(texture) else {
            return;
        };
        if wanted & WRITES != 0 {
            p.same = false;
            p.since |= WRITTEN;
        }
        for (states, bit) in [(SHADER_READ, READ), (DEPTH_READ, TESTED), (COPY_READ, COPIED)] {
            if wanted & states != 0 {
                p.since |= bit;
            }
        }
    }

    pub(crate) fn lost(&mut self, texture: usize) {
        self.0.retain(|p| p.texture != texture);
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    #[cfg(test)]
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Whether bitset `named` covers every bit set in `slots`.
pub(crate) fn all_named(slots: &[u64], named: &[u64]) -> bool {
    slots
        .iter()
        .enumerate()
        .all(|(at, &w)| w & !named.get(at).copied().unwrap_or(0) == 0)
}

pub(crate) fn kept() -> bool {
    crate::perf_flags::twin_same() || crate::cardzones::times()
}

const IN: usize = 0;
const IN_SAME: usize = 1;
const OUT: usize = 2;
const OUT_SAME: usize = 3;
static COUNTED: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

pub(crate) fn count(into: bool, copy: bool, _since: Option<u8>) {
    let at = match (into, copy) {
        (true, true) => IN,
        (true, false) => IN_SAME,
        (false, true) => OUT,
        (false, false) => OUT_SAME,
    };
    COUNTED[at].fetch_add(1, Relaxed);
}

pub(crate) fn report(frames: f64) {
    if frames <= 0.0 {
        return;
    }
    let n: [u64; 4] = std::array::from_fn(|i| COUNTED[i].swap(0, Relaxed));
    if n.iter().all(|&v| v == 0) {
        return;
    }
    tracing::debug!(
        "  stencil twins (LARP_TWIN_SAME={}): in {:.2} copied / {:.2} elided, out {:.2} copied / {:.2} elided per frame",
        crate::perf_flags::twin_same(),
        n[IN] as f64 / frames,
        n[IN_SAME] as f64 / frames,
        n[OUT] as f64 / frames,
        n[OUT_SAME] as f64 / frames,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: usize = 0x1000;
    const B: usize = 0x2000;
    const UNORDERED_ACCESS: u32 = 0x8;

    #[test]
    fn a_lists_first_copy_is_always_made() {
        assert_eq!(Planes::default().enter(A), (true, None));
        assert!(Planes::default().leave(A));
    }

    #[test]
    fn way_in_and_out_without_writes_elides_copies() {
        let mut p = Planes::default();
        assert!(p.leave(A));
        assert_eq!(p.enter(A), (false, Some(0)));
        p.used(A, UNORDERED_ACCESS);
        assert!(!p.leave(A));
    }

    #[test]
    fn a_store_makes_the_way_out_copy_once() {
        let mut p = Planes::default();
        assert!(p.enter(A).0);
        p.stored(A);
        assert!(p.leave(A));
        assert!(!p.leave(A));
        assert!(!p.enter(A).0);
        p.stored(A);
        assert!(p.leave(A));
    }

    #[test]
    fn writes_to_texture_invalidate_way_in() {
        for wanted in [0x4, 0x10, 0x400, 0x1000, 0x10 | 0x20] {
            let mut p = Planes::default();
            p.leave(A);
            p.used(A, wanted);
            let (copy, since) = p.enter(A);
            assert!(copy, "{wanted:#x}");
            assert_eq!(since.map(|s| s & WRITTEN), Some(WRITTEN), "{wanted:#x}");
            assert!(!p.leave(A), "{wanted:#x}");
        }
    }

    #[test]
    fn unseen_store_invalidates_only_inside_textures() {
        let mut p = Planes::default();
        p.enter(A);
        p.leave(B);
        p.stored_unseen();
        assert!(p.leave(A));
        assert_eq!(p.enter(B), (false, Some(0)));
    }

    #[test]
    fn lost_and_clear_force_next_copy() {
        let mut p = Planes::default();
        p.enter(A);
        p.enter(B);
        p.lost(A);
        assert!(p.leave(A));
        assert!(!p.leave(B));
        p.clear();
        assert!(p.is_empty());
        assert_eq!(p.enter(B), (true, None));
    }

    #[test]
    fn all_named_checks_slot_coverage() {
        assert!(all_named(&[], &[]));
        assert!(all_named(&[0b10], &[0b11]));
        assert!(!all_named(&[0b100], &[0b11]));
        assert!(!all_named(&[0, 1], &[u64::MAX]));
        assert!(all_named(&[1, 0], &[1]));
    }
}
