// SPDX-License-Identifier: GPL-3.0-or-later
//! A test application of a test binary.

/// A test application of the test binary `prefix`, unique per `name`.
pub fn application(prefix: &str, name: &str) -> gtk4::Application {
    crate::support::application(format!("app.tesseratiling.{prefix}.{name}"))
}
