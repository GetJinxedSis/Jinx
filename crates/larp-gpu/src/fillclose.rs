//! Fills of table constant views done at the list's close, on the thread
//! that records it, instead of by the submitting thread at submission.
//! A fill the close does not take stays a step of the submission.
//!
//! A table's constant view reads its bytes from the list's scratch memory,
//! filled from title memory (`draw.rs` `table_constants`). A fill whose
//! source lies in the transient pool, the one reservation labelled GPU
//! execute-read (`crate::regions::in_execute_read`), is done when the
//! title closes the list (`HostList::close`, at the title's Close or at a
//! cut): the GPU never writes that memory, so no title copy, shader or
//! flight changes it and no step of a submission orders against it; its
//! pages are reused only once the GPU passed the submission that released
//! them; the title's upload functions write a range before they bind it;
//! and what the title hands its callers to write is written by the
//! recording context before it closes the list (the premise; the check
//! below counts it).

#[cfg(feature = "diagnostics")]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Since the last report: fills done at a close and their bytes, their
/// microseconds summed over threads, the closes that did any; fills left
/// to the submission with the source outside the transient pool, and the
/// bytes of those left; fills held for a
/// close that the submission did (no close came); the check's fills
/// compared, different and their bytes that differ.
#[cfg(feature = "diagnostics")]
static COUNTS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

#[cfg(feature = "diagnostics")]
mod at {
    pub(super) const DONE: usize = 0;
    pub(super) const DONE_BYTES: usize = 1;
    pub(super) const DONE_US: usize = 2;
    pub(super) const CLOSES: usize = 3;
    pub(super) const LEFT_ELSEWHERE: usize = 4;
    pub(super) const LEFT: usize = 5;
    pub(super) const LEFT_BYTES: usize = 6;
    pub(super) const UNCLOSED: usize = 7;
    pub(super) const COMPARED: usize = 8;
    pub(super) const DIFFERENT: usize = 9;
    pub(super) const DIFFERENT_BYTES: usize = 10;
}

#[cfg(feature = "diagnostics")]
fn add(i: usize, n: u64) {
    COUNTS[i].fetch_add(n, Relaxed);
}

type Fill = (usize, usize, usize);

// Adapted from SnakeD's page-bridged fill coalescing (GPL-3.0-or-later).
// Bridge gaps only when both bordering bytes share a 4 KiB page so the
// mapping proof never touches unverified pages, and never reorder writes.
#[cfg(any(not(feature = "diagnostics"), test))]
#[inline]
fn separated(end: usize, next: usize) -> bool {
    next > end && (end - 1) >> 12 != next >> 12
}

#[cfg(any(not(feature = "diagnostics"), test))]
fn copy_fills<G>(
    mut fills: &[Fill],
    mut readable: impl FnMut(usize, usize) -> Option<G>,
    mut direct: impl FnMut(Fill) -> bool,
    mut mapped: impl FnMut(Fill),
) {
    while let Some(&(_, mut start, len)) = fills.first() {
        if fills.len() == 1 {
            mapped(fills[0]);
            return;
        }
        let mut n = 1;
        let mut copied = 0;
        if len != 0
            && let Some(mut end) = start.checked_add(len)
        {
            for &(_, src, bytes) in &fills[1..] {
                let Some(stop) = src.checked_add(bytes) else { break };
                if bytes == 0 || separated(end, src) || separated(stop, start) {
                    break;
                }
                start = start.min(src);
                end = end.max(stop);
                n += 1;
            }
            if n > 1
                && let Some(_held) = readable(start, end - start)
            {
                while copied < n {
                    let (dst, src, mut bytes) = fills[copied];
                    let mut next = copied + 1;
                    while next < n {
                        let (to, from, len) = fills[next];
                        if src + bytes != from || dst.checked_add(bytes) != Some(to) {
                            break;
                        }
                        bytes += len;
                        next += 1;
                    }
                    if !direct((dst, src, bytes)) {
                        break;
                    }
                    copied = next;
                }
            }
        }
        // Release the non-reentrant mapping guard before retrying any uncopied
        // fills through the full fallback path.
        for &fill in &fills[copied..n] {
            mapped(fill);
        }
        fills = &fills[n..];
    }
}

#[cfg(not(feature = "diagnostics"))]
enum Readable {
    Committed,
    Views { _held: crate::watch::Reading },
}

