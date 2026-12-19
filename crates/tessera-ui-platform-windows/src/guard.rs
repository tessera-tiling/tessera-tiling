// SPDX-License-Identifier: GPL-3.0-or-later
//! Panic guard for the callbacks Windows calls into: a panic must not unwind
//! across the `extern "system"` boundary (undefined behaviour before Rust 1.81,
//! an abort since), so the shell turns it into a log line and a neutral result.

use std::any::Any;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use crate::error::WinUiCallbackFailure;

static WINUI_FAILURES: Mutex<Vec<WinUiCallbackFailure>> = Mutex::new(Vec::new());

/// Runs `f`; if it panics, logs `site` plus the payload and returns `fallback`.
///
/// The log goes straight to `stderr` and ignores a write failure: `eprintln!`
/// itself panics when `stderr` is closed, which would defeat the guard (a GUI
/// process normally has no console).
pub fn guarded<R>(site: &str, fallback: R, f: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let _ = writeln!(
            std::io::stderr(),
            "tessera: panic in {site}: {}",
            payload_text(payload.as_ref())
        );
        fallback
    })
}

/// Runs a WinUI callback `f` without letting a panic unwind into the toolkit,
/// recording any caught panic so `AppLifecycle::take_failures` drains it.
/// Does not lock or allocate when `f` returns normally.
pub fn guarded_winui<R>(site: &str, fallback: R, f: impl FnOnce() -> R) -> R {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(payload) => {
            let detail = payload_text(payload.as_ref());
            let _ = writeln!(std::io::stderr(), "tessera: panic in {site}: {detail}");
            let mut failures = WINUI_FAILURES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            failures.push(WinUiCallbackFailure {
                site: site.to_owned(),
                detail: detail.to_owned(),
            });
            fallback
        }
    }
}

/// Drains all WinUI callback failures recorded since the last call.
pub fn take_winui_failures() -> Vec<WinUiCallbackFailure> {
    let mut failures = WINUI_FAILURES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    std::mem::take(&mut *failures)
}

fn payload_text(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string payload")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_result_passes_through() {
        assert_eq!(guarded("test", 0, || 7), 7);
    }

    #[test]
    fn a_panic_yields_the_fallback_instead_of_unwinding() {
        assert_eq!(guarded("test", -1, || panic!("boom")), -1);
        let owned = String::from("owned boom");
        assert_eq!(guarded("test", -1, || panic!("{owned}")), -1);
    }

    #[test]
    fn a_winui_callback_panic_is_drained_as_a_failure() {
        let _ = take_winui_failures();
        assert_eq!(guarded_winui("winui update", -1, || panic!("boom")), -1);
        let failures = take_winui_failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].site, "winui update");
        assert_eq!(failures[0].detail, "boom");
        assert!(take_winui_failures().is_empty());
    }

    #[test]
    fn payload_text_names_str_and_string_payloads() {
        assert_eq!(payload_text(&"literal"), "literal");
        assert_eq!(payload_text(&String::from("owned")), "owned");
        assert_eq!(payload_text(&42_u8), "non-string payload");
    }
}
