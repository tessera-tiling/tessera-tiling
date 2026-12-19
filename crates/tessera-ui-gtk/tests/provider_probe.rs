// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Probing the provider and reading its version never initialize GTK. This file runs no test that
//! does, so the process stays uninitialized.

use tessera_ui::provider::{Platform, UiProbe, UiProviderFactory, UiSessionFacts};
use tessera_ui_gtk::GtkProvider;

#[test]
fn the_gtk_provider_needs_a_display_and_nothing_else() {
    let facts = |display| UiSessionFacts::new(Platform::Linux).with_display(display);
    assert_eq!(GtkProvider.probe(&facts(Some(":97"))), UiProbe::Available);
    for display in [None, Some("")] {
        assert!(matches!(
            GtkProvider.probe(&facts(display)),
            UiProbe::Unavailable { .. }
        ));
    }
    assert!(
        !tessera_ui_gtk_toolkit::runtime_initialized(),
        "probing never initializes GTK"
    );
}

/// The Interface row of About names the GTK the process runs against, read from the
/// library's own version functions without initializing it.
#[test]
fn the_gtk_provider_names_the_runtime_version_it_runs_against() {
    let toolkit = GtkProvider
        .toolkit()
        .expect("the GTK provider names its toolkit");
    assert!(
        toolkit.starts_with("GTK 4."),
        "the gtk4 crate links GTK 4: {toolkit}"
    );
    assert!(
        !tessera_ui_gtk_toolkit::runtime_initialized(),
        "reading the version initializes nothing"
    );
}
