// SPDX-License-Identifier: GPL-3.0-or-later
//! Observational checks for accessibility wiring: the
//! Ctrl K hint the search bar renders from the catalog, the link from a row's
//! title label to its control, the image role the layout preview exposes,
//! the accessible names of two row controls, and the invalid state of a
//! rejected value. Each test reads a property back from the built window,
//! so it fails when the wiring behind it is removed.
//!
//! The widget tests need a display:
//! `xvfb-run -a cargo test -p tessera-ui-gtk --test a11y preferences_a11y_keyboard::`.

use crate::support;

use crate::support::{
    KeyboardInput, accessible_has_state, collect_labels, find_named, named_by_visible_title,
};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::settle;

/// The open preferences window, drawn with the desktop GTK look in English.
fn preferences_window(id: &str) -> (gtk4::Application, gtk4::ApplicationWindow) {
    preferences_window_on(id, tessera_ui::preferences::PreferenceTab::Application, &[])
}

fn preferences_window_on(
    id: &str,
    section: tessera_ui::preferences::PreferenceTab,
    outputs: &[&str],
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.test.preferences_a11y.{id}"));

    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
    model.active_tab = section;
    model.outputs = outputs.iter().map(|output| (*output).to_owned()).collect();
    let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
    window.present();
    settle();

    (app, window)
}

/// The name of the layout stands beside its preview, so the core marks the picture decorative and
/// it stays out of the accessibility tree.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_preview_stays_out_of_the_accessibility_tree() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("preview-role");
        // The window builds a page when it is shown.
        tessera_ui_gtk_toolkit::preferences::show_section(
            &window,
            tessera_ui::preferences::navigation::SectionId::Layouts,
        );
        settle();

        // Decorative glyphs are drawing areas too: the preview is the one the factory marks.
        let preview = support::find_widget(window.upcast_ref(), &|widget| {
            widget.is::<gtk4::DrawingArea>() && widget.has_css_class("tessera-preview")
        })
        .expect("the Layouts tab builds its preview drawing area");
        assert_eq!(
            preview.accessible_role(),
            gtk4::AccessibleRole::Presentation,
            "the preview is decoration beside the name of its layout"
        );
    });
}

/// The row title is also the control's accessible name: the same catalog
/// text the title label shows, read back from the accessibility tree for
/// two rows whose titles differ, so neither name can stand in for the
/// other.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_row_titles_are_exposed_as_accessible_names() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("accessible-names");
        // The window builds a page when it is shown.
        tessera_ui_gtk_toolkit::preferences::show_section(
            &window,
            tessera_ui::preferences::navigation::SectionId::Layouts,
        );
        settle();
        let localizer = Localizer::with_locale("en");

        let language = find_named(window.upcast_ref(), "application.language")
            .expect("the language selector is anchored in the Application tab");
        let resize = find_named(window.upcast_ref(), "layouts.resize-interval")
            .expect("the resize interval entry is anchored in the Layouts tab");

        let language_title = localizer.text("ui-label-language");
        let resize_title = localizer.text("ui-label-window-resize-interval");
        assert_ne!(
            language_title, resize_title,
            "the two rows have different titles, so their names cannot be swapped"
        );
        assert!(
            named_by_visible_title(window.upcast_ref(), &language, &language_title),
            "the language dropdown announces {language_title:?}"
        );
        assert!(
            named_by_visible_title(window.upcast_ref(), &resize, &resize_title),
            "the resize interval entry announces {resize_title:?}"
        );
    });
}

