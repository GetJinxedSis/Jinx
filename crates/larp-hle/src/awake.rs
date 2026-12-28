//! Process-wide display and system keep-awake request (`LARP_KEEP_AWAKE`,
//! default ON; `0`/`off`/`false`/`no` disables).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-hle/src/awake.rs`
//! (GPL-3.0-or-later).
//!
//! Gamepad input arrives via HID/GameInput and does not reset Windows' desktop
//! display idle timer. Holding a Windows `PowerCreateRequest` / `PowerSetRequest`
//! (`PowerRequestDisplayRequired` + `PowerRequestSystemRequired`) keeps the
//! screen awake across Modern Standby laptops and shows cleanly in
//! `powercfg /requests`, falling back to `SetThreadExecutionState` if refused.

/// Whether display/system keep-awake is requested (`LARP_KEEP_AWAKE=0` disables).
pub fn asked() -> bool {
    asked_for(std::env::var("LARP_KEEP_AWAKE").ok().as_deref())
}

fn asked_for(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "false" | "no"
        )
    })
}

/// RAII guard holding a Windows power request (or `SetThreadExecutionState` fallback).
#[cfg(windows)]
#[must_use = "the power request is released as soon as the guard is dropped"]
pub struct Awake {
    request: *mut std::ffi::c_void,
    prev_exec_state: u32,
}

#[cfg(not(windows))]
#[must_use = "the power request is released as soon as the guard is dropped"]
pub struct Awake;

#[cfg(windows)]
// SAFETY: A Windows PowerRequest handle is process-owned and not bound to one thread.
unsafe impl Send for Awake {}

/// Acquires a display + system keep-awake guard unless `LARP_KEEP_AWAKE=0`.
#[cfg(windows)]
pub fn hold() -> Option<Awake> {
    if !asked() {
        tracing::info!("keep-awake: disabled by LARP_KEEP_AWAKE=0");
        return None;
    }
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, PowerClearRequest,
        PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired,
        PowerSetRequest, SetThreadExecutionState,
    };
    use windows_sys::Win32::System::Threading::{
        POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT,
    };

    let mut reason: Vec<u16> = "Jinx: the title is running\0".encode_utf16().collect();
    let mut context = REASON_CONTEXT {
        Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
        ..Default::default()
    };
    context.Reason.SimpleReasonString = reason.as_mut_ptr();
    // SAFETY: `context` is valid and `reason` is NUL-terminated UTF-16 for the call.
    let request = unsafe { PowerCreateRequest(&context) };
    if !request.is_null() && request != INVALID_HANDLE_VALUE {
        // SAFETY: `request` was just created and is owned exclusively by this function.
        let disp_ok = unsafe { PowerSetRequest(request, PowerRequestDisplayRequired) } != 0;
        let sys_ok = disp_ok && unsafe { PowerSetRequest(request, PowerRequestSystemRequired) } != 0;
        if sys_ok {
            return Some(Awake {
                request,
                prev_exec_state: 0,
            });
        }
        // SAFETY: clean up partial power request before falling back.
        unsafe {
            if disp_ok {
                PowerClearRequest(request, PowerRequestDisplayRequired);
            }
            CloseHandle(request);
        }
    }
    // Fallback to thread execution state if PowerCreateRequest/PowerSetRequest failed.
    // SAFETY: valid Windows execution state flags on the calling thread.
    let prev = unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
    };
    Some(Awake {
        request: std::ptr::null_mut(),
        prev_exec_state: prev,
    })
}

#[cfg(not(windows))]
pub fn hold() -> Option<Awake> {
    None
}

#[cfg(windows)]
impl Drop for Awake {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Power::{
            ES_CONTINUOUS, PowerClearRequest, PowerRequestDisplayRequired,
            PowerRequestSystemRequired, SetThreadExecutionState,
        };
        if !self.request.is_null() {
            // SAFETY: `request` was acquired with both flags in `hold()`.
            unsafe {
                PowerClearRequest(self.request, PowerRequestSystemRequired);
                PowerClearRequest(self.request, PowerRequestDisplayRequired);
                CloseHandle(self.request);
            }
        } else if self.prev_exec_state != 0 {
            // SAFETY: restores the calling thread's prior execution state.
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS | self.prev_exec_state);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_for_defaults_on_and_honors_opt_out() {
        assert!(asked_for(None));
        assert!(asked_for(Some("")));
        assert!(asked_for(Some("1")));
        for off in ["0", "off", "FALSE", "no", " 0 "] {
            assert!(!asked_for(Some(off)), "{off}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn hold_acquires_and_releases_power_request_cleanly() {
        let guard = hold();
        assert!(guard.is_some());
        drop(guard);
    }
}
