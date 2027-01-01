// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page (`qml/LayoutGalleryPanel.qml`) and its `LayoutsController`: what the page
//! tells the reader after an input, what it shows when the session refuses one, and that the
//! list of the cycle draws its rows in the cycle's order. The card of the layout shown, its
//! controls and the texts are the panel's own and are tested in `components/gallery.rs`.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, assert_paints, keep_both_schemes};
use crate::support::picture::settled;
use std::rc::Rc;
use tessera_core::layout::{LayoutId, OutputClass};
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::preferences::{
    CustomLayoutRow, CustomLayoutStatus, LayoutSuggestionRow, LayoutsGallery, PreferencesChange,
    PreferencesModel, SwapAnswer, SwapOfferRow, SwapUndoRow,
};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::focus_ring;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::view_model::UiModel;
use tessera_ui::{ChangeFailure, SectionId};
use tessera_ui_qt::platform::bridge;
use tessera_ui_tables::qt::QtTable;

const GALLERY_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/LayoutGalleryPanel.qml";

/// The gallery panel on `model` in a window wide enough for its two columns, as the
/// Preferences window opens it, with the changes of the page applied to the model as the
/// application applies them. The probe file lives as long as the window is used.
fn open_gallery(model: PreferencesModel, width: u32, height: u32, compact: bool) -> OpenWindow {
    let probe = QmlProbe::write_file(
        "GalleryProbe.qml",
        &format!(
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {{\n objectName: \"gallery-probe-window\"\n width: {width}\n height: {height}\n visible: true\n \
             property bool compact: {compact}\n \
             LayoutGalleryPanel {{ id: shown; objectName: \"layouts-panel\"; anchors.fill: parent }}\n \
             PanelLayout {{ panel: shown; compact: {compact} }}\n}}\n"
        ),
    );
    OpenWindow::builder()
        .model(model)
        .follow(|model, change| match change {
            PreferencesChange::SetLayoutCycle(cycle) => {
                model.layouts.active_cycle.clone_from(cycle);
            }
            PreferencesChange::SelectLayout(layout) => model.selected_layout = *layout,
            PreferencesChange::SetMainPaneCount(count) => model.main_pane_count = *count,
            PreferencesChange::SetMainPaneRatio(ratio) => model.main_pane_ratio_percent = *ratio,
            _ => {}
        })
        .open_at(&probe.url)
}

/// A model whose cycle holds the first two layouts of the catalog and whose default is the
/// second, so the card shows a layout the cycle can move.
fn gallery_model() -> PreferencesModel {
    let mut model = UiModel::for_locale("en").preferences;
    let ids: Vec<_> = model.layouts.available().iter().map(|e| e.id).collect();
    model.selected_layout = ids[1];
    model.layouts.active_cycle = vec![ids[0], ids[1]];
    model.main_pane_count = 2;
    model.main_pane_ratio_percent = 70;
    model
}

/// The ids of the layouts of the catalog, in the order the gallery offers them.
fn catalog(window: &OpenWindow) -> Vec<tessera_core::layout::LayoutId> {
    LayoutsGallery::new(&window.held.borrow(), &Localizer::with_locale("en"))
        .entries()
        .iter()
        .map(|entry| entry.id)
        .collect()
}

/// The monitor DP-2, higher than wide, with a layout suggested for it.
fn portrait_monitor() -> LayoutSuggestionRow {
    LayoutSuggestionRow {
        output: "DP-2".to_owned(),
        name: "DP-2".to_owned(),
        class: OutputClass::Portrait,
        width_mm: 340,
        measured: true,
        layout: Some(LayoutId::Row),
    }
}

/// The Preferences window on the Layouts page, with a layout suggested for the monitor DP-2.
fn open_with_a_suggestion() -> OpenWindow {
    let window = OpenWindow::builder()
        .edit(|model| {
            model.layout_suggestions = vec![portrait_monitor()];
        })
        .follow(|model, change| match change {
            PreferencesChange::ApplyLayoutSuggestion { output } => {
                if let Some(row) = model
                    .layout_suggestions
                    .iter_mut()
                    .find(|row| &row.output == output)
                    && let Some(layout) = row.layout.take()
                {
                    model.workspace_output_layouts.push((
                        model.active_workspace,
                        row.name.clone(),
                        layout,
                    ));
                }
            }
            PreferencesChange::DismissLayoutSuggestion { output } => {
                if let Some(row) = model
                    .layout_suggestions
                    .iter_mut()
                    .find(|row| &row.output == output)
                {
                    row.layout = None;
                }
            }
            _ => {}
        })
        .open();
    window.show(SectionId::Layouts);
    window
}

/// The Preferences window on the Layouts page, with a refused swap and the swap before it.
fn open_with_swap_bands() -> OpenWindow {
    let window = OpenWindow::builder()
        .edit(|model| {
            model.swap_offer = Some(SwapOfferRow {
                id: "offer".to_owned(),
                layout: "Wide".to_owned(),
                conflict: "Music needs more room.".to_owned(),
                outside_cycle: false,
            });
            model.swap_undo = Some(SwapUndoRow {
                id: "before".to_owned(),
                receipt: "Music and Messages swapped places.".to_owned(),
            });
        })
        .follow(|model, change| match change {
            PreferencesChange::AnswerSwap {
                answer: SwapAnswer::Undo,
                ..
            } => model.swap_undo = None,
            PreferencesChange::AnswerSwap { .. } => model.swap_offer = None,
            _ => {}
        })
        .open();
    window.show(SectionId::Layouts);
    window
}

crate::support::qt_tests! {
    /// A refused swap and the swap before it are two bands over the cycle, with the sentences and
    /// the buttons the core declares.
    fn the_swap_offer_and_its_undo_are_drawn_over_the_cycle() {
        let window = open_with_swap_bands();
        let rect = |name: &str| {
            window
                .root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the page draws no {name}"))
        };
        let (offer, undo) = (rect("layouts-swap-offer"), rect("layouts-swap-undo"));
        assert!(offer[3] > 0.0 && undo[3] > 0.0, "{offer:?} and {undo:?} have an area");
        assert!(offer[1] + offer[3] <= undo[1], "{offer:?} is over {undo:?}");
        assert!(undo[1] + undo[3] <= rect("layouts-cycle")[1], "{undo:?} is over the cycle");
        assert!(window.text("layouts-swap-offer", "text").contains("Music needs more room."));
        assert!(window.text("layouts-swap-undo", "text").contains("swapped places"));
        for (name, label) in [
            ("layouts-swap-offer-action", "ui-swap-offer-apply"),
            ("layouts-swap-offer-dismiss", "ui-swap-offer-dismiss"),
            ("layouts-swap-undo-action", "ui-swap-offer-undo"),
        ] {
            assert_eq!(window.text(name, "visible"), "true", "{name}");
            assert_eq!(window.text(name, "text"), window.state.text(label), "{name}");
        }
        assert_eq!(window.sent(), [], "opening the page answers nothing");
        keep_both_schemes(window.root, "layouts-swap-offer");
        keep_both_schemes(window.root, "layouts-swap-undo");
    }

    /// Each button of the two bands gives its own answer, and only its band goes.
    fn a_button_of_a_swap_band_answers_and_only_its_band_goes() {
        for (band, button, id, answer) in [
            ("layouts-swap-offer", "action", "offer", SwapAnswer::Apply),
            ("layouts-swap-offer", "dismiss", "offer", SwapAnswer::Dismiss),
            ("layouts-swap-undo", "action", "before", SwapAnswer::Undo),
        ] {
            let window = open_with_swap_bands();
            assert!(window.root.emit(&format!("{band}-{button}"), "click"), "{band} {button}");
            support::settle();
            let change = PreferencesChange::AnswerSwap { id: id.to_owned(), answer };
            assert_eq!(window.sent(), [change], "{band} {button}");
            assert!(
                support::until(|| window.text(band, "visible") == "false"),
                "{band} {button}: the band stays after its answer"
            );
            let other = if band == "layouts-swap-offer" { "layouts-swap-undo" } else { "layouts-swap-offer" };
            assert_eq!(window.text(other, "visible"), "true", "{band} {button}: {other} stays");
        }
    }

    /// The suggested layout of a monitor is a band over the cycle, with the sentence and the
    /// two buttons the core declares.
    fn the_layout_suggestion_band_is_drawn_over_the_cycle() {
        let window = open_with_a_suggestion();
        let rect = |name: &str| {
            window
                .root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the page draws no {name}"))
        };
        let band = rect("layouts-suggestion");
        assert_eq!(window.text("layouts-suggestion", "visible"), "true");
        assert!(window.text("layouts-suggestion", "text").contains("DP-2"));
        assert!(
            band[1] + band[3] <= rect("layouts-cycle")[1],
            "the band is over the cycle: {band:?}"
        );
        for (button, label) in [
            ("action", "ui-layouts-suggestion-apply"),
            ("dismiss", "ui-layouts-suggestion-dismiss"),
        ] {
            let name = format!("layouts-suggestion-{button}");
            let [_, _, width, height] = rect(&name);
            assert!(width > 0.0 && height > 0.0, "{name} has an area");
            assert_eq!(window.text(&name, "visible"), "true", "{name}");
            let expected = if button == "dismiss" { "×".to_owned() } else { window.state.text(label) };
            assert_eq!(window.text(&name, "text"), expected, "{name}");
        }
        keep_both_schemes(window.root, "layouts-suggestion");
    }

    /// A row of "Monitors" shows the shape of its monitor as a tag beside its name, where the
    /// controls of a form start, and its width under the tag. In the narrow window the tag goes
    /// under the width, at the space the core declares.
    fn a_monitor_row_shows_its_shape_as_the_control_of_a_form() {
        let window = open_with_a_suggestion();
        assert!(window.root.set_text("preferences", "openHeight", "2000"));
        support::settle();
        let page = window.state.pages().iter().position(|shown| shown.section == SectionId::Layouts).expect("the page is open");
        let rows = window.state.rows_of(page);
        let row = rows.iter().find(|row| row.node.key("output") == Some("DP-2"));
        let row = format!("row-{}", row.expect("the list holds the monitor").position);
        let shown = |name: &str| window.text(&format!("{row}-{name}"), "text");
        assert_eq!(shown("tag"), window.state.text("ui-layouts-suggestion-class-portrait"));
        let help = shown("description");
        assert!(help.contains("340"), "no width under the tag: {help:?}");
        let rect = |name: &str| {
            window
                .root
                .item_rect(&format!("{row}-{name}"))
                .unwrap_or_else(|| panic!("the row draws no {name}"))
        };
        let (name, width, tag) = (rect("label"), rect("description"), rect("tag"));
        assert!(tag[2] > 0.0 && tag[3] > 0.0, "the tag has an area: {tag:?}");
        assert!(name[0] + name[2] <= tag[0], "{name:?} stands before {tag:?}");
        assert_eq!(tag[0], width[0], "the tag and the width start the second column");
        assert!(width[1] >= tag[1] + tag[3], "{width:?} stands under {tag:?}");
        keep_both_schemes(window.root, "layouts-monitors");

        assert!(window.root.set_text("preferences", "fixedWidth", "430"));
        support::settle();
        let (width, tag) = (rect("description"), rect("tag"));
        let gap = DrawnValues::for_design(Design::Kde).form_rows_stack.expect("KDE stacks its rows");
        let below = tag[1] - width[1] - width[3];
        assert!((below - f64::from(QtTable::REFERENCE.spacing(gap))).abs() < 1.0, "the tag stands {below} px under the text");
        assert_eq!(tag[0], width[0], "the tag starts where the text does");
    }

    /// The resize step stands in the card of the layout shown, under the sizes of the main pane,
    /// and no longer in the list under the cycle.
    fn the_resize_step_stands_in_the_card_of_the_layout_shown() {
        for (width, name) in [(1400, "wide"), (430, "narrow")] {
            let window = open_gallery(gallery_model(), width, 900, width < 600);
            let rect = |name: &str| {
                window
                    .root
                    .item_rect(name)
                    .unwrap_or_else(|| panic!("the page draws no {name}"))
            };
            let (card, step) = (rect("layouts-detail"), rect("layout-knob-layouts.resize-interval"));
            assert!(
                step[0] >= card[0]
                    && step[1] >= card[1]
                    && step[0] + step[2] <= card[0] + card[2]
                    && step[1] + step[3] <= card[1] + card[3],
                "{name}: {step:?} stands in {card:?}"
            );
            let marks = rect("layout-main-pane-steps");
            assert!(marks[1] + marks[3] <= step[1], "{name}: {step:?} is under {marks:?}");
            let slider = rect("layout-knob-session.main-pane-ratio-slider");
            assert!(slider[1] + slider[3] <= marks[1], "{name}: {marks:?} is under {slider:?}");
            let numbers = MAIN_PANE_SIZES.map(|size| rect(&format!("layout-main-pane-step-{size}")));
            for pair in numbers.windows(2) {
                assert!(pair[0][0] + pair[0][2] <= pair[1][0], "{name}: {pair:?} stand apart");
                assert_eq!(pair[0][1], pair[1][1], "{name}: the numbers stand in one line");
            }
            assert!(
                numbers[0][0] >= card[0] && numbers[4][0] + numbers[4][2] <= card[0] + card[2],
                "{name}: {numbers:?} stand in {card:?}"
            );
            assert!(rect("layout-detail-actions")[1] >= step[1] + step[3], "{name}: the actions close the card");
            keep_both_schemes(window.root, &format!("layouts-step-{name}"));
        }
    }

    /// Each button of the band answers for the monitor of the suggestion, and the band goes.
    fn a_button_of_the_layout_suggestion_band_answers_and_the_band_goes() {
        let output = || "DP-2".to_owned();
        for (button, change) in [
            ("action", PreferencesChange::ApplyLayoutSuggestion { output: output() }),
            ("dismiss", PreferencesChange::DismissLayoutSuggestion { output: output() }),
        ] {
            let window = open_with_a_suggestion();
            assert!(
                window.root.emit(&format!("layouts-suggestion-{button}"), "click"),
                "{button} takes a click"
            );
            support::settle();
            assert_eq!(window.sent(), [change], "{button}");
            assert!(
                support::until(|| window.text("layouts-suggestion", "visible") == "false"),
                "{button}: the band stays after its answer"
            );
        }
    }

    /// A custom layout that fails is a failure band over the cycle, with the script, the reason
    /// and the button that opens the folder of the scripts.
    fn a_custom_layout_that_fails_is_said_over_the_cycle() {
        let window = OpenWindow::builder()
            .edit(|model| {
                model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS].into_iter().collect();
                model.layouts.custom_layouts = vec![CustomLayoutRow {
                    id: "broken".to_owned(),
                    name: "broken.js".to_owned(),
                    status: CustomLayoutStatus::Fails("SyntaxError".to_owned()),
                }];
            })
            .open();
        window.show(SectionId::Layouts);
        let rect = |name: &str| {
            window
                .root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the page draws no {name}"))
        };
        let band = rect("layouts-failure");
        assert_eq!(window.text("layouts-failure", "visible"), "true");
        let title = window.state.text("ui-layouts-custom-error-title");
        assert_eq!(window.text("layouts-failure", "text"), format!("{title}\nbroken.js: SyntaxError"));
        for (line, text, weight) in [(0, title.as_str(), "600"), (1, "broken.js: SyntaxError", "400")] {
            let line = format!("layouts-failure-line-{line}");
            assert_eq!(window.text(&line, "text"), text);
            assert_eq!(window.text(&line, "font.weight"), weight, "{line}");
        }
        assert_eq!(
            window.text("layouts-failure-line-1", "color"),
            window.text("layouts-failure-line-0", "color"),
            "the reason reads on the tint of a failure"
        );
        assert!(
            window.number("layouts-failure-line-1", "font.pointSize")
                < window.number("layouts-failure-line-0", "font.pointSize"),
            "the reason is smaller than the title"
        );
        assert_eq!(window.text("layouts-suggestion", "visible"), "false");
        assert!(
            band[1] + band[3] <= rect("layouts-cycle")[1],
            "the band is over the cycle: {band:?}"
        );
        assert_eq!(
            window.text("layouts-failure-action", "text"),
            window.state.text("ui-button-open-custom-layouts-folder")
        );
        keep_both_schemes(window.root, "layouts-failure");
        assert!(window.root.emit("layouts-failure-action", "click"));
        support::settle();
        assert_eq!(window.sent(), [PreferencesChange::OpenCustomLayoutsFolder]);
    }

    /// A failing custom layout script shows its error in the wrapping label and the failure tag
    /// after it, in ink over a tint; a valid script draws the brand tag alone.
    fn a_failing_custom_layout_shows_its_error_and_its_tag_and_valid_shows_the_tag_alone() {
        let error = "SyntaxError: unexpected token near layout export";
        let window = OpenWindow::builder()
            .edit(|model| {
                model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                    .into_iter()
                    .collect();
                model.layouts.custom_layouts = vec![
                    CustomLayoutRow {
                        id: "broken".to_owned(),
                        name: "broken.js".to_owned(),
                        status: CustomLayoutStatus::Fails(error.to_owned()),
                    },
                    CustomLayoutRow {
                        id: "valid".to_owned(),
                        name: "valid.js".to_owned(),
                        status: CustomLayoutStatus::Loads,
                    },
                ];
            })
            .open();
        window.show(SectionId::Layouts);

        assert_eq!(window.text("layouts-custom-script-broken-text", "visible"), "true");
        assert_eq!(window.text("layouts-custom-script-broken-text", "text"), error);
        assert_eq!(
            window.text("layouts-custom-script-broken-text", "wrapMode"),
            "WrapAtWordBoundaryOrAnywhere"
        );
        let tag = "layouts-custom-script-broken-tag";
        assert_eq!(window.text(tag, "visible"), "true");
        assert_eq!(window.text(tag, "text"), window.state.text("ui-layouts-custom-status-error"));
        // `#aarrggbb`: 16 % of 255 is 0x29.
        let fill = window.text(tag, "color");
        assert!(fill.starts_with("#29") && fill.len() == 9, "the fill is a tint: {fill}");

        let valid = window.state.text("ui-layouts-custom-status-valid");
        assert_eq!(window.text("layouts-custom-script-valid-text", "visible"), "false");
        assert_eq!(window.text("layouts-custom-script-valid-tag", "visible"), "true");
        assert_eq!(window.text("layouts-custom-script-valid-tag", "text"), valid);
    }

    /// The footer of the card draws its Move menu and its remove button apart, the button with
    /// its icon before its text.
    fn the_buttons_of_the_card_footer_do_not_draw_over_each_other() {
        let window = open_gallery(gallery_model(), 1400, 900, false);
        let span = |name: &str| {
            let x = window.number(name, "x");
            (x, x + window.number(name, "width"))
        };
        let (moving, remove) = (span("layout-move"), span("layout-remove"));
        assert!(moving.1 <= remove.0, "buttons intersect: {moving:?} {remove:?}");
        let name = "layout-remove";
        assert_eq!(
            window.text(name, "text"),
            "",
            "{name}: the style would paint its own text under the label"
        );
        let icon_end =
            window.number(&format!("{name}-icon"), "x") + window.number(&format!("{name}-icon"), "width");
        let label = window.number(&format!("{name}-label"), "x");
        assert!(icon_end <= label + 0.5, "{name}: icon ends at {icon_end}, text starts at {label}");
    }

    /// The stepper reads "− n +" and the slider shows its value with its unit.
    fn the_detail_stepper_and_slider_show_their_values() {
        let window = open_gallery(gallery_model(), 1400, 900, false);
        let count = "layout-knob-session.main-pane-count";
        assert_eq!(window.text(count, "value"), "2");
        assert_eq!(window.text(&format!("{count}-minus"), "text"), "\u{2212}");
        assert_eq!(window.text(&format!("{count}-plus"), "text"), "+");
        let unit = "layout-knob-session.main-pane-ratio-unit";
        assert_eq!(window.text(unit, "visible"), "true");
        assert!(window.text(unit, "text").starts_with("70"), "{}", window.text(unit, "text"));
    }

    /// The slider of the size shows a value between its steps as it is, a key goes to the next step
    /// and a click on a number to that number.
    fn the_slider_of_the_size_goes_from_step_to_step_and_the_reorder_hint_shows() {
        let mut model = gallery_model();
        model.main_pane_ratio_percent = 57;
        let window = open_gallery(model, 1400, 900, false);
        // `Qt::Key`.
        const KEY_HOME: i32 = 0x0100_0010;
        const KEY_END: i32 = 0x0100_0011;
        const KEY_LEFT: i32 = 0x0100_0012;
        const KEY_RIGHT: i32 = 0x0100_0014;
        let slider = "layout-knob-session.main-pane-ratio-slider";
        let shown = || window.text("layout-knob-session.main-pane-ratio-unit", "text");
        assert!(shown().starts_with("57"), "{}", shown());
        assert_eq!(window.text(slider, "value"), "57");

        assert!(window.root.emit(slider, "forceActiveFocus"));
        for (key, size) in [
            (KEY_RIGHT, 60),
            (KEY_LEFT, 50),
            (KEY_RIGHT, 60),
            (KEY_RIGHT, 70),
            (KEY_RIGHT, 70),
            (KEY_HOME, 30),
            (KEY_LEFT, 30),
            (KEY_END, 70),
        ] {
            assert!(window.root.press_key(slider, key, 0, ""), "key {key:#x}, target {size}");
            support::settle();
            assert_eq!(window.held.borrow().main_pane_ratio_percent, size);
            assert!(shown().starts_with(&size.to_string()), "{}", shown());
        }
        assert!(window.root.set_text(slider, "value", "56"));
        assert!(window.root.emit(slider, "moved"));
        support::settle();
        assert_eq!(window.held.borrow().main_pane_ratio_percent, 60);
        let hint = window
            .root
            .accessible_name("layouts-reorder-hint")
            .expect("the reorder hint has an accessible name");
        assert!(!hint.is_empty() && !hint.starts_with("ui-"), "{hint:?}");
    }
    fn a_saved_main_pane_size_that_is_no_step_is_kept_and_spoken() {
        for kept in tessera_ui_test_support::conformance::MAIN_PANE_KEPT_SIZES {
            let mut model = gallery_model();
            model.main_pane_ratio_percent = kept;
            let window = open_gallery(model, 1400, 900, false);
            let slider = "layout-knob-session.main-pane-ratio-slider";
            let value = window.text("layout-knob-session.main-pane-ratio-unit", "text");
            assert!(value.starts_with(&kept.to_string()), "{value}");
            assert_eq!(window.held.borrow().main_pane_ratio_percent, kept);
            assert!(window.sent().is_empty());
            let spoken = window.root.accessible_description(slider).expect("the slider has a description");
            assert!(spoken.contains(&kept.to_string()), "{spoken}");
        }
    }
    fn main_pane_arrow_keys_follow_the_shared_cases() {
        for case in tessera_ui_test_support::conformance::main_pane_arrow_cases() {
            let mut model = gallery_model();
            model.main_pane_ratio_percent = case.initial;
            let window = open_gallery(model, 1400, 900, false);
            let slider = "layout-knob-session.main-pane-ratio-slider";
            assert_eq!(window.text(slider, "value"), case.initial.to_string());
            assert!(window.root.emit(slider, "forceActiveFocus"));
            let key = if case.increase { 0x0100_0014 } else { 0x0100_0012 };
            assert!(window.root.press_key(slider, key, 0, ""));
            support::settle();
            assert_eq!(window.held.borrow().main_pane_ratio_percent, case.expected);
            let shown = window.text("layout-knob-session.main-pane-ratio-unit", "text");
            assert!(shown.starts_with(&case.expected.to_string()), "{shown}");
        }
    }

    /// Each control of the card, used through its item while the page shows monitor A: the
    /// change goes to the session for that monitor, and the item shows what the session holds.
    fn every_control_of_the_card_sends_its_change_and_shows_the_answer() {
        let card = tessera_app_test_support::control_walk::layout_card::LayoutCard::open(tessera_ui::Platform::Linux);
        let session = card.clone();
        let window = OpenWindow::builder()
            .model(card.model())
            .follow(move |model, change| *model = session.apply(change))
            .open();
        window.show(SectionId::Layouts);

        for percent in MAIN_PANE_SIZES {
            let slider = "layout-knob-session.main-pane-ratio-slider";
            assert!(window.root.set_text(slider, "value", &percent.to_string()));
            assert!(window.root.emit(slider, "moved"));
            support::settle();
            assert_eq!(window.held.borrow().main_pane_ratio_percent, percent);
            let step = format!("layout-main-pane-step-{percent}");
            let heavy = tessera_ui::toolkit::layout::Weight::Semibold.css().to_string();
            assert_eq!(window.text(&step, "weight"), heavy);
        }
        let slider = "layout-knob-session.main-pane-ratio-slider";
        assert!(window.root.set_text(slider, "value", "40"));
        assert!(window.root.emit(slider, "moved"));
        support::settle();
        assert_eq!(window.held.borrow().main_pane_ratio_percent, 40);
        assert!(window.text("layout-knob-session.main-pane-ratio-unit", "text").starts_with("40"));

        let count = "layout-knob-session.main-pane-count";
        assert!(window.root.set_text(count, "value", "3"));
        assert!(window.root.emit(count, "valueModified"));
        support::settle();
        assert_eq!(window.held.borrow().main_pane_count, 3);
        assert_eq!(window.text(count, "value"), "3");

        let before = card.saved();
        let image = "layout-detail-preview";
        assert!(window.root.set_text(image, "reducedMotion", "true"));
        assert!(support::until(|| window.text(image, "ready") == "true"));
        let width = window.number(image, "width").round() as u32;
        let height = window.number(image, "height").round() as u32;
        let picture = window.root.item_rgba(image, width, height).expect("the picture paints");
        assert!(window.root.set_text("layout-sample-value", "value", "2"));
        assert!(window.root.emit("layout-sample-value", "valueModified"));
        support::settle();
        assert_eq!(window.text("layout-sample-value", "value"), "2");
        assert!(support::until(|| window.root.item_rgba(image, width, height).is_some_and(|pixels| pixels != picture)), "the picture reflects the sample count");

        assert_eq!(card.saved(), before);
        let step = "layout-knob-layouts.resize-interval";
        assert!(window.root.set_text(step, "value", "12"), "the resize step is drawn as {step}");
        assert!(window.root.emit(step, "valueModified"));
        support::settle();
        assert_eq!(window.held.borrow().layouts.window_resize_step, 12.0);
        assert_eq!(window.text(step, "value"), "12");
        let typed = format!("{step}-field-text");
        assert!(window.root.set_text(&typed, "text", "15"));
        assert!(window.root.emit(&typed, "editingFinished"));
        support::settle();
        assert_eq!(window.held.borrow().layouts.window_resize_step, 15.0, "a typed step");

        assert_eq!(window.text(step, "value"), "15");
        assert!(window.root.emit_int("layout-move", "activated", 0));
        support::settle();
        assert_eq!(window.held.borrow().layouts.active_cycle, [LayoutId::Tall, LayoutId::Wide, LayoutId::Column]);
        assert!(support::until(|| window.number("layout-card-tall", "y") < window.number("layout-card-wide", "y")));
        window.click("layout-remove", "take the layout out of the cycle");
        assert_eq!(window.held.borrow().layouts.active_cycle, [LayoutId::Wide, LayoutId::Column]);
        assert_eq!(window.text("layout-move", "count"), "2");

        // The next card is not in use: its main pane is not offered until it is.
        assert_eq!(window.text(slider, "enabled"), "false");
        window.click("layout-use", "use the layout shown");
        assert_eq!(window.held.borrow().selected_layout, LayoutId::Wide);
        assert_eq!(window.text(slider, "enabled"), "true");
    }

    /// A step button of the number of main windows counts a typed number that is not confirmed:
    /// the core decides the number it steps from. A number out of range and an empty box are
    /// refused with their reason, and the box shows the number in use again.
    fn a_step_button_of_the_count_steps_from_a_typed_number() {
        let card = tessera_app_test_support::control_walk::layout_card::LayoutCard::open(tessera_ui::Platform::Linux);
        let session = card.clone();
        let window = OpenWindow::builder()
            .model(card.model())
            .follow(move |model, change| *model = session.apply(change))
            .open();
        window.show(SectionId::Layouts);
        let count = "layout-knob-session.main-pane-count";
        let field = format!("{count}-field-text");
        let held = || window.held.borrow().main_pane_count;
        let press = |part: &str| {
            assert!(window.root.click_item(&format!("{count}-{part}")), "{part}");
            support::settle();
        };
        let refused = || window.text("layout-knob-session.main-pane-count-error", "visible") == "true";
        assert!(window.root.set_text(count, "value", "2"));
        assert!(window.root.emit(count, "valueModified"));
        support::settle();
        assert_eq!(held(), 2);
        assert!(!refused());

        assert!(window.root.set_text(&field, "text", "3"));
        assert!(window.root.press_key(count, 0x0100_0015, 0, ""), "Down");
        support::settle();
        assert_eq!(held(), 2, "the Down key steps from the typed 3");

        assert!(window.root.set_text(&field, "text", "3"));
        press("minus");
        assert_eq!(held(), 2, "minus steps from the typed 3");
        assert_eq!(window.text(count, "value"), "2");

        assert!(window.root.set_text(&field, "text", "1"));
        press("plus");
        assert_eq!(held(), 2, "plus steps from the typed 1");
        assert_eq!(window.text(count, "value"), "2");

        assert!(window.root.set_text(&field, "text", "99"));
        press("plus");
        assert_eq!(held(), 2, "a number out of range is refused");
        assert!(refused(), "the reason of the number out of range");
        assert_eq!(window.text(&field, "text"), "2", "the box shows the number in use again");

        assert!(window.root.set_text(&field, "text", "1"));
        press("plus");
        assert!(!refused(), "a step the core takes clears the reason");

        assert!(window.root.set_text(&field, "text", ""));
        press("minus");
        assert_eq!(held(), 2, "an empty box is refused");
        assert!(refused(), "the reason of the empty box");
        assert_eq!(window.text(&field, "text"), "2", "the box shows the number in use again");
    }

    /// The card of the reader's own layouts draws the JS Studio row: its tabs, the command of
    /// the tab chosen and the button that copies it; pressing a tab shows its command.
    fn the_custom_layouts_card_draws_the_js_studio_row() {
        let mut model = gallery_model();
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS].into_iter().collect();
        let window = open_gallery(model, 1400, 900, false);
        assert_eq!(window.text("layouts-cli", "visible"), "true");
        assert_eq!(window.text("layouts-cli-tab-new", "checked"), "true");
        assert_eq!(window.text("layouts-cli-tab-check", "checked"), "false");
        assert_eq!(window.text("layouts-cli-tab-watch", "checked"), "false");
        assert_eq!(
            window.text("layouts-cli-command", "text"),
            "tessera layout new my-layout"
        );
        assert_eq!(window.text("layouts-cli-copy", "visible"), "true");
        let copy = window.text("layouts-cli-copy", "text");
        assert!(!copy.is_empty() && !copy.starts_with("ui-"), "{copy:?}");
        assert!(window.root.emit("layouts-cli-tab-check", "clicked"));
        support::settle();
        assert_eq!(window.text("layouts-cli-tab-check", "checked"), "true");
        assert_eq!(
            window.text("layouts-cli-command", "text"),
            "tessera layout check my-layout.js"
        );
        // A press on the tab that is shown leaves its mark.
        assert!(window.root.emit("layouts-cli-tab-check", "toggle"));
        assert!(window.root.emit("layouts-cli-tab-check", "clicked"));
        support::settle();
        assert_eq!(window.text("layouts-cli-tab-check", "checked"), "true");
    }

    /// Moving the layout the card shows says the place it took, in words a reader hears.
    fn moving_the_layout_the_card_shows_announces_its_new_position() {
        let window = open_gallery(gallery_model(), 1400, 900, false);
        let ids = catalog(&window);
        // The card shows the default (the second layout): its Move menu offers the start first.
        assert_eq!(window.text("layout-move", "count"), "2");
        assert_eq!(
            window.text("layout-moved", "visible"),
            "false",
            "nothing was said yet"
        );

        assert!(window.root.emit_int("layout-move", "activated", 0));
        support::settle();

        assert_eq!(
            window.text("layout-moved", "visible"),
            "true",
            "the move was said"
        );
        let said = window.text("layout-moved", "text");
        assert!(!said.is_empty() && !said.starts_with("ui-"), "{said:?}");
        assert_eq!(
            window.held.borrow().layouts.active_cycle,
            vec![ids[1], ids[0]],
            "the session took the move"
        );
    }

    /// The rows of the list stand in the order of the cycle: the first layout's row first, the
    /// next under it.
    fn the_rows_of_the_list_stand_in_the_order_of_the_cycle() {
        let mut model = gallery_model();
        let ids: Vec<_> = model.layouts.available().iter().map(|e| e.id).collect();
        model.layouts.active_cycle = vec![ids[2], ids[0], ids[1]];
        let window = open_gallery(model, 430, 780, true);
        assert_eq!(window.number("gallery-probe-window", "width"), 430.0);
        assert_eq!(window.number("gallery-probe-window", "height"), 780.0);
        assert_eq!(window.text("layouts-panel", "compact"), "true");
        let gallery_height = window.number("layouts-gallery", "height");
        assert!(gallery_height > 0.0, "the cycle list has no viewport");
        assert!(window.number("layouts-panel", "availableHeight") > 0.0);
        let rows = [ids[2], ids[0], ids[1]];
        let placed = |window: &OpenWindow| -> Vec<f64> {
            rows.iter()
                .map(|id| window.number(&format!("layout-card-{}", id.key()), "y"))
                .collect()
        };
        assert!(
            support::until(|| {
                let places = placed(&window);
                places.windows(2).all(|pair| pair[0] < pair[1]) && places[2] > 0.0
            }),
            "the rows follow the order of the cycle: {:?}",
            placed(&window)
        );
        // The list scrolls once it reaches its cap: the first row is whole inside the viewport,
        // the others are reached by scrolling.
        let first = format!("layout-card-{}", rows[0].key());
        let bottom = window.number(&first, "y") + window.number(&first, "height");
        assert!(
            bottom <= gallery_height,
            "{first} is clipped by the {gallery_height}px cycle viewport (bottom={bottom})"
        );
    }

    /// Beside each other the hint stands over the card and both cards start on one line; in the
    /// compact window the hint stands between the list and the card.
    fn the_reorder_hint_stands_over_the_card() {
        crate::qml_diagnostics::without_qml_diagnostics(&[("Keycap.qml:", "TypeError:")], || {
            for (width, compact) in [(1400, false), (430, true)] {
                let window = open_gallery(gallery_model(), width, 900, compact);
                let rect = |name: &str| {
                    window
                        .root
                        .item_rect(name)
                        .unwrap_or_else(|| panic!("the page draws no {name}"))
                };
                let foot = |[_, y, _, height]: [f64; 4]| y + height;
                let [title, list, hint, card] = [
                    "layouts-cycle-title",
                    "layouts-gallery",
                    "layouts-reorder-hint",
                    "layouts-detail",
                ]
                .map(rect);
                let places = format!("{width}: {title:?} {list:?} {hint:?} {card:?}");
                assert!(foot(title) <= list[1] && foot(hint) <= card[1], "{places}");
                if compact {
                    assert!(foot(list) <= hint[1], "{places}");
                } else {
                    assert!((hint[0] - card[0]).abs() < 1.0, "{places}");
                    assert!((list[1] - card[1]).abs() < 1.0, "{places}");
                }
            }
        });
    }

    /// The title of "Where to use" is drawn over its rows, whole.
    fn the_title_of_where_to_use_is_drawn() {
        let window = OpenWindow::open();
        window.show(SectionId::Layouts);
        let title = "layouts-where-heading-title";
        let whole = || window.number(title, "width") >= window.number(title, "implicitWidth");
        support::until(whole);
        support::settle();
        assert!(whole(), "the title is {} px wide", window.number(title, "width"));
    }

    /// A cycle edit the session refuses is said by the line under the cycle, in words, and the
    /// cycle the session keeps is the one the rows draw.
    fn a_refused_cycle_edit_is_said_under_the_cycle() {
        let window = OpenWindow::builder()
            .model(gallery_model())
            .judge(|_, _| Err(ChangeFailure::Rejected("no move today".to_owned())))
            .open_at(GALLERY_URL);
        let ids = catalog(&window);
        assert_eq!(window.text("layout-move", "count"), "2");

        assert!(window.root.emit_int("layout-move", "activated", 0));
        support::settle();

        assert_eq!(
            window.text("layouts-gallery-error", "visible"),
            "true",
            "the refusal is said under the cycle"
        );
        let said = window.text("layouts-gallery-error", "text");
        assert!(!said.is_empty() && !said.starts_with("ui-"), "{said:?}");
        assert_eq!(
            window.held.borrow().layouts.active_cycle,
            vec![ids[0], ids[1]],
            "the refused move did not reorder the session's cycle"
        );
    }

    /// Pressing "Add to the cycle" opens the sheet the state asks for: the host sees the
    /// request and the sheet shows the layouts outside the cycle.
    fn pressing_add_opens_the_sheet_of_the_layouts_outside_the_cycle() {
        let window = open_gallery(gallery_model(), 1400, 900, false);
        assert_eq!(
            window.text("layouts-sheet", "visible"),
            "false",
            "no sheet yet"
        );

        assert!(window.root.emit("layouts-add", "clicked"));
        support::settle();

        assert_eq!(
            window.text("layouts-sheet", "visible"),
            "true",
            "the sheet opened"
        );
    }

    /// A cycle edit the session could not write floats a failure notice over the window,
    /// through the window controller, and says nothing under the cycle.
    fn a_move_the_session_could_not_write_floats_a_failure_toast() {
        let open = OpenWindow::builder()
            .model(gallery_model())
            .judge(|_, _| {
                Err(ChangeFailure::NotSaved {
                    message: "disk full".to_owned(),
                    detail: String::new(),
                })
            })
            .open();
        open.show(SectionId::Layouts);
        assert_eq!(open.text("toast", "visible"), "false", "nothing failed yet");

        assert!(
            open.root.emit_int("layout-move", "activated", 0),
            "the card's Move menu moves its layout to the start"
        );

        assert!(
            support::until(|| open.text("toast", "visible") == "true"),
            "the failure never floated"
        );
        assert_eq!(open.text("toast", "error"), "true");
        // The core words the notice from the catalog; the session's own message is only kept
        // for the retry and the diagnostics.
        let words = open.app().localizer();
        assert_eq!(
            open.text("toast-message", "text"),
            PreferencesChange::SetLayoutCycle(Vec::new())
                .not_saved_toast_id()
                .text(&words)
        );
        assert_eq!(
            open.text("layouts-gallery-error", "visible"),
            "false",
            "a write failure is the window's to say, not the line under the cycle"
        );
    }

    /// A live language change keeps the layout the card shows and words the page anew.
    fn a_language_change_keeps_the_card_shown_and_words_the_page_anew() {
        let window = open_gallery(gallery_model(), 1400, 900, false);
        let ids = catalog(&window);
        let first = format!("layout-card-{}", ids[0].key());
        window.click(&first, "the cycle lists its first layout");
        assert_eq!(window.text(&first, "checked"), "true");
        let english = window
            .root
            .accessible_name("layouts-reorder-hint")
            .expect("the reorder hint has an accessible name");

        bridge::app()
            .expect("the window has its controller")
            .post(WindowInput::LanguageChanged(Rc::new(Localizer::with_locale("de"))));

        assert!(
            support::until(|| {
                window
                    .root
                    .accessible_name("layouts-reorder-hint")
                    .is_some_and(|hint| !hint.is_empty() && hint != english)
            }),
            "the page kept its old words"
        );
        assert_eq!(
            window.text(&first, "checked"),
            "true",
            "the language change reset the card shown"
        );
    }
    /// Tabbing from the selected page tab reaches a row of the cycle, whose name a screen
    /// reader says, and Space shows its layout (backlog 10.6).
    fn tabbing_from_the_selected_page_tab_reaches_a_cycle_row() {
        let probe = QmlProbe::write_file(
            "LayoutsKeyboard.qml",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/qml/LayoutsKeyboard.qml"
            )),
        );
        let model = gallery_model();
        let ids: Vec<_> = model.layouts.available().iter().map(|e| e.id).collect();
        let first = format!("layout-card-{}", ids[0].key());
        let window = OpenWindow::builder()
            .model(model)
            .follow(|model, change| match change {
                PreferencesChange::SetLayoutCycle(cycle) => {
                    model.layouts.active_cycle.clone_from(cycle);
                }
                PreferencesChange::SelectLayout(layout) => model.selected_layout = *layout,
                PreferencesChange::SetMainPaneCount(count) => model.main_pane_count = *count,
                PreferencesChange::SetMainPaneRatio(ratio) => model.main_pane_ratio_percent = *ratio,
                _ => {}
            })
            .open_at(&probe.url);
        assert!(
            window.root.invoke("focusTab"),
            "the page tab takes the fingers"
        );
        assert_eq!(window.text("wrapper", "focused"), "page-tab");
        window.root.invoke_text("tabTo", &first, 0);
        assert_eq!(
            window.text("wrapper", "focused"),
            first,
            "Tab never reached the cycle row: {}",
            window.text("wrapper", "trace")
        );
        assert!(
            !window.text("wrapper", "focusedName").is_empty(),
            "the row says no name for a screen reader"
        );
        for increased_contrast in [false, true] {
            assert!(window.root.set_text(
                "layouts-panel", "moreContrast", &increased_contrast.to_string()
            ));
            assert!(support::until(|| {
                window.number("wrapper", "cycleRingWidth") == focus_ring::width(increased_contrast)
            }), "cycle row ring width with increased contrast = {increased_contrast}");
        }
        assert_eq!(window.text("wrapper", "cycleRingHasFocusColor"), "true");
        assert!(window.root.invoke("keySpace"));
        let focused_after_space = window.text("wrapper", "focused");
        assert!(
            support::until(|| window.text(&first, "checked") == "true"),
            "Space on the row showed no layout: after-space={} end-focused={} checked={} spoken={} said-visible={} trace={}",
            focused_after_space,
            window.text("wrapper", "focused"),
            window.text(&first, "checked"),
            window.text("layouts-panel", "spoken"),
            window.text("layout-moved", "visible"),
            window.text("wrapper", "trace"),
        );
    }

    /// Qt drops the picture that is shown before it has loaded the next one, unless the page
    /// tells it to keep it: without that, the picture is gone for a moment at every change.
    fn the_big_picture_stays_while_the_next_one_loads() {
        use tessera_ui::preferences::SAMPLE_WINDOWS_DEFAULT;
        use tessera_ui::preferences::pages::previews::{layout_spacing_of, sample_preview, spacing_of};
        use tessera_ui::preview::artwork::{PREPARED_BYTES_LIMIT, PictureBudget};
        use tessera_ui::toolkit::id::{NodeId, Surface};

        let window = OpenWindow::open();
        assert!(window.root.set_text("preferences", "minHeight", "780"));
        assert!(window.root.set_text("preferences", "fixedWidth", "1120"));
        window.show(SectionId::Layouts);
        let image = "layout-detail-preview";
        assert!(window.root.set_text(image, "reducedMotion", "true"));
        assert!(support::until(|| settled(window.root, image)), "the first picture settles");
        let held = window.held.borrow().clone();
        let layout = held.selected_layout;
        let sample = sample_preview(
            &NodeId::root(Surface::Preferences),
            layout.key(),
            layout,
            &window.app().drawn(),
            Some(layout_spacing_of(&held)),
            SAMPLE_WINDOWS_DEFAULT,
            Some(spacing_of(&held).layout_options()),
        );
        let sample = sample.preview.expect("the core has a picture of the layout");
        assert_paints(&window, image, &sample, window.text(image, "dark") == "true");

        // The other pictures of the page give the budget back first, and nothing repaints this one
        // once the test holds it: the reference is taken then.
        let budget = support::wait_for("the picture budget", || PictureBudget::shared().reserve(PREPARED_BYTES_LIMIT));
        let width = window.number(image, "width").round() as u32;
        let height = window.number(image, "height").round() as u32;
        let painted = || window.root.item_rgba(image, width, height);
        let before = painted().expect("the big picture paints");
        assert!(window.root.set_text("layout-sample-value", "value", "2"));
        assert!(window.root.emit("layout-sample-value", "valueModified"));
        support::settle();
        assert_eq!(painted().as_ref(), Some(&before), "the old image remains visible while preparation waits");
        drop(budget);
        assert!(support::until(|| painted().is_some_and(|p| p != before)), "the replacement image paints");
    }

    /// The frame that paints a page holds the pictures that are ready, although the event loop
    /// has not handed them over yet.
    fn a_ready_picture_is_in_the_next_frame_without_a_turn_of_the_event_loop() {
        use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};
        let gate = |job: Box<dyn FnOnce() + Send>| {
            assert!(PictureQueue::shared().submit(PictureCancellation::default(), job, |_| {}).is_ok());
        };
        // Hold the only picture worker: no picture can be ready while the page is built.
        let (release, released) = std::sync::mpsc::channel::<()>();
        gate(Box::new(move || released.recv().expect("release the worker")));
        let window = OpenWindow::builder().locale("en").open();
        window.show(SectionId::Layouts);
        let image = "layout-detail-preview";
        assert_eq!(window.text(image, "ready"), "false");
        let shot = std::env::temp_dir().join(format!("first-frame-{}.png", std::process::id()));
        release.send(()).expect("the worker waits");
        // A job behind the pictures: it runs once each of them is prepared and posted.
        let (done, finished) = std::sync::mpsc::channel();
        gate(Box::new(move || done.send(()).expect("the test waits")));
        finished
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the pictures are prepared");
        assert_eq!(window.root.text_of(image, "ready").as_deref(), Some("false"));
        // Grabbing the window draws one frame and turns no event loop.
        assert!(window.root.grab_png(&shot), "the frame is drawn");
        let _ = std::fs::remove_file(&shot);
        assert_eq!(window.root.text_of(image, "ready").as_deref(), Some("true"));
    }
}
