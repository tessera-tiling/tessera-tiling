// SPDX-License-Identifier: GPL-3.0-or-later
//! The size of the rule editor card in both looks, through the real Rules page: its width is the
//! one the core declares (`Measure::FormDialogWidth`, read from the table of the look) in the
//! four states of the form, and its height does not move when the reason line empties.

use super::*;

use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::GnomeHig;

/// One state of the form: whether the rule floats, whether it names an application.
struct Shot {
    state: &'static str,
    width: i32,
    height: i32,
    /// The reason line says why Save is off.
    reason: bool,
}

/// The table of the look `style` names.
fn declared(style: &str, measure: Measure) -> i32 {
    match style {
        "gtk" => GnomeHig.metric(measure),
        _ => Libadwaita.metric(measure),
    }
    .try_into()
    .expect("a measure fits a size")
}

/// The size of `form` once its layout has stopped moving: a dialog that opens or grows animates.
fn settled_size(form: &gtk4::Widget) -> (i32, i32) {
    let mut last = (form.width(), form.height());
    for _ in 0..10 {
        support::settle_layout();
        let now = (form.width(), form.height());
        if now == last {
            break;
        }
        last = now;
    }
    last
}

/// Whether the reason line reads a reason Save is off for.
fn reason_shown(form: &gtk4::Widget) -> bool {
    let reasons = [
        en("ui-rule-editor-needs-app"),
        en("ui-rule-editor-needs-effect"),
    ];
    support::find_widget(form, &|widget| {
        widget.is_mapped()
            && widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| reasons.iter().any(|reason| *reason == label.text()))
    })
    .is_some()
}

/// The check button that floats the windows: the "Then" choices are check buttons, not switches.
fn float_check(form: &gtk4::Widget) -> gtk4::CheckButton {
    let label = en("ui-rules-effect-float");
    support::find_widget(form, &|widget| {
        widget
            .downcast_ref::<gtk4::CheckButton>()
            .is_some_and(|check| check.label().as_deref() == Some(label.as_str()))
    })
    .and_downcast::<gtk4::CheckButton>()
    .expect("the editor has the check that floats the windows")
}

/// The editor of `look` in its four states, in the order a reader gets to them: the form opens
/// floating and empty; the reader names the application, unchecks "float", and clears the
/// application.
fn four_states(style: &str, look: Rc<dyn GtkLook>) -> Vec<Shot> {
    let (open, _page) = open(style, look, false, None);
    let form = open_editor(&open.window).1;
    let app = application_field(&form);
    let float = float_check(&form);
    assert!(float.is_active(), "{style}: a new rule opens floating");

    let mut shots = Vec::new();
    let mut shoot = |state: &'static str| {
        let (width, height) = settled_size(&form);
        shots.push(Shot {
            state,
            width,
            height,
            reason: reason_shown(&form),
        });
    };
    shoot("floating on, app empty");
    type_into(&app, "firefox");
    shoot("floating on, app named");
    float.set_active(false);
    shoot("floating off, app named");
    type_into(&app, "");
    shoot("floating off, app empty");
    shots
}

