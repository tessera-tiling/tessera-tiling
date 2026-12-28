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

impl Report {
    fn print(&self) {
        eprintln!(
            "thread {:?} panicked at {}:\n{}\nstack backtrace:\n{}",
            std::thread::current().name().unwrap_or("<unnamed>"),
            self.location,
            self.message,
            self.backtrace
        );
    }
}

#[derive(Default)]
struct Reports {
    reports: Vec<Report>,
    printed: usize,
    already_unwinding: bool,
}

impl Reports {
    fn print_unreported(&mut self) {
        for report in &self.reports[self.printed..] {
            report.print();
        }
        self.printed = self.reports.len();
    }
}

thread_local! {
    static CONTROL: RefCell<Option<Reports>> = const { RefCell::new(None) };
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
                    let Some(reports) = slot.as_mut() else {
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
                    reports.reports.push(Report {
                        message,
                        location: info
                            .location()
                            .map_or_else(|| "unknown location".to_owned(), ToString::to_string),
                        backtrace: std::backtrace::Backtrace::force_capture(),
                    });
                    if reports.already_unwinding || reports.reports.len() > 1 {
                        reports.print_unreported();
                    }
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
    CONTROL.with(|slot| {
        *slot.borrow_mut() = Some(Reports {
            already_unwinding: std::thread::panicking(),
            ..Reports::default()
        })
    });
    let guard = Guard;
    let result = catch_unwind(AssertUnwindSafe(control));
    let mut reports = CONTROL.with(|slot| slot.borrow_mut().take().expect("active control"));
    drop(guard);
    if reports.reports.len() == 1
        && reports.reports[0].message.contains(expected)
        && result
            .as_ref()
            .err()
            .and_then(|payload| {
                payload
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| payload.downcast_ref::<&str>().copied())
            })
            .is_some_and(|message| message == reports.reports[0].message)
    {
        return reports.reports.pop().expect("one report").message;
    }
    reports.print_unreported();
    match result {
        Ok(()) => panic!("negative control was accepted; expected: {expected}"),
        Err(payload) => resume_unwind(payload),
    }
}
