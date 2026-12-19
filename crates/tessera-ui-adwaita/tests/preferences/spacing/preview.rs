// SPDX-License-Identifier: GPL-3.0-or-later
//! The spacing picture of the Spacing page follows the margin settings: the picture drawn
//! before and after a change of the margin differs, and with the margins off it shows no gap
//! while the page says what size stays saved.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_appearance_spacing`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};

use crate::support::{
    OpenPreferences, confirm_number, find_named, find_widget, is_shown, looks, open_on_section,
    open_with_services, settle, show_section, wait_until,
};

/// The height of the screen frame at a width of 420 px, from the core: with the panel strip
/// (the default in these tests) and without it.
fn frame_height(panel: bool) -> f64 {
    f64::from(tessera_ui::preview::screen_frame_height(
        420,
        panel,
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    ))
}

/// Whether the picture has the proportion of a screen frame `frame_height` px tall at 420 px
/// wide. It takes a frame after the first one for the height to follow the width, and again
/// after the strip comes or goes: the layout runs on the frame clock, which `settle` does not
/// wait for.
fn proportioned_to(preview: &gtk4::Widget, frame_height: f64) -> bool {
    let (width, height) = (f64::from(preview.width()), f64::from(preview.height()));
    width > 0.0 && (height - width * frame_height / 420.0).abs() <= 2.0
}

/// Whether the picture has the proportion of the core's screen frame with the panel strip.
fn proportioned(preview: &gtk4::Widget) -> bool {
    proportioned_to(preview, frame_height(true))
}

/// Whether `text` is on screen under the margin size: the line that says what stays saved.
fn says(scope: &gtk4::Widget, text: &str) -> bool {
    find_widget(scope, &|widget| {
        is_shown(widget)
            && widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == text)
    })
    .is_some()
}

/// What the page says under the margin size of `size` px while the margins are off.
fn stored(size: u32) -> String {
    tessera_ui::preferences::edit::margin_stored_text(
        &crate::support::en_localizer(),
        size,
        Default::default(),
    )
}

/// The size the margins keep in these tests: the page says nothing about a size of 0.
const KEPT: u32 = 12;

/// The default configuration with the margins off and `KEPT` saved.
fn model_with_kept_size() -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
    model.general.window_margins = false;
    model.general.window_margin_size = KEPT;
    model
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_spacing_preview_follows_the_values() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let english = crate::support::en_localizer();
            let model = model_with_kept_size();
            let (open, scope) = open_page(style, &look, &model);
            let preview = find_widget(&scope, &|widget| widget.has_css_class("spacing-preview"))
                .expect("the page draws the spacing picture");
            assert!(
                wait_until(|| preview.is_mapped() && proportioned(&preview)),
                "{style}: the picture is on screen"
            );
            let margins = find_named(&scope, ControlId::OuterMargins.id()).expect("the switch");
            let size = find_named(&scope, ControlId::TilingGap.id()).expect("the size field");
            let smart = find_named(&scope, ControlId::SmartMargins.id()).expect("the smart switch");

            // The page carries the sections the session can back, in order: the title bars
            // are left out while the adapter cannot hide them.
            let mut texts = Vec::new();
            support::texts_under(&scope, &mut texts);
            let mut at = 0;
            for id in [
                "ui-section-spacing-between-windows",
                "ui-section-spacing-screen-edges",
                "ui-section-spacing-usable-area",
            ] {
                let title = english.text(id);
                let found = texts[at..].iter().position(|text| *text == title);
                assert!(
                    found.is_some(),
                    "{style}: section {id} follows the previous: {texts:?}"
                );
                at += found.unwrap_or(0) + 1;
            }
            assert!(
                !smart.is_sensitive(),
                "{style}: smart margins are dimmed while the margins are off"
            );

            // Margins off: no gap, and the page says nothing is stored to show.
            let off = support::painted_pixels(&preview);
            assert!(
                says(&scope, &stored(KEPT)),
                "{style}: with the margins off the page says what stays saved"
            );

            // Margins on with a size: the picture shows the gap.
            margins.set_property("active", true);
            settle();
            assert!(
                smart.is_sensitive(),
                "{style}: smart margins are available once the margins are on"
            );
            confirm_number(&size, "10");
            assert!(
                open.changes
                    .borrow()
                    .contains(&PreferencesChange::SetMargins(tessera_ui::uniform_margins(
                        true, 10
                    ))),
                "{style}: the size was reported"
            );
            let wide = support::painted_pixels(&preview);
            assert_ne!(off, wide, "{style}: the picture changed with the margin");

            // A different size draws a different picture.
            confirm_number(&size, "20");
            let wider = support::painted_pixels(&preview);
            assert_ne!(wide, wider, "{style}: the picture follows the size");

            // Margins off again: the gap goes, the size stays saved and the note says it.
            margins.set_property("active", false);
            settle();
            assert_eq!(
                support::painted_pixels(&preview),
                off,
                "{style}: with the margins off the picture has no gap again"
            );
            assert!(
                says(&scope, &stored(20)),
                "{style}: the note names the size that stays saved"
            );
            open.window.destroy();
        }
    });
}

