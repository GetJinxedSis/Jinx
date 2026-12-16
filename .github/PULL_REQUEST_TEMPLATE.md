## Summary
<!-- Briefly describe what this PR changes and which subsystem(s) it touches. -->

## Motivation & Measurements
<!-- For performance/GPU/shader PRs, include before/after measurements on the same route/save (frametime median/p95/p99, submit_span, submit-thread breakdown, or VRAM delta). -->

## Shader Cache Impact
- [ ] `Cache: NONE` (no changes to `crates/larp-shader/`, `shaders/`, or `shader_cache.rs`)
- [ ] `Cache: PARTIAL`
- [ ] `Cache: FULL`

## Verification Checklist
- [ ] `cargo test --workspace` (or `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` + affected crate tests)
- [ ] `cargo build --release -p larp` (Thin LTO with `DXC`; no `--profile dist`)
- [ ] Verified in-game (state GPU, driver version, OS, and profile below)
- [ ] Confirmed zero binaries, secrets, or streaming-pool/compaction guardrail regressions

### Test Hardware
- **OS**:
- **CPU / GPU**:
- **GPU Driver**:
- **Profile**:
