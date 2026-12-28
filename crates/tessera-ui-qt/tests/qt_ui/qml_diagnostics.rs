// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use crate::support::{destroy_loaded_and_flush, fixtures::capture_stderr};

pub(super) fn without_qml_diagnostics<T>(watch: &[(&str, &str)], run: impl FnOnce() -> T) -> T {
    let (result, log) = capture_stderr(|| catch_unwind(AssertUnwindSafe(run)));
    check(watch, result, &log)
}

pub(super) fn without_window_diagnostics(watch: &[(&str, &str)], run: impl FnOnce()) {
    without_qml_diagnostics(watch, || {
        let result = catch_unwind(AssertUnwindSafe(run));
        destroy_loaded_and_flush();
        result.unwrap_or_else(|panic| resume_unwind(panic));
    });
}

fn check<T>(watch: &[(&str, &str)], result: std::thread::Result<T>, log: &str) -> T {
    eprint!("{log}");
    let value = result.unwrap_or_else(|panic| resume_unwind(panic));
    let warnings: BTreeSet<_> = log
        .lines()
        .filter(|line| {
            watch
                .iter()
                .any(|(source, diagnostic)| line.contains(source) && line.contains(diagnostic))
        })
        .collect();
    assert!(
        warnings.is_empty(),
        "QML runtime diagnostics: {warnings:#?}"
    );
    value
}