/// A margin switch whose write fails keeps the value on screen, so the rows that depend on it
/// follow the value shown: the size field, the slider and the smart switch open, and the
/// "kept at N px" note goes away.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_change_that_was_not_saved_still_moves_the_rows_that_depend_on_it() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let (_app, window) = open_with_services(
            "app.tesseratiling.test.appearance_spacing.not-saved",
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &tessera_ui_gtk_toolkit::PreferencesServices::new(
                Rc::new(model_with_kept_size),
                Rc::new(|change| match change {
                    PreferencesChange::SetWindowMargins(_) => Err(ChangeFailure::NotSaved {
                        message: "X".to_owned(),
                        detail: "disk full".to_owned(),
                    }),
                    _ => Ok(()),
                }),
            ),
        );
        let scope = show_section(&window, SectionId::Spacing, "not-saved");
        let margins = find_named(&scope, ControlId::OuterMargins.id()).expect("the switch");
        let size = find_named(&scope, ControlId::TilingGap.id()).expect("the size field");
        let slider = find_named(&scope, &format!("{}-slider", ControlId::TilingGap.id()))
            .expect("the slider");
        let smart = find_named(&scope, ControlId::SmartMargins.id()).expect("the smart switch");
        assert!(
            !size.is_sensitive() && !slider.is_sensitive() && !smart.is_sensitive(),
            "the rows start dimmed while the margins are off"
        );
        assert!(
            says(&scope, &stored(KEPT)),
            "the line under the size says what stays saved"
        );

        margins.set_property("active", true);
        settle();
        assert!(
            margins.property::<bool>("active"),
            "the switch keeps the value that could not be written"
        );
        assert!(
            size.is_sensitive() && slider.is_sensitive() && smart.is_sensitive(),
            "the rows open with the switch"
        );
        assert!(
            !says(&scope, &stored(KEPT)),
            "the note goes with the margins off"
        );
        window.destroy();
    });
}

/// An open Spacing page of `model`: the window (kept alive by the handle), and the page.
fn open_page(
    tag: &str,
    look: &Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>,
    model: &PreferencesModel,
) -> (OpenPreferences, gtk4::Widget) {
    let model = model.clone();
    open_on_section(
        OpenPreferences::builder(Rc::clone(look))
            .id(&format!("spacing_page.{tag}"))
            .model(move |shown| *shown = model.clone()),
        SectionId::Spacing,
        tag,
    )
}

/// The picture of the spacing opens the page, as wide as the core's screen frame on a wide
/// page and in its proportion: nothing of the page is above it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_spacing_preview_is_the_first_thing_on_the_page() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let english = crate::support::en_localizer();
            let model = PreferencesModel::from_config(Settings::default(), &english);
            let (open, page) = open_page(style, &look, &model);
            let preview = find_widget(&page, &|widget| widget.has_css_class("spacing-preview"))
                .expect("the page draws the spacing picture");
            let seen = wait_until(|| preview.is_mapped() && proportioned(&preview));
            assert!(
                seen,
                "{style}: the picture is on screen: mapped {} size {}x{} visible {} parent {:?} page {}x{}",
                preview.is_mapped(),
                preview.width(),
                preview.height(),
                preview.is_visible(),
                preview
                    .parent()
                    .map(|p| (p.type_().name(), p.width(), p.height(), p.is_mapped())),
                page.width(),
                page.height()
            );
            let top = |widget: &gtk4::Widget| {
                widget
                    .compute_point(&page, &gtk4::graphene::Point::zero())
                    .expect("both are on the page")
                    .y()
            };
            let bottom = top(&preview) + preview.height() as f32;
            for anchor in [
                ControlId::OuterMargins.id(),
                ControlId::TilingGap.id(),
                ControlId::TilingPadding.id(),
                ControlId::IgnoreMenuBar.id(),
            ] {
                let control = find_named(&page, anchor).expect("the control");
                assert!(
                    top(&control) >= bottom,
                    "{style}: {anchor} is below the picture"
                );
            }
            let title = english.text("ui-section-spacing-between-windows");
            let heading = find_widget(&page, &|widget| {
                widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == title)
            })
            .expect("the first section title");
            assert!(
                top(&heading) >= bottom,
                "{style}: the first section starts under the picture"
            );
            let (width, height) = (f64::from(preview.width()), f64::from(preview.height()));
            assert!(
                (style == "adwaita" || width <= 420.0) && proportioned(&preview),
                "{style}: the picture is {width} x {height}, in the proportion of the screen"
            );
            open.window.destroy();
        }
    });
}

/// While the windows leave the area the panels reserve, the picture draws the panel strip
/// over the top of the screen; once they use it, the strip goes and the windows rise.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preview_shows_a_panel_strip_until_the_reserved_area_is_used() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let english = crate::support::en_localizer();
            let mut model = PreferencesModel::from_config(Settings::default(), &english);
            model.general.ignore_menu_bar = false;
            let (open, page) = open_page(style, &look, &model);
            let preview = find_widget(&page, &|widget| widget.has_css_class("spacing-preview"))
                .expect("the page draws the spacing picture");
            assert!(
                wait_until(|| preview.is_mapped() && proportioned(&preview)),
                "{style}: the picture is on screen"
            );
            let area = find_named(&page, ControlId::IgnoreMenuBar.id()).expect("the area switch");

            let with_panel = support::painted_pixels(&preview);
            area.set_property("active", true);
            settle();
            assert!(
                open.changes
                    .borrow()
                    .contains(&PreferencesChange::SetIgnoreMenuBar(true)),
                "{style}: using the reserved area was reported"
            );
            assert!(
                wait_until(|| proportioned_to(&preview, frame_height(false))),
                "{style}: the picture gives the strip's room back to the windows"
            );
            assert_ne!(
                support::painted_pixels(&preview),
                with_panel,
                "{style}: the strip goes when the windows use the area"
            );

            area.set_property("active", false);
            assert!(
                wait_until(|| proportioned(&preview)),
                "{style}: the picture makes room for the strip again"
            );
            assert_eq!(
                support::painted_pixels(&preview),
                with_panel,
                "{style}: the strip comes back when the windows leave the area"
            );
            open.window.destroy();
        }
    });
}
