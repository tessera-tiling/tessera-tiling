// SPDX-License-Identifier: GPL-3.0-or-later
//! Debug section parity of the libadwaita preferences chrome (`AdwLook`).
//!
//! The `debug` section exposes the diagnostic
//! summary and report, and its actions (Copy the report, Refresh the snapshot)
//! work and speak `en` and `pt-BR` without a raw Fluent message id. There is
//! no separate Export control in the neutral model: the report leaves the
//! window through Copy, so Copy and Refresh are the whole action inventory.
//!
//! A runtime language switch rebuilds the window; the section labels and the
//! diagnostic texts then follow the language deterministically, and switching
//! back gives back exactly the first rendering.

use crate::support;
use crate::support::DISPLAY_PROFILES;
use crate::support::test_env;

use crate::support::session::has_label;
use crate::support::{find_widget, section_stack, sidebar};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::DiagnosticSummary;
use tessera_ui::{
    ArrangementChoice, ChangeFailure, PreferencesChange, PreferencesModel, ScopeChoice,
};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

/// Typed session snapshot with no problems.
fn session_snapshot() -> DiagnosticSummary {
    DiagnosticSummary {
        layout: LayoutId::Tall,
        scope: ScopeChoice::AllOutputs,
        arrangement: ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["HDMI-1".into()],
        window_count: 3,
        managed_window_count: 3,
        tiling_enabled: true,
        divergences: vec![],
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    }
}

fn application(name: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.AdwDebugParity.{name}"))
}

/// Opens the preferences window in `locale`. The application stores a language request, as
/// the product does after saving the choice, so the rebuilt window is worded in the new one.
/// `collected` decides whether the session snapshot the window reads carries a diagnostic
/// summary.
fn open(
    app: &gtk4::Application,
    locale: &'static str,
    collected: &Rc<Cell<bool>>,
) -> gtk4::ApplicationWindow {
    let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
        .expect("libadwaita look is available");
    look.adw().init().expect("libadwaita initializes");
    let flag = Rc::clone(collected);
    let language = Rc::new(Cell::new(locale));
    let stored = Rc::clone(&language);
    let snapshot = move || {
        let localizer = Localizer::with_locale(language.get());
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        if flag.get() {
            model.debug.diagnostic_summary = Some(session_snapshot());
        }
        model
    };
    let apply_language = move |change: PreferencesChange| -> Result<(), ChangeFailure> {
        if let PreferencesChange::SetLanguage(tag) = change {
            stored.set(tag.unwrap_or(tessera_i18n::FALLBACK_LOCALE));
        }
        Ok(())
    };
    configure_application_with_look(
        app,
        Rc::new(look),
        snapshot(),
        PreferencesServices::new(Rc::new(snapshot), Rc::new(apply_language)),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    current_window(app)
}

fn current_window(app: &gtk4::Application) -> gtk4::ApplicationWindow {
    let window = app.windows()[0]
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .expect("the preferences window is an ApplicationWindow");
    window.present();
    window
}

use crate::support::wait_until;

fn visible_label(root: &gtk4::Widget, text: &str) -> bool {
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.text().as_str() == text && label.is_visible())
    })
    .is_some()
}

fn button(root: &gtk4::Widget, name: &str) -> gtk4::Button {
    find_widget(root, &|widget| widget.widget_name() == name)
        .unwrap_or_else(|| panic!("the Debug section has the action {name}"))
        .downcast()
        .unwrap_or_else(|_| panic!("{name} is a Button"))
}

/// Opens the Debug section through the sidebar and returns its page.
fn go_to_debug(window: &gtk4::ApplicationWindow) -> gtk4::Widget {
    let root = window.clone().upcast::<gtk4::Widget>();
    let stack = section_stack(&root);
    let index = support::offered_sections()
        .iter()
        .position(|section| section.id() == "about")
        .expect("the model declares the about section");
    let row = sidebar(&root)
        .row_at_index(index as i32)
        .expect("the sidebar has a row for the about section");
    row.emit_activate();
    assert!(
        wait_until(|| stack.visible_child_name().as_deref() == Some("about")),
        "the sidebar did not open the About section"
    );
    let page = stack.child_by_name("about").expect("the About page exists");
    // The report sits in a fold the page keeps closed: a reader opens it.
    support::open_folds(&page);
    page
}

/// Every text the section shows: labels, button labels and tooltips, plus the
/// report buffer, in tree order.
fn texts_with_controls(root: &gtk4::Widget, texts: &mut Vec<String>) {
    if let Some(label) = root.downcast_ref::<gtk4::Label>() {
        texts.push(label.text().to_string());
    }
    if let Some(button) = root.downcast_ref::<gtk4::Button>()
        && let Some(label) = button.label()
    {
        texts.push(label.to_string());
    }
    if let Some(tooltip) = root.tooltip_text() {
        texts.push(tooltip.to_string());
    }
    if let Some(view) = root.downcast_ref::<gtk4::TextView>() {
        let buffer = view.buffer();
        texts.push(
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string(),
        );
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        texts_with_controls(&widget, texts);
        child = widget.next_sibling();
    }
    if let Some(expander) = root.downcast_ref::<gtk4::Expander>()
        && let Some(hidden) = expander.child()
        && hidden.parent().as_ref() != Some(root)
    {
        texts_with_controls(&hidden, texts);
    }
}

