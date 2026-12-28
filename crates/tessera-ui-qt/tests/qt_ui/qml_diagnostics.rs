// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use crate::support::fixtures::logged_on_stderr;

pub(super) fn without_qml_diagnostics<T>(watch: &[(&str, &str)], run: impl FnOnce() -> T) -> T {
    let (result, log) = logged_on_stderr(|| catch_unwind(AssertUnwindSafe(run)));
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