/// The card of the look `wanted` is as wide as the table of that look declares, in every state.
fn the_card_is_the_declared_width(wanted: &'static str) {
    crate::support::synced(move || {
        let mut seen = false;
        for (style, look) in looks().into_iter().filter(|(style, _)| *style == wanted) {
            seen = true;
            let width = declared(style, Measure::FormDialogWidth);
            for shot in four_states(style, look) {
                assert_eq!(
                    shot.width, width,
                    "{style}, {}: the card is the declared width",
                    shot.state
                );
            }
        }
        assert!(seen, "the {wanted} look is available");
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_plain_card_is_as_wide_as_the_core_declares_in_every_state() {
    the_card_is_the_declared_width("gtk");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_libadwaita_card_is_as_wide_as_the_core_declares_in_every_state() {
    the_card_is_the_declared_width("adwaita");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_height_does_not_change_when_the_reason_line_empties() {
    if !crate::support::test_env::require_profile(
        "the_card_height_does_not_change_when_the_reason_line_empties",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let least = declared(style, Measure::FormDialogMinHeight);
            let shots = four_states(style, look);
            let reasons: Vec<bool> = shots.iter().map(|shot| shot.reason).collect();
            assert_eq!(
                reasons,
                [true, false, true, true],
                "{style}: the reason line is empty only for a floating rule with an application"
            );
            let heights: Vec<(&str, i32)> = shots.iter().map(|s| (s.state, s.height)).collect();
            // Same application, only the effect differs: the reason line goes from a sentence to nothing.
            assert_eq!(
                shots[1].height, shots[2].height,
                "{style}: the card keeps its height when the reason line empties: {heights:?}"
            );
            assert!(
                shots.iter().all(|shot| shot.height >= least),
                "{style}: the card is at least the declared least height {least}: {heights:?}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_dialog_size_does_not_change_when_toggling_keep_floating() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let form = open_editor(&open.window).1;
            let dialog = support::find_named(
                open.window.upcast_ref(),
                tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME,
            )
            .or_else(|| form.root().map(|root| root.upcast::<gtk4::Widget>()))
            .expect("the rule editor sits in its dialog surface");
            let app = application_field(&form);
            let float = float_check(&form);
            assert!(float.is_active(), "{style}: a new rule opens floating");

            let before = settled_size(&dialog);
            let form_before = settled_size(&form);
            assert!(
                before.0 > 0 && before.1 > 0,
                "{style}: dialog has non-zero size: {before:?}"
            );

            float.set_active(false);
            assert_eq!(
                settled_size(&dialog),
                before,
                "{style}: dialog width and height stay unchanged when unchecking Keep floating (empty app)"
            );
            assert_eq!(
                settled_size(&form),
                form_before,
                "{style}: form width and height stay unchanged when unchecking Keep floating (empty app)"
            );

            float.set_active(true);
            assert_eq!(
                settled_size(&dialog),
                before,
                "{style}: dialog width and height stay unchanged when re-checking Keep floating (empty app)"
            );

            type_into(&app, "firefox");
            assert_eq!(
                settled_size(&dialog),
                before,
                "{style}: dialog width and height stay unchanged after naming the app"
            );

            float.set_active(false);
            assert_eq!(
                settled_size(&dialog),
                before,
                "{style}: dialog width and height stay unchanged when unchecking Keep floating (named app)"
            );

            float.set_active(true);
            assert_eq!(
                settled_size(&dialog),
                before,
                "{style}: dialog width and height stay unchanged when re-checking Keep floating (named app)"
            );
        }
    });
}

/// The form is all on screen: the footer buttons sit inside the dialog, the "Then" choices are
/// check buttons rather than switches, and the "Which windows" radios fill each line before they
/// wrap to the next.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_form_shows_its_footer_checks_and_one_row_of_radios() {
    if !crate::support::test_env::require_profile(
        "the_form_shows_its_footer_checks_and_one_row_of_radios",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, _page) = open(style, look, false, None);
            let form = open_editor(&open.window).1;
            let (_, height) = settled_size(&form);
            let save = button_of(&form, &en("ui-rule-editor-save"));
            let bottom = save
                .compute_bounds(&form)
                .map(|bounds| bounds.y() + bounds.height())
                .expect("the save button has bounds in the form");
            assert!(
                bottom <= height as f32,
                "{style}: the footer is inside the form ({bottom} > {height})"
            );
            assert!(
                support::find_typed::<gtk4::Switch>(&form).is_none(),
                "{style}: the effects are check buttons, not switches"
            );
            let radios: Vec<gtk4::Widget> = support::widgets_under(&form)
                .into_iter()
                .filter(|widget| widget.is_mapped())
                .filter(|widget| {
                    widget
                        .downcast_ref::<gtk4::CheckButton>()
                        .is_some_and(|check| {
                            check
                                .first_child()
                                .is_some_and(|mark| mark.css_name() == "radio")
                        })
                })
                .collect();
            assert!(radios.len() >= 3, "{style}: three radios: {}", radios.len());
            // The core declares the radios a wrapping group: they share a line while the next
            // one fits beside the last at the option gap, and only then start another.
            let flow = radios[0]
                .parent()
                .and_then(|item| item.parent())
                .and_downcast::<gtk4::FlowBox>()
                .expect("the radios sit in a wrapping group");
            let line = flow.compute_bounds(&form).expect("the group has bounds");
            let end = line.x() + line.width();
            let gap = flow.column_spacing() as f32;
            let frames: Vec<gtk4::graphene::Rect> = radios
                .iter()
                .filter_map(|radio| radio.compute_bounds(&form))
                .collect();
            for pair in frames.windows(2) {
                let (last, next) = (&pair[0], &pair[1]);
                let fits = last.x() + last.width() + gap + next.width() <= end + 0.5;
                let shared = (next.y() - last.y()).abs() < 0.5;
                assert_eq!(
                    shared, fits,
                    "{style}: a radio shares the line only while it fits there: \
                     {last:?} then {next:?} in a line ending at {end}"
                );
                if !shared {
                    assert!(
                        (next.x() - line.x()).abs() < 0.5 && next.y() > last.y(),
                        "{style}: a radio that does not fit starts the next line: {next:?}"
                    );
                }
            }
        }
    });
}