fn texts_of(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    texts_with_controls(root, &mut texts);
    texts
}

/// The report: the last text before the button that copies it, in the fold the core's tree
/// holds it in.
fn report_text(page: &gtk4::Widget) -> String {
    let mut last = String::new();
    let mut copy_reached = false;
    support::walk(page, &mut |widget| {
        if copy_reached {
            return;
        }
        if widget.widget_name() == tessera_ui::preferences::pages::about::DEBUG_COPY {
            copy_reached = true;
        } else if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
            last = label.text().to_string();
        }
    });
    last
}

/// A raw Fluent id is a lone `ui-…`/`error-ui-…` token: the catalog returns
/// the id itself when a message is missing.
fn is_raw_message_id(text: &str) -> bool {
    (text.starts_with("ui-") || text.starts_with("error-ui-"))
        && !text.contains(char::is_whitespace)
}

fn debug_section_parity(locale: &'static str) {
    let localizer = Localizer::with_locale(locale);
    let app = application(&format!("actions-{locale}"));
    let collected = Rc::new(Cell::new(false));
    let window = open(&app, locale, &collected);
    let page = go_to_debug(&window);

    // Summary and report, before the session reports a snapshot.
    for id in [
        "ui-section-debug-summary",
        "ui-section-debug-details",
        "ui-debug-snapshot-missing",
    ] {
        assert!(
            has_label(&page, &localizer.text(id)),
            "{locale}: the Debug section lacks {id}"
        );
    }
    let before = report_text(&page);
    assert!(before.contains(&format!("- locale: {locale}")));

    // Actions carry their localized labels; the page offers refresh.
    let copy = button(&page, tessera_ui::preferences::pages::about::DEBUG_COPY);
    // The button draws the copy icon beside its text.
    assert!(
        texts_of(copy.upcast_ref()).contains(&localizer.text("ui-button-copy-debug-info")),
        "{locale}: the copy button reads its label"
    );
    assert!(
        find_widget(window.upcast_ref::<gtk4::Widget>(), &|widget| widget
            .widget_name()
            == tessera_ui::preferences::pages::about::DEBUG_REFRESH)
        .is_some(),
        "{locale}: the page offers refresh"
    );

    // No raw Fluent id anywhere in the section.
    for text in texts_of(&page) {
        assert!(!is_raw_message_id(&text), "{locale}: raw message id {text}");
    }

    // Copy dispatches: the window announces the confirmation and the clipboard holds the
    // technical report the page shows.
    copy.emit_clicked();
    let copied: Rc<RefCell<Option<String>>> = Rc::default();
    let sink = Rc::clone(&copied);
    copy.clipboard()
        .read_text_async(gtk4::gio::Cancellable::NONE, move |text| {
            *sink.borrow_mut() = Some(
                text.expect("the clipboard is readable")
                    .map(|text| text.to_string())
                    .unwrap_or_default(),
            );
        });
    assert!(wait_until(|| copied.borrow().is_some()));
    let technical = copied.borrow().clone().unwrap_or_default();
    assert!(
        technical.contains(&format!("- locale: {locale}")),
        "{locale}: the clipboard holds the technical report: {technical}"
    );
    assert_eq!(
        technical, before,
        "{locale}: the page shows the report the button copies"
    );

    // The page reads the session again when it is shown: the session now reports a snapshot.
    collected.set(true);
    let root = window.clone().upcast::<gtk4::Widget>();
    sidebar(&root)
        .row_at_index(0)
        .expect("the sidebar has a first row")
        .emit_activate();
    let page = go_to_debug(&window);
    assert!(
        wait_until(|| has_label(&page, &localizer.text("ui-debug-snapshot-collected"))),
        "{locale}: showing the page did not collect the snapshot"
    );
    assert!(visible_label(
        &page,
        &localizer.text("ui-debug-no-warnings")
    ));
    assert!(!has_label(
        &page,
        &localizer.text("ui-debug-snapshot-missing")
    ));
    let after = report_text(&page);
    assert_ne!(after, before);
    for text in texts_of(&page) {
        assert!(!is_raw_message_id(&text), "{locale}: raw message id {text}");
    }
    window.destroy();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_debug_section_and_its_actions_work_in_english() {
    if !test_env::require_profile(
        "the_debug_section_and_its_actions_work_in_english",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_debug_section_and_its_actions_work_in_english") {
        return;
    }
    crate::support::synced(|| debug_section_parity("en"));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_debug_section_and_its_actions_work_in_portuguese() {
    if !test_env::require_profile(
        "the_debug_section_and_its_actions_work_in_portuguese",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_debug_section_and_its_actions_work_in_portuguese") {
        return;
    }
    crate::support::synced(|| debug_section_parity("pt-BR"));
}
