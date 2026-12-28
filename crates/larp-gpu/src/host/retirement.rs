//! O(log N + K) fence-bucketed queue of GPU objects waiting for submissions to
//! finish (`RETIRED` and `RETIRED_RELEASE`).
//!
//! Adapted from upstream PR #274 / `TrustNo1/Darner` `host/retirement.rs`
//! (GPL-3.0-or-later): drains only ready submission buckets instead of walking
//! and partitioning the entire waiting Vec under the mutex.

use std::collections::BTreeMap;

pub(super) struct RetirementQueue<T> {
    waiting: BTreeMap<u64, Vec<T>>,
    len: usize,
}

impl<T> RetirementQueue<T> {
    pub(super) const fn new() -> Self {
        Self { waiting: BTreeMap::new(), len: 0 }
    }

    pub(super) fn push(&mut self, at: u64, object: T) {
        self.waiting.entry(at).or_default().push(object);
        self.len += 1;
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Moves all entries with fence `<= finished` into `done` in fence order
    /// (preserving arrival order within each fence) without dropping them under lock.
    pub(super) fn select_ready(&mut self, finished: u64, done: &mut Vec<(u64, T)>) {
        while let Some(first) = self.waiting.first_entry() {
            if *first.key() > finished {
                break;
            }
            let (at, objects) = first.remove_entry();
            self.len -= objects.len();
            done.extend(objects.into_iter().map(|object| (at, object)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RetirementQueue;

    #[test]
    fn releases_only_after_fence_in_order() {
        let mut q = RetirementQueue::new();
        let mut done = Vec::new();
        q.select_ready(0, &mut done);
        for (at, c) in [(120, 'a'), (100, 'b'), (140, 'c'), (110, 'd'), (130, 'e'), (110, 'f')] {
            q.push(at, c);
        }
        q.select_ready(99, &mut done);
        assert!(done.is_empty());
        assert_eq!(q.len(), 6);
        q.select_ready(110, &mut done);
        assert_eq!(done, vec![(100, 'b'), (110, 'd'), (110, 'f')]);
        assert_eq!(q.len(), 3);
        q.push(111, 'g');
        q.select_ready(120, &mut done);
        assert_eq!(&done[3..], &[(111, 'g'), (120, 'a')]);
        q.select_ready(140, &mut done);
        assert_eq!(&done[5..], &[(130, 'e'), (140, 'c')]);
        assert!(q.is_empty());
    }
}
