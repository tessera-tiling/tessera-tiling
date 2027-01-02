// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use std::rc::Rc;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::{ChangeFailure, SectionId};

crate::support::qt_tests! {
    /// The pixel rows write the localized unit after the field, as the GTK rows do;
    /// a row without a unit draws none.
    fn the_gap_and_padding_rows_show_the_unit_after_the_field() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let px = tessera_i18n::Localizer::with_locale("en").text("ui-unit-pixels");
        for anchor in ["tiling.gap", "tiling.padding"] {
            let unit = format!("settings-row-{anchor}-unit");
            assert_eq!(open.text(&unit, "text"), px, "{anchor}");
            assert_eq!(open.text(&unit, "visible"), "true", "{anchor}");
        }
    }

    /// The margin size is read-only while the window margins are off, and follows the
    /// switch as the reader flips it, as in the GTK tab.
    fn the_margin_size_follows_the_window_margins_switch() {
        // The session follows the accepted change, as the application's does: the page shows
        // the confirmed model.
        let open = OpenWindow::builder()
            .follow(|model, change| {
                if let PreferencesChange::SetWindowMargins(on) = change {
                    model.general.window_margins = *on;
                }
            })
            .open();
        open.show(SectionId::Spacing);
        let size = "settings-row-tiling.gap";
        let switch = "settings-row-tiling.outer-margins";
        assert_eq!(open.text(size, "enabled"), "false");

        assert!(open.root.set_text(switch, "checked", "true"));
        assert!(open.root.emit(switch, "toggled"));
        support::settle();
        assert_eq!(open.text(size, "enabled"), "true");

        assert!(open.root.set_text(switch, "checked", "false"));
        assert!(open.root.emit(switch, "toggled"));
        support::settle();
        assert_eq!(open.text(size, "enabled"), "false");
    }

    /// With the window margins off the size row keeps the core's line ("Kept at N px...") as its
    /// description: the page words nothing of its own.
    fn the_margin_size_row_shows_the_cores_stored_line_while_the_margins_are_off() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let model = tessera_ui::view_model::UiModel::for_locale("en");
        let general = &model.preferences.general;
        assert!(!general.window_margins);
        let kept = tessera_ui::preferences::edit::margin_stored_text(
            &model.localizer(),
            general.window_margin_size,
            general.terms,
        );
        assert_eq!(open.text("settings-row-tiling.gap", "description"), kept);
    }

    /// A save the file cannot take (`NotSaved`: the value was valid, the write failed) keeps the
    /// value the reader chose, as the core's page does: the switch stays on, the margin size
    /// beside it opens with it, the session was asked once, and the window's failure band names
    /// the failure and offers the retry.
    fn a_failed_save_keeps_the_chosen_margins_and_the_band_offers_the_retry() {
        let open = OpenWindow::builder()
            .judge(|_, _| {
                Err(ChangeFailure::NotSaved {
                    message: "not saved".to_owned(),
                    detail: "disk full".to_owned(),
                })
            })
            .open();
        let sent = Rc::clone(&open.sent);
        open.show(SectionId::Spacing);
        let size = "settings-row-tiling.gap";
        let switch = "settings-row-tiling.outer-margins";
        assert_eq!(open.text(size, "enabled"), "false");

        assert!(open.root.set_text(switch, "checked", "true"));
        assert!(open.root.emit(switch, "toggled"));
        support::settle();
        assert!(
            sent.borrow()
                .iter()
                .filter(|change| matches!(change, PreferencesChange::SetWindowMargins(true)))
                .count()
                == 1,
            "the session was asked once to save the margins and could not"
        );
        assert_eq!(open.text(switch, "checked"), "true");
        assert_eq!(open.text(size, "enabled"), "true");
        assert!(
            support::until(|| open.text("feedback", "text").contains("not saved")),
            "the band names the failure: {}",
            open.text("feedback", "text")
        );
        assert_eq!(open.text("feedback-retry", "visible"), "true");
    }

    /// The screen padding is a slider and a field for the four sides: either one ends the edit
    /// with the one change.
    fn the_padding_has_a_slider_and_a_field_for_the_four_sides() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let row = "settings-row-tiling.padding";
        let (slider, field) = (format!("{row}-slider"), format!("{row}-field"));
        assert!(open.root.type_of(&slider).is_some(), "the row has a slider");
        assert!(open.root.type_of(&field).is_some(), "the row has a field");
        assert!(open.root.set_text(&slider, "value", "12"));
        assert!(open.root.emit(&slider, "moved"));
        support::settle();
        assert!(open.root.set_text(&field, "value", "25"));
        assert!(open.root.emit(&field, "valueModified"));
        support::settle();
        assert_eq!(
            open.sent(),
            [
                PreferencesChange::SetPadding(12),
                PreferencesChange::SetPadding(25)
            ]
        );
    }

    /// "Float small windows" is one line the rules page declares (`others/card/small-windows`): the
    /// switch, the number and its unit, the number off while the switch is off.
    fn the_small_window_limit_is_one_line_with_its_switch() {
        // The session follows the accepted rule change, as the application's does: no limit is
        // the rule off.
        let open = OpenWindow::builder()
            .follow(|model, change| {
                if let PreferencesChange::SetRules(fields) = change {
                    model.floating.float_small_windows = fields.small_window_threshold.is_some();
                    if let Some(limit) = fields.small_window_threshold {
                        model.floating.small_window_threshold = limit;
                    }
                }
            })
            .open();
        open.show(SectionId::Rules);
        let (switch, field, unit) = (
            "rules-small-windows-switch",
            "rules-small-windows-threshold",
            "rules-small-windows-unit",
        );
        assert_eq!(open.text(field, "value"), "500");
        assert_eq!(open.text(field, "enabled"), "true");
        assert_eq!(
            open.text(unit, "text"),
            tessera_i18n::Localizer::with_locale("en").text("ui-unit-pixels")
        );
        let centre = |object: &str| open.number(object, "y") + open.number(object, "height") / 2.0;
        assert!(
            (centre(field) - centre(unit)).abs() < 1.0,
            "the unit is not on the line of the number"
        );
        assert!(
            (centre(field) - centre(switch)).abs() < 1.0,
            "the switch is not on the line of the number"
        );
        assert!(
            open.number(field, "x") + open.number(field, "width") <= open.number(unit, "x"),
            "the unit does not follow the number"
        );
        assert!(
            open.number(unit, "x") + open.number(unit, "width") <= open.number(switch, "x"),
            "the switch does not follow the unit (order: size, unit, switch)"
        );

        assert!(open.root.set_text(switch, "checked", "false"));
        support::settle();
        assert_eq!(open.text(field, "enabled"), "false");
        assert!(open.root.set_text(switch, "checked", "true"));
        support::settle();
        assert_eq!(open.text(field, "enabled"), "true");

        assert!(open.root.set_text(field, "value", "300"));
        assert!(open.root.emit(field, "valueModified"));
        support::settle();
        let sent = open.sent();
        assert!(
            matches!(
                sent.last(),
                Some(PreferencesChange::SetRules(fields)) if fields.small_window_threshold == Some(300)
            ),
            "the number did not reach the limit: {sent:?}"
        );
    }

    /// The small-window line stands inside the padding of its row, as the other rows of the card do,
    /// and its help has the size and the lines of a caption.
    fn the_small_window_line_keeps_the_padding_of_its_row() {
        let open = OpenWindow::open();
        open.show(SectionId::Rules);
        for width in ["1120", "430"] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            let rect = |part: &str| {
                let name = format!("rules-small-windows{part}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("{name} is not drawn"))
            };
            let [x, y, w, h] = rect("");
            for part in ["-label", "-help", "-threshold", "-switch"] {
                let [left, top, wide, high] = rect(part);
                assert!(left >= x + 12.0 && left + wide <= x + w - 12.0, "{width} px: {part} leaves the padding at a side");
                assert!(top >= y + 10.0 && top + high <= y + h - 10.0, "{width} px: {part} leaves the padding above or below");
            }
            let help = "rules-small-windows-help";
            assert!(open.number(help, "font.pointSize") < open.number("rules-small-windows-label", "font.pointSize"));
            let lines = open.number(help, "lineCount") * open.number(help, "lineHeight");
            assert!(lines > 0.0 && (rect("-help")[3] - lines).abs() < 1.0, "{width} px: the help is not as high as its lines");
            if width == "1120" {
                assert!((h - lines - 20.0).abs() < 1.0, "the row is {h} px, its help {lines} px");
            }
        }
    }

    /// The compact window keeps the small-window line a line: the label with its help under it,
    /// both from the left, and the controls beside them. A row with a pop-up does stack there.
    fn the_small_window_line_keeps_its_controls_beside_the_text_when_compact() {
        let open = OpenWindow::open();
        open.show(SectionId::Rules);
        let label = "rules-small-windows-label";
        assert_eq!(open.text(label, "horizontalAlignment"), "AlignRight");
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        assert_eq!(open.text("preferences", "compact"), "true");
        assert_eq!(open.text(label, "horizontalAlignment"), "AlignLeft");
        let help = "rules-small-windows-help";
        assert_eq!(open.number(help, "x"), open.number(label, "x"));
        assert!(open.number(help, "y") >= open.number(label, "y") + open.number(label, "height"));
        assert_eq!(open.text("rules-small-windows", "columns"), "2");

        open.show(SectionId::Application);
        let row = open.row("application.language");
        let (label, controls) = (format!("{row}-label"), format!("{row}-controls"));
        assert!(
            open.number(&controls, "y") >= open.number(&label, "y") + open.number(&label, "height"),
            "the pop-up does not stand under its label"
        );
    }

    /// Scrolling the About page without a flick (its scroll bar, Page Up) lets go of the card
    /// a search answer revealed: a group unfolded later leaves the view where the reader put it.
    fn scrolling_the_about_page_lets_go_of_the_revealed_card() {
        let open = OpenWindow::open();
        let page = i32::try_from(open.show(SectionId::About)).unwrap();
        // The page is one help card now: a long log makes it taller than the view, so the
        // license answer has somewhere to scroll to.
        open.click("diag-log", "the log fold opens on a press");
        assert!(
            open.root
                .set_text("diag-log-rows", "implicitHeight", "3000")
        );
        assert!(
            open.root
                .invoke_text("selectSection", "about.license-view", page)
        );
        let scrolled = || open.text("about-view", "contentY").parse::<f64>().unwrap();
        assert!(support::until(|| scrolled() > 0.0), "the answer scrolled");

        // What a scroll bar drag or Page Up does: moves the view, with no movement started.
        assert!(open.root.set_text("about-view", "contentY", "0"));
        assert!(open.root.set_text("diag-log", "collapsed", "false"));
        support::settle();
        assert_eq!(scrolled(), 0.0, "the unfolded group pulled the view back");
    }
}
