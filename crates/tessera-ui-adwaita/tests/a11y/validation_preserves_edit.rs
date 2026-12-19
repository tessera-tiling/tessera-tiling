// SPDX-License-Identifier: GPL-3.0-or-later
//! A refused edit in the libadwaita look keeps the reader where they were,
//! in both languages: the localized rejection shows in the row, the session's
//! refusal reveals the failure banner, and neither the section nor the keyboard
//! focus moves.
//!
//! The widget tests need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y validation_preserves_edit -- --test-threads=1`.

use crate::support;
use crate::support::DISPLAY_PROFILES;
use crate::support::test_env;

use crate::support::{adwaita_look, find_widget};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::PreferenceTab;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

const RANGE_ID: &str = "error-ui-window-resize-interval";
const UNSAVED_ID: &str = "ui-preference-draft-not-saved";
const ANCHOR: &str = ControlId::ResizeInterval.id();

use crate::support::{focus_is_inside, settle, wait_until, widgets_under};

fn stack_of(window: &gtk4::ApplicationWindow) -> gtk4::Stack {
    find_widget(window.upcast_ref(), &|widget| {
        widget
            .downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name("spacing").is_some())
    })
    .and_downcast::<gtk4::Stack>()
    .expect("the sections live in a stack")
}

/// Opens the libadwaita preferences window on the Layouts section, with a
/// session that answers every change with `outcome`.
fn open_layouts(
    locale: &str,
    outcome: Rc<dyn Fn() -> Result<(), tessera_ui::ChangeFailure>>,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.AdwA11yEdit.{}",
        locale.replace('-', "_")
    ));

    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.active_tab = PreferenceTab::Layouts;
    let snapshot = model.clone();
    configure_application_with_look(
        &app,
        adwaita_look(),
        model,
        PreferencesServices::new(
            Rc::new(move || snapshot.clone()),
            Rc::new(move |_| outcome()),
        ),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app
        .windows()
        .first()
        .unwrap()
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .unwrap();
    window.present();
    let stack = stack_of(&window);
    stack.set_visible_child_name("layouts");
    assert!(wait_until(|| window.is_active() && stack.is_mapped()));

    (app, window)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_edit_keeps_the_section_and_focus_in_both_languages() {
    if !test_env::require_profile(
        "a_refused_edit_keeps_the_section_and_focus_in_both_languages",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("a_refused_edit_keeps_the_section_and_focus_in_both_languages")
    {
        return;
    }
    crate::support::synced(|| {
        let mut range_messages = Vec::new();
        let mut banner_messages = Vec::new();
        for locale in ["en", "pt-BR"] {
            let localizer = Localizer::with_locale(locale);
            let range = localizer.text(RANGE_ID);
            let unsaved = localizer.text(UNSAVED_ID);
            assert_ne!(
                range, RANGE_ID,
                "{locale}: the catalog words the range rejection"
            );
            assert_ne!(
                unsaved, UNSAVED_ID,
                "{locale}: the catalog words the unsaved edit"
            );

            let refused = Rc::new(Cell::new(false));
            let calls = Rc::new(RefCell::new(0usize));
            let refusal_reason = format!("refused-by-session-{locale}");
            let (_app, window) = open_layouts(locale, {
                let refused = Rc::clone(&refused);
                let calls = Rc::clone(&calls);
                let reason = refusal_reason.clone();
                Rc::new(move || {
                    *calls.borrow_mut() += 1;
                    if refused.get() {
                        Err(tessera_ui::ChangeFailure::Rejected(reason.clone()))
                    } else {
                        Ok(())
                    }
                })
            });

            // The resize interval stands in the open "new windows" group: the row is on the
            // page without the reader opening anything.
            let row = find_widget(window.upcast_ref(), &|widget| {
                widget.widget_name() == ANCHOR
            })
            .expect("the resize interval row is anchored in the Layouts section");
            // The core declares the resize interval a value-wide number with a unit, and the
            // adwaita look draws it as the plain `GtkSpinButton` of its row, beside the unit.
            assert_eq!(
                row.type_().name(),
                "GtkSpinButton",
                "{locale}: the percent entry"
            );
            let editable = row
                .downcast_ref::<gtk4::Editable>()
                .expect("GtkSpinButton implements Editable");
            // The rejection line joins the field box, the one that holds the field's own name
            // label above its row, so it does not exist before the edit: the box is searched.
            let band = std::iter::successors(row.parent(), |widget| widget.parent())
                .filter(|widget| {
                    widgets_under(widget).iter().any(|child| {
                        child.is::<gtk4::Label>()
                            && child.has_css_class("body")
                            && !child.has_css_class("tessera-secondary")
                    })
                })
                // The second box that holds the field's name label: the one above the field box
                // takes the refusal line.
                .nth(1)
                .expect("the box of the field of the entry row");
            let banner_labels = |banner: &gtk4::Widget| -> String {
                widgets_under(banner)
                    .iter()
                    .filter_map(|widget| {
                        let label = widget.downcast_ref::<gtk4::Label>()?;
                        (label.is_visible() && label.is_mapped()).then(|| label.text().to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let unsaved_banner = || {
                find_widget(window.upcast_ref(), &|widget| {
                    (widget.has_css_class("tessera-banner")
                        || widget.has_css_class("tessera-drawn-failure"))
                        && widget.is_mapped()
                        && banner_labels(widget).contains(&unsaved)
                })
            };
            let section = || {
                stack_of(&window)
                    .visible_child_name()
                    .map(|name| name.to_string())
            };
            let row_texts = || {
                let mut texts = Vec::new();
                texts.extend(
                    widgets_under(band.upcast_ref())
                        .iter()
                        .filter_map(|widget| {
                            let label = widget.downcast_ref::<gtk4::Label>()?;
                            (label.is_visible() && label.is_mapped())
                                .then(|| label.text().to_string())
                        }),
                );
                texts
            };

            assert_eq!(section().as_deref(), Some("layouts"), "{locale}: section");
            // The window also carries a standing notice banner (the shortcuts are not registered
            // in a test session): what must not be there is the unsaved edit.
            assert!(
                unsaved_banner().is_none(),
                "{locale}: no unsaved-edit banner before the edit"
            );
            assert!(
                !row_texts().contains(&range),
                "{locale}: no message before the edit"
            );
            assert!(
                !row.has_css_class("error"),
                "{locale}: no error class on row before edit"
            );

            row.grab_focus();
            settle();
            assert!(
                focus_is_inside(&window, &row),
                "{locale}: the row has focus"
            );

            // Local validation failure (range / parse failure).
            // The spin button reports a text that is no whole number as it is typed, so the
            // invalid percentage ("12x") is rejected at once.
            let draft = "12x";
            editable.set_text(draft);

            // The row stays in its open group; the label maps on a later frame.
            assert!(
                wait_until(|| row_texts().contains(&range)),
                "{locale}: localized range rejection text appears in row"
            );
            assert!(
                row.has_css_class("error"),
                "{locale}: row takes error CSS class"
            );
            assert_eq!(
                editable.text(),
                draft,
                "{locale}: draft edit is preserved in the entry"
            );
            assert_eq!(
                section().as_deref(),
                Some("layouts"),
                "{locale}: section preserved during validation error"
            );
            assert!(
                focus_is_inside(&window, &row),
                "{locale}: focus preserved on entry during validation error"
            );
            assert_eq!(
                *calls.borrow(),
                0,
                "{locale}: nothing emitted to session on local validation failure"
            );

            // Session refusal (valid local parse, but rejected by backend).
            // Setting a valid number ("15") when refused=true will emit to session and fail.
            refused.set(true);
            editable.set_text("15");
            row.downcast_ref::<gtk4::SpinButton>()
                .expect("the percent entry is a GtkSpinButton")
                .update();
            settle();

            assert!(
                wait_until(|| unsaved_banner().is_some()),
                "{locale}: failure banner is shown on session refusal"
            );
            let banner_title = banner_labels(&unsaved_banner().expect("the refusal banner stays"));
            assert!(
                banner_title.contains(&unsaved),
                "{locale}: banner contains localized unsaved string ({unsaved})"
            );
            assert!(
                banner_title.contains(&refusal_reason),
                "{locale}: banner contains the refusal error text"
            );
            assert_eq!(
                section().as_deref(),
                Some("layouts"),
                "{locale}: section preserved on session refusal"
            );
            assert!(
                focus_is_inside(&window, &row),
                "{locale}: focus preserved on entry on session refusal"
            );

            range_messages.push(range);
            banner_messages.push(unsaved);
            window.destroy();
            settle();
        }
        assert_ne!(
            range_messages[0], range_messages[1],
            "en and pt-BR range rejection messages differ"
        );
        assert_ne!(
            banner_messages[0], banner_messages[1],
            "en and pt-BR banner messages differ"
        );
    });
}
