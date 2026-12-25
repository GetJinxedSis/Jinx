//! Opt-in SMT policy setup and SysDependency render-half spin budget.

use std::sync::OnceLock;

const SYSDEP_SPIN_ITERS_DEFAULT: u32 = 16;
const SYSDEP_SPIN_ITERS_MAX: u32 = 2048;

fn parse_spin_budget(raw: Option<&str>) -> u32 {
    let Some(v) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return SYSDEP_SPIN_ITERS_DEFAULT;
    };
    v.parse::<u32>()
        .map(|n| n.min(SYSDEP_SPIN_ITERS_MAX))
        .unwrap_or(SYSDEP_SPIN_ITERS_DEFAULT)
}

fn configured_spin_iters() -> u32 {
    static BUDGET: OnceLock<u32> = OnceLock::new();
    *BUDGET.get_or_init(|| parse_spin_budget(std::env::var("LARP_SYSDEP_SPIN").ok().as_deref()))
}

fn parse_render_park(raw: Option<&str>) -> bool {
    raw.is_some_and(|value| {
        let value = value.trim();
        value == "1" || value.eq_ignore_ascii_case("on")
    })
}

fn render_park_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| parse_render_park(std::env::var("LARP_SYSDEP_RENDER_PARK").ok().as_deref()))
}

fn spin_iters(render_park: bool, in_run_phases: bool, base_spin: u32) -> u32 {
    if render_park && in_run_phases {
        0
    } else {
        base_spin
    }
}

#[inline]
pub(crate) fn sysdep_spin_iters() -> u32 {
    let render_park = render_park_enabled();
    spin_iters(
        render_park,
        render_park && larp_core::phase::in_run_phases(),
        configured_spin_iters(),
    )
}

pub(crate) fn start() {
    larp_core::thread_policy::init();
    if render_park_enabled() {
        larp_core::phase::enable_run_phases_tracking();
        tracing::info!("LARP_SYSDEP_RENDER_PARK requested for SysDependency futex waits");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_park_is_opt_in() {
        for value in [None, Some(""), Some("0"), Some("off"), Some("typo")] {
            assert!(!parse_render_park(value), "{value:?}");
        }
        for value in [Some("1"), Some("on"), Some(" ON ")] {
            assert!(parse_render_park(value), "{value:?}");
        }
    }

    #[test]
    fn spin_budget_changes_only_during_render_with_the_switch_on() {
        for active in [false, true, false] {
            assert_eq!(spin_iters(false, active, 64), 64);
            assert_eq!(spin_iters(true, active, 64), if active { 0 } else { 64 });
        }
        assert_eq!(parse_spin_budget(None), SYSDEP_SPIN_ITERS_DEFAULT);
        assert_eq!(parse_spin_budget(Some("0")), 0);
        assert_eq!(parse_spin_budget(Some("128")), 128);
        assert_eq!(parse_spin_budget(Some("99999")), SYSDEP_SPIN_ITERS_MAX);
    }
}