#[cfg(not(feature = "diagnostics"))]
fn readable(start: usize, len: usize) -> Option<Readable> {
    if crate::regions::touches_taken(start, len) {
        return None;
    }
    if crate::regions::in_committed_heap(start, len) {
        return Some(Readable::Committed);
    }
    let held = crate::watch::title_memory_reading_now(start, len)?;
    (crate::titleviews::shown(start, len)
        || crate::safecopy::private_graphics_heap_readable(start, len))
        .then_some(Readable::Views { _held: held })
}

/// A list's fills held for its close: (destination in its scratch memory,
/// source in title memory, bytes); with the check, the bytes each copied
/// and where they are kept.
#[derive(Default)]
pub(crate) struct AtClose {
    fills: Vec<Fill>,
    #[cfg(feature = "diagnostics")]
    kept: Vec<u8>,
    /// (source, bytes, offset in `kept`).
    #[cfg(feature = "diagnostics")]
    copied: Vec<(usize, usize, usize)>,
}

impl AtClose {
    /// Whether a fill of `len` bytes from `src` (made by `from`) is held for
    /// the close, then held; else it stays a step of the submission.
    pub(crate) fn hold(&mut self, dst: usize, src: usize, len: usize, from: crate::host::StepFrom) -> bool {
        if from != crate::host::StepFrom::FillTable {
            return false;
        }
        if !crate::regions::in_execute_read(src, len) {
            #[cfg(feature = "diagnostics")]
            {
                add(at::LEFT_ELSEWHERE, 1);
                add(at::LEFT, 1);
                add(at::LEFT_BYTES, len as u64);
            }
            return false;
        }
        self.fills.push((dst, src, len));
        true
    }

    /// The held fills, done now on this thread: at the list's close, or
    /// (`closed` false) by the submission for a list that came to it
    /// without one.
    #[inline]
    pub(crate) fn run(&mut self, closed: bool) {
        if !self.fills.is_empty() {
            self.run_pending(closed);
        }
    }

    fn run_pending(&mut self, closed: bool) {
        let _zone = larp_tracy::zone!("list: fills of table constant views at the close");
        #[cfg(feature = "diagnostics")]
        {
            let started = std::time::Instant::now();
            self.copied.reserve(self.fills.len());
            for &(dst, src, len) in &self.fills {
                let read = crate::safecopy::step();
                let offset = self.kept.len();
                self.kept.resize(offset + len, 0);
                crate::host::copy_mapped(self.kept[offset..].as_mut_ptr(), src as *const u8, len, false);
                // SAFETY: `dst` is `len` bytes of the list's scratch memory,
                // which it holds until its reset; `kept` is ours.
                unsafe { std::ptr::copy_nonoverlapping(self.kept[offset..].as_ptr(), dst as *mut u8, len) };
                self.copied.push((src, len, offset));
                crate::safecopy::count_step(crate::host::StepFrom::FillTable, read.how(), len);
                drop(read);
                add(if closed { at::DONE_BYTES } else { at::LEFT_BYTES }, len as u64);
            }
            let n = self.fills.len() as u64;
            if closed {
                add(at::DONE, n);
                add(at::CLOSES, 1);
                add(at::DONE_US, started.elapsed().as_micros() as u64);
            } else {
                add(at::UNCLOSED, n);
                add(at::LEFT, n);
            }
        }
        #[cfg(not(feature = "diagnostics"))]
        {
            let _ = closed;
            let read = crate::safecopy::step();
            copy_fills(
                &self.fills,
                readable,
                |(dst, src, len)| crate::safecopy::copy_known(src as *const u8, dst as *mut u8, len),
                |(dst, src, len)| crate::host::copy_mapped(dst as *mut u8, src as *const u8, len, false),
            );
            drop(read);
        }
        self.fills.clear();
    }

