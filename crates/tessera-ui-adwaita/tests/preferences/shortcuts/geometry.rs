// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the text of the Shortcuts page sits from the edge of its card on libadwaita, against the
//! prototype's GNOME page: the title of "Base combinations" 16 px in, the text of a command row
//! 15 px in (the row's 14 px inside the card's line), a row 52 px high. Within 1 px.

use super::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Spacing;

/// How far `widget` starts from the left edge of `card`, in the page's pixels.
fn inset(page: &gtk4::Widget, card: &gtk4::Widget, widget: &gtk4::Widget) -> f32 {
    let at = |w: &gtk4::Widget| w.compute_bounds(page).expect("bounds").x();
    at(widget) - at(card)
}

/// The first label shown under `root`.
fn first_label(root: &gtk4::Widget) -> gtk4::Widget {
    let mut found = None;
    support::walk(root, &mut |w| {
        if found.is_none() && w.is::<gtk4::Label>() && w.is_mapped() {
            found = Some(w.clone());
        }
    });
    found.expect("a label is shown")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_combinations_title_and_the_command_rows_sit_at_the_prototype_insets() {
    crate::support::synced(|| {
        for (style, look) in looks().into_iter().filter(|(style, _)| *style == "adwaita") {
            let (_open, page) = open(style, look, None);
            settle();
            let toggle =
                support::find_named_as::<gtk4::ToggleButton>(&page, "shortcuts.modifier-group")
                    .expect("the base combinations have a toggle");
            let card = toggle.parent().expect("the fold card");
            let title = inset(&page, &card, &first_label(toggle.upcast_ref()));
            assert!(
                (title - 16.0).abs() <= 1.0,
                "{style}: the base combinations title sits {title} px from the card edge, not 16"
            );

            let mut row = None;
            support::walk(&page, &mut |w| {
                if row.is_none() && w.has_css_class("tessera-shortcut-row") && w.is_mapped() {
                    row = Some(w.clone());
                }
            });
            let row = row.expect("the page lists a command row");
            let list = std::iter::successors(row.parent(), |w| w.parent())
                .find(|w| w.is::<gtk4::ListBox>())
                .expect("the rows stand in a framed list");
            let text = inset(&page, &list, &first_label(&row));
            assert!(
                (text - 15.0).abs() <= 1.0,
                "{style}: a command row's text sits {text} px from the card edge, not 15"
            );
            let high = row.height();
            assert!(
                (high - 52).abs() <= 1,
                "{style}: a command row is {high} px high, not 52"
            );
        }
    });
}

/// The hint of the open base combinations pads itself as core decides (`Look::Pad`): inline it
/// pads as the combination rows under it, so its text starts on their text edge, the card's 1 px
/// line plus the list-row inline padding in from the card edge, not on the edge.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hint_of_the_open_base_combinations_sits_at_the_prototype_inset() {
    crate::support::synced(|| {
        for (style, look) in looks().into_iter().filter(|(style, _)| *style == "adwaita") {
            let (_open, page) = open(style, look, None);
            settle();
            let toggle =
                support::find_named_as::<gtk4::ToggleButton>(&page, "shortcuts.modifier-group")
                    .expect("the base combinations have a toggle");
            toggle.emit_clicked();
            // The opened body is measured: its allocation waits for the frame clock.
            support::settle_layout();
            let card = toggle.parent().expect("the fold card");
            let hint_text =
                tessera_i18n::Localizer::with_locale("en").text("ui-shortcuts-bases-hint");
            let mut hint = None;
            support::walk(&card, &mut |w| {
                if let Some(label) = w.downcast_ref::<gtk4::Label>()
                    && label.text() == hint_text
                    && w.is_mapped()
                {
                    hint = Some(w.clone());
                }
            });
            let hint = hint.expect("the open card shows its hint");
            let at = inset(&page, &card, &hint);
            let want = 1.0 + DrawnValues::list_row().padding.inline as f32;
            assert!(
                (at - want).abs() <= 1.0,
                "{style}: the hint sits {at} px from the card edge, not {want}"
            );
        }
    });
}

/// The buttons of a command row have the room of a control on both sides of their text, however
/// long the text is in a language.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_buttons_of_a_command_row_keep_their_side_padding_in_every_language() {
    let least = DesignValues::spacing(Spacing::ControlPadH) as f32;
    crate::support::synced(move || {
        for (style, look) in looks().into_iter().filter(|(style, _)| *style == "adwaita") {
            for locale in tessera_i18n::shipped_locales() {
                let open = OpenPreferences::builder(Rc::clone(&look))
                    .id(&format!("shortcuts.padding.{locale}"))
                    .locale(locale)
                    .open();
                let page = support::show_section(&open.window, SectionId::Shortcuts, style);
                support::settle_layout();
                let mut buttons = 0;
                support::walk(&page, &mut |w| {
                    if !(w.has_css_class("tessera-plain-button") && w.is_mapped()) {
                        return;
                    }
                    let in_row = std::iter::successors(w.parent(), |w| w.parent())
                        .any(|w| w.has_css_class("tessera-shortcut-row"));
                    if !in_row {
                        return;
                    }
                    buttons += 1;
                    // The coordinates of a widget leave out its padding: compare on the page.
                    let edges = |w: &gtk4::Widget| w.compute_bounds(&page).expect("bounds");
                    let (button, text) = (edges(w), edges(&first_label(w)));
                    let before = text.x() - button.x();
                    let after = button.x() + button.width() - text.x() - text.width();
                    assert!(
                        before >= least && after >= least,
                        "{locale}: {before} px before the text and {after} px after it, not {least}"
                    );
                });
                assert!(buttons > 0, "{locale}: no command row shows a button");
            }
        }
    });
}