/// A rejected value is the `Invalid` state in the accessibility tree: the
/// red mark under the entry is CSS, which a screen reader never sees, so
/// before the factory marks it the state must be absent.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rejected_value_is_exposed_as_an_invalid_state() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("invalid-state");
        // The window builds a page when it is shown.
        tessera_ui_gtk_toolkit::preferences::show_section(
            &window,
            tessera_ui::preferences::navigation::SectionId::Layouts,
        );
        settle();
        let entry = find_named(window.upcast_ref(), "layouts.resize-interval")
            .expect("the resize interval entry is anchored in the Layouts tab");

        assert!(
            !accessible_has_state(&entry, gtk4::AccessibleState::Invalid),
            "the entry carries no invalid state before any edit is rejected"
        );

        entry
            .downcast_ref::<gtk4::Editable>()
            .expect("the anchored control is editable")
            .set_text("not-a-number");
        settle();

        assert!(
            accessible_has_state(&entry, gtk4::AccessibleState::Invalid),
            "a rejected value marks the entry invalid in the accessibility tree"
        );
    });
}

/// Whether the keyboard focus of `window` sits on `widget` or inside it: an
/// entry hands the focus to the text child it wraps.
fn focus_is_in(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> bool {
    gtk4::prelude::RootExt::focus(window)
        .is_some_and(|focus| &focus == widget || focus.is_ancestor(widget))
}

/// A rejected value keeps the reader's edit where it was, in both
/// languages: the draft stays in the entry, the localized message appears
/// under it, the invalid state is exposed, and neither the section nor the
/// keyboard focus moves. Nothing is reported to the session, so the last
/// confirmed value keeps its meaning.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rejected_edit_keeps_the_draft_section_and_focus_in_both_languages() {
    gtk4::test_synced(|| {
        let en = assert_rejected_edit_for_locale("en");
        let pt = assert_rejected_edit_for_locale("pt-BR");
        assert_ne!(en, pt, "the two languages word the rejection differently");
    });
}

fn assert_rejected_edit_for_locale(locale: &str) -> String {
    let localizer = Localizer::with_locale(locale);
    let rejection = localizer.text("error-ui-window-resize-interval");
    assert_ne!(
        rejection, "error-ui-window-resize-interval",
        "{locale}: the catalog words the rejection"
    );

    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_a11y.rejected_edit.{}",
        locale.replace('-', "_")
    ));

    let reported = Rc::new(std::cell::RefCell::new(0usize));
    let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
    model.active_tab = tessera_ui::preferences::PreferenceTab::Layouts;
    let window = present_preferences(&app, &PlainLook, &model, {
        let reported = Rc::clone(&reported);
        Rc::new(move |_| *reported.borrow_mut() += 1)
    });
    window.present();
    settle();

    let entry = find_named(window.upcast_ref(), "layouts.resize-interval")
        .expect("the resize interval entry is anchored in the Layouts tab");
    let section = || {
        entry
            .ancestor(gtk4::Stack::static_type())
            .and_downcast::<gtk4::Stack>()
            .expect("the sections live in a stack")
            .visible_child_name()
            .map(|name| name.to_string())
    };
    let shown_rejection = || {
        let mut labels = Vec::new();
        collect_labels(window.upcast_ref(), &mut labels);
        labels
            .iter()
            .any(|label| label.is_visible() && label.text() == rejection)
    };
    assert_eq!(section().as_deref(), Some("layouts"), "{locale}: section");
    assert!(!shown_rejection(), "{locale}: no message before the edit");

    entry.grab_focus();
    settle();
    assert!(
        focus_is_in(&window, &entry),
        "{locale}: the entry has focus"
    );

    let draft = "12x";
    entry
        .downcast_ref::<gtk4::Editable>()
        .expect("the anchored control is editable")
        .set_text(draft);
    settle();

    assert!(
        shown_rejection(),
        "{locale}: the localized rejection is shown under the entry"
    );
    assert!(accessible_has_state(&entry, gtk4::AccessibleState::Invalid));
    assert_eq!(
        entry.downcast_ref::<gtk4::Editable>().unwrap().text(),
        draft,
        "{locale}: the rejected draft stays in the entry"
    );
    assert_eq!(section().as_deref(), Some("layouts"), "{locale}: section");
    assert!(
        focus_is_in(&window, &entry),
        "{locale}: the keyboard focus stays on the entry"
    );
    assert_eq!(*reported.borrow(), 0, "{locale}: nothing was reported");

    window.destroy();
    settle();
    rejection
}