    /// Diagnostics builds, at the list's submission: each fill's bytes, kept
    /// at the close, against its source now, which the fill at submission
    /// would copy.
    #[cfg(feature = "diagnostics")]
    pub(crate) fn check(&mut self) {
        if self.copied.is_empty() {
            return;
        }
        static SAID: AtomicU64 = AtomicU64::new(0);
        let mut now: Vec<u8> = Vec::new();
        for &(src, len, offset) in &self.copied {
            now.clear();
            now.resize(len, 0);
            // Read as the fill at submission reads it.
            let read = crate::safecopy::step();
            crate::host::copy_mapped(now.as_mut_ptr(), src as *const u8, len, false);
            drop(read);
            add(at::COMPARED, 1);
            let then = &self.kept[offset..offset + len];
            if then != now.as_slice() {
                let differ = then.iter().zip(&now).filter(|(a, b)| a != b).count();
                let first = then.iter().zip(&now).position(|(a, b)| a != b).unwrap_or(0);
                add(at::DIFFERENT, 1);
                add(at::DIFFERENT_BYTES, differ as u64);
                if SAID.fetch_add(1, Relaxed) < 16 {
                    tracing::warn!(
                        "fills of table constant views: one filled at its list's close differs from its source at \
                         submission: {src:#x}+{len:#x}, {differ} bytes, the first at +{first:#x} ({}) (the first 16)",
                        crate::regions::describe(crate::regions::base_of(src))
                    );
                }
            }
        }
        self.kept.clear();
        self.copied.clear();
    }

    /// Whether no fill is held.
    pub(crate) fn is_empty(&self) -> bool {
        self.fills.is_empty()
    }

    /// At the list's reset.
    pub(crate) fn reuse(&mut self) {
        use crate::host::Reuse;
        self.fills.reuse();
        #[cfg(feature = "diagnostics")]
        {
            self.kept.reuse();
            self.copied.reuse();
        }
    }
}

/// Diagnostics: the report's line, per frame.
#[cfg(feature = "diagnostics")]
pub(crate) fn line(frames: f64) {
    let c: Vec<f64> = COUNTS.iter().map(|c| c.swap(0, Relaxed) as f64).collect();
    let f = |i: usize| c[i] / frames;
    if f(at::DONE) + f(at::LEFT) == 0.0 {
        return;
    }
    let check = format!(
        "; check: {:.0} compared with their source at submission, {:.1} different ({:.0} bytes)",
        f(at::COMPARED),
        f(at::DIFFERENT),
        f(at::DIFFERENT_BYTES)
    );
    tracing::debug!(
        "  fills of table constant views per frame: {:.0} done at their list's close ({:.2} MB, {:.2} ms summed over the \
         recording threads, at {:.0} closes); {:.0} left to the submission ({:.2} MB): {:.0} with the source \
         outside the transient pool, {:.0} held for a close that did not come{check}",
        f(at::DONE),
        f(at::DONE_BYTES) / 1e6,
        f(at::DONE_US) / 1e3,
        f(at::CLOSES),
        f(at::LEFT),
        f(at::LEFT_BYTES) / 1e6,
        f(at::LEFT_ELSEWHERE),
        f(at::UNCLOSED),
    );
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use super::{Fill, copy_fills, separated};

    #[test]
    fn separated_bridges_only_within_one_4k_page() {
        assert!(!separated(0x1100, 0x1100));
        assert!(!separated(0x1100, 0x1F00));
        assert!(!separated(0x2000, 0x2000));
        assert!(separated(0x1FF0, 0x2000));
        assert!(separated(0x2000, 0x2001));
    }

    #[test]
    fn copy_fills_coalesces_adjacent_same_page_runs_and_drops_guard_before_fallback() {
        struct Guard<'a>(&'a Cell<bool>);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let held = Cell::new(false);
        let mut direct_calls: Vec<Fill> = Vec::new();
        let mut mapped_calls: Vec<Fill> = Vec::new();
        let fills: [Fill; 4] = [
            (0xA000, 0x1000, 0x100),
            (0xA100, 0x1100, 0x100),
            (0xA300, 0x1240, 0x80),
            (0xB000, 0x4000, 0x40),
        ];
        copy_fills(
            &fills,
            |start, len| {
                assert_eq!((start, len), (0x1000, 0x2C0));
                held.set(true);
                Some(Guard(&held))
            },
            |f| {
                assert!(held.get());
                direct_calls.push(f);
                f.0 == 0xA000
            },
            |f| {
                assert!(!held.get(), "non-reentrant guard must be dropped before mapped fallback");
                mapped_calls.push(f);
            },
        );
        assert_eq!(direct_calls, vec![(0xA000, 0x1000, 0x200), (0xA300, 0x1240, 0x80)]);
        assert_eq!(mapped_calls, vec![(0xA300, 0x1240, 0x80), (0xB000, 0x4000, 0x40)]);
    }
}
