// SPDX-License-Identifier: GPL-3.0-or-later
//! The tests that run themselves again as a child process: `GDK_SCALE`, the compositor and the
//! display are read once, when the toolkit starts.

use std::process::Output;

/// The libtest name of `test` in the module `module` (a `module_path!()` of this test crate):
/// `--exact` matches `<module>::<test>`, never the bare function name.
pub fn exact_name(module: &str, test: &str) -> String {
    let (_, module) = module
        .split_once("::")
        .expect("a test lives in a module of the test crate");
    format!("{module}::{test}")
}

/// The child succeeded and ran one test: a name that matches nothing "passes" with 0 tests.
pub fn assert_ran_one_test(output: &Output, what: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{what} failed: {}\n{stdout}{stderr}",
        output.status
    );
    assert!(stdout.contains("1 passed"), "{what} ran no test:\n{stdout}");
}