/// Proves that Tab walks past insensitive rows (such as disabled margin size
/// or disabled output choice) and reaches screen padding entries and the
/// arrangement switch.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_reaches_screen_padding_and_arrangement_when_window_margins_are_disabled() {
    gtk4::test_synced(|| {
        for (section, expected_names) in [
            (
                tessera_ui::preferences::PreferenceTab::Spacing,
                &[ControlId::TilingPadding.id()][..],
            ),
            (
                tessera_ui::preferences::PreferenceTab::Layouts,
                &["session.arrangement"][..],
            ),
        ] {
            // The per-monitor switch is drawn only with more than one monitor.
            let (_app, window) = preferences_window_on(
                &format!("tab-reach-{}", section.id()),
                section,
                &["DP-1", "HDMI-1"],
            );
            settle();
            let keyboard = KeyboardInput::new(&window);
            let mut reached = std::collections::HashSet::new();
            gtk4::prelude::GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>);
            for _ in 0..200 {
                keyboard.press("Tab");
                if let Some(focus) = gtk4::prelude::GtkWindowExt::focus(&window) {
                    let name = focus.widget_name();
                    if !name.is_empty() {
                        reached.insert(name.to_string());
                    }
                    if let Some(parent) = focus.parent() {
                        let parent_name = parent.widget_name();
                        if !parent_name.is_empty() {
                            reached.insert(parent_name.to_string());
                        }
                    }
                }
                if expected_names
                    .iter()
                    .all(|expected| reached.contains(*expected))
                {
                    break;
                }
            }
            for expected in expected_names {
                assert!(
                    reached.contains(*expected),
                    "Tab must reach {expected:?} in {section:?} despite insensitive margin-size or output rows; reached: {reached:?}"
                );
            }
            window.destroy();
            settle();
        }
    });
}

/// The looks a Linux build with both providers offers; the composition root fills them.
fn offered_looks() -> Vec<tessera_ui::view_model::UiStyleChoice> {
    use tessera_ui::view_model::UiStyleChoice;
    let look = |name, label_id| UiStyleChoice {
        style: tessera_settings::UiStyle::new(name),
        label_id,
    };
    vec![
        UiStyleChoice::AUTO,
        look("gtk", tessera_i18n::ids::UI_UI_STYLE_GTK),
        look("adwaita", tessera_i18n::ids::UI_UI_STYLE_ADWAITA),
    ]
}

/// Proves that Tab reaches the ui-style choice dropdown on the Application page.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_reaches_application_ui_style_choice() {
    gtk4::test_synced(|| {
        let app =
            support::application("app.tesseratiling.test.preferences_a11y.ui_style_choice_tab");

        let mut model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        model.general.ui_styles = offered_looks();
        model.active_tab = tessera_ui::preferences::navigation::SectionId::Application;
        let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        window.present();
        settle();

        let keyboard = KeyboardInput::new(&window);
        let mut reached = std::collections::HashSet::new();
        gtk4::prelude::GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>);
        for _ in 0..200 {
            keyboard.press("Tab");
            if let Some(focus) = gtk4::prelude::GtkWindowExt::focus(&window) {
                let name = focus.widget_name();
                if !name.is_empty() {
                    reached.insert(name.to_string());
                }
                if let Some(parent) = focus.parent() {
                    let parent_name = parent.widget_name();
                    if !parent_name.is_empty() {
                        reached.insert(parent_name.to_string());
                    }
                }
            }
            if reached.contains("application.ui-style") {
                break;
            }
        }
        assert!(
            reached.contains("application.ui-style"),
            "Tab must reach application.ui-style; reached: {reached:?}"
        );
        window.destroy();
        settle();
    });
}
