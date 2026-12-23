// SPDX-License-Identifier: GPL-3.0-or-later
//! The session facts of the report come from the model the composition root fills,
//! never from the process environment.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::{DebugRuntimeFacts, DiagnosticsState};

fn report(model: PreferencesModel, localizer: &Rc<Localizer>) -> String {
    DiagnosticsState::new(model, Rc::clone(localizer)).report()
}

#[test]
fn the_report_prints_the_facts_the_model_carries() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.debug.runtime = DebugRuntimeFacts::new(Some("wayland-7"), Some("wayland"), Some("KDE"));
    let report = report(model, &localizer);
    assert!(report.contains("- display: wayland-7"), "{report}");
    assert!(report.contains("- xdg_session_type: wayland"), "{report}");
    assert!(report.contains("- xdg_current_desktop: KDE"), "{report}");
}

#[test]
fn a_model_without_facts_prints_none_whatever_the_environment_says() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let report = report(PreferencesModel::new(&localizer), &localizer);
    assert!(!report.contains("- display:"), "{report}");
    assert!(!report.contains("- xdg_session_type:"), "{report}");
    assert!(!report.contains("- xdg_current_desktop:"), "{report}");
}

#[test]
fn the_session_is_named_only_where_the_environment_named_none() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.debug.runtime = DebugRuntimeFacts::new(None, None, None).or_session("aqua", "macOS");
    let named = report(model.clone(), &localizer);
    assert!(named.contains("- xdg_session_type: aqua"), "{named}");
    assert!(named.contains("- xdg_current_desktop: macOS"), "{named}");
    model.debug.runtime =
        DebugRuntimeFacts::new(None, Some("x11"), Some("XFCE")).or_session("aqua", "macOS");
    let kept = report(model, &localizer);
    assert!(kept.contains("- xdg_session_type: x11"), "{kept}");
    assert!(kept.contains("- xdg_current_desktop: XFCE"), "{kept}");
}
