// SPDX-License-Identifier: GPL-3.0-or-later
//! Negative controls that distinguish their expected refusal from other panics.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Once;

struct Report {
    message: String,
    location: String,
    backtrace: std::backtrace::Backtrace,
}

thread_local! {
    static CONTROL: RefCell<Option<Option<Report>>> = const { RefCell::new(None) };
}

static INSTALL: Once = Once::new();

/// Returns the expected refusal's message. Unexpected panics remain failures.
pub fn expect_refusal(expected: &str, control: impl FnOnce()) -> String {
    INSTALL.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let handled = CONTROL
                .try_with(|slot| {
                    let Ok(mut slot) = slot.try_borrow_mut() else {
                        return false;
                    };
                    let Some(report) = slot.as_mut() else {
                        return false;
                    };
                    let message = info
                        .payload()
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| {
                            info.payload()
                                .downcast_ref::<&str>()
                                .map(|s| (*s).to_owned())
                        })
                        .unwrap_or_else(|| "non-string panic payload".to_owned());
                    *report = Some(Report {
                        message,
                        location: info
                            .location()
                            .map_or_else(|| "unknown location".to_owned(), ToString::to_string),
                        backtrace: std::backtrace::Backtrace::force_capture(),
                    });
                    true
                })
                .unwrap_or(false);
            if !handled {
                previous(info);
            }
        }));
    });
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            CONTROL.with(|slot| *slot.borrow_mut() = None);
        }
    }
    assert!(
        CONTROL.with(|slot| slot.borrow().is_none()),
        "negative controls cannot be nested"
    );
    CONTROL.with(|slot| *slot.borrow_mut() = Some(None));
    let guard = Guard;
    let result = catch_unwind(AssertUnwindSafe(control));
    let report = CONTROL.with(|slot| slot.borrow_mut().take().flatten());
    drop(guard);
    match (result, report) {
        (Ok(()), _) => panic!("negative control was accepted; expected: {expected}"),
        (Err(_payload), Some(report)) if report.message.contains(expected) => report.message,
        (Err(payload), report) => {
            if let Some(report) = report {
                eprintln!(
                    "thread {:?} panicked at {}:\n{}\nstack backtrace:\n{}",
                    std::thread::current().name().unwrap_or("<unnamed>"),
                    report.location,
                    report.message,
                    report.backtrace
                );
            }
            resume_unwind(payload)
        }
    }
}
