// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page (`qml/LayoutGalleryPanel.qml`) drawn from the tree `tessera-ui` declares for
//! it (`pages::layouts`): the numbered cycle list beside the card of the layout shown, its
//! controls and its actions. The order, the rules and the texts are the core's own and are
//! tested there (`tests/pages_layouts.rs`, `tests/pages_layouts_state.rs`).

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, art_keys, assert_paints, paints};
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::pages::previews::{
    layout_spacing_of, sample_preview, spacing_of, thumbnail_preview,
};
use tessera_ui::preferences::{
    ArrangementChoice, PreferencesChange, PreferencesModel, SAMPLE_WINDOWS_DEFAULT,
};
use tessera_ui::toolkit::id::{NodeId, Surface};

use super::common::{GALLERY_URL, apply_layouts_change, gallery_model, open_panel};

/// The gallery panel alone in a window of `width` px (`compact` says so, as the Preferences
/// window does), its texts in `locale`, over `gallery_model`. The probe file lives as long as
/// the window is used.
fn gallery_at(width: u32, compact: bool, locale: &'static str) -> (QmlProbe, OpenWindow) {
    gallery_with(gallery_model(), width, compact, locale)
}

/// [`gallery_at`] over `model`.
fn gallery_with(
    model: PreferencesModel,
    width: u32,
    compact: bool,
    locale: &'static str,
) -> (QmlProbe, OpenWindow) {
    let probe = QmlProbe::write_file(
        "GalleryProbe.qml",
        &format!(
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {{\n width: {width}\n height: 900\n visible: true\n \
             property bool compact: {compact}\n \
             LayoutGalleryPanel {{ id: shown; objectName: \"gallery-panel\"; anchors.fill: parent }}\n \
             PanelLayout {{ panel: shown; compact: {compact} }}\n}}\n"
        ),
    );
    let open = OpenWindow::builder()
        .locale(locale)
        .model(model)
        .follow(apply_layouts_change)
        .open_at(&probe.url);
    (probe, open)
}

fn ids(model: &PreferencesModel) -> Vec<LayoutId> {
    model.layouts.available().iter().map(|e| e.id).collect()
}

/// The number the property `property` of `object` holds.
fn number(panel: &impl Probe, object: &str, property: &str) -> f64 {
    panel
        .text(object, property)
        .parse()
        .unwrap_or_else(|_| panic!("{object}.{property} is not a number"))
}

/// Whether the window holds an item named `object`.
fn exists(open: &OpenWindow, object: &str) -> bool {
    open.root.type_of(object).is_some()
}

/// The "Main pane size" label reads on one line at the default, 960 and 800 px widths, in the
/// short and the long locale: the slider's label never wraps onto its value beside it or the
/// slider under it. (`x11::capped_window` draws the 1120 px Preferences window; this pins the
/// label to one line at every width the offscreen gallery can measure.)
fn main_size_label(locale: &'static str, width: u32) {
    let paned = LayoutId::ALL
        .iter()
        .copied()
        .find(|id| id.is_paned())
        .unwrap();
    let mut model = gallery_model();
    model.selected_layout = paned;
    let (_probe, open) = gallery_with(model, width, false, locale);
    support::settle();
    let lines = open.text("layout-knob-session.main-pane-ratio-label", "lineCount");
    assert_eq!(
        lines, "1",
        "the Main pane size label wraps to {lines} lines in {locale} at {width} px"
    );
}

crate::support::qt_tests! {
    fn gallery_artwork_updates_when_contrast_changes() {
        // A picture is prepared only in a window.
        let (_probe, open) = gallery_at(1120, false, "en");
        let (panel, image) = ("gallery-panel", "layout-detail-preview");
        assert!(open.root.set_text(image, "reducedMotion", "true"));
        assert!(open.root.set_text(panel, "moreContrast", "false"));
        assert!(support::until(|| open.text(image, "ready") == "true"));
        let width = number(&open, image, "width").round() as u32;
        let height = number(&open, image, "height").round() as u32;
        let normal = open.root.item_rgba(image, width, height).unwrap();
        assert!(open.root.set_text(panel, "moreContrast", "true"));
        assert!(support::until(|| open.root.item_rgba(image, width, height).is_some_and(|pixels| pixels != normal)));
    }

    fn the_gallery_detail_replays_at_the_loop_boundary() {
        // A picture is prepared only in a window.
        let (_probe, open) = gallery_at(1120, false, "en");
        let picture = "layout-detail-preview";
        assert!(open.root.set_text(picture, "reducedMotion", "false"));
        assert!(support::until(|| open.text(picture, "ready") == "true"));
        let width = number(&open, picture, "width").round() as u32;
        let height = number(&open, picture, "height").round() as u32;
        let first = open.root.item_rgba(picture, width, height).unwrap();
        assert!(support::until(|| open.root.item_rgba(picture, width, height).is_some_and(|frame| frame != first)));
    }

    /// One card for each layout of the cycle, with its number, its name and its picture; the
    /// layouts outside the cycle have none.
    fn the_gallery_draws_one_card_for_each_layout_of_the_cycle_in_its_order() {
        let mut model = gallery_model();
        let all = ids(&model);
        model.layouts.active_cycle = vec![all[2], all[0], all[1]];
        // A picture is painted only in a window.
        let (_probe, panel) = gallery_with(model, 1120, false, "en");
        let gallery = panel.state.layouts();
        for id in [all[2], all[0], all[1]].iter() {
            let key = id.key();
            let card = format!("layout-card-{key}");
            assert!(exists(&panel, &card), "{key} is in the cycle");
            assert!(
                !exists(&panel, &format!("layout-ordinal-{key}")),
                "{key}: the row shows no position number"
            );
            assert!(
                exists(&panel, &format!("layout-grip-{key}")),
                "{key}: the row has a drag grip"
            );
            let grip = panel.painted_symbol(&format!("layout-grip-{key}"));
            let data = serde_json::from_str(&panel.text("layouts-controller", "data"))
                .expect("the page data");
            assert!(
                art_keys(&data, "symbol", "grip").contains(&grip),
                "{key}: Qt draws the grip's symbol"
            );
            let name = panel.text(&format!("layout-name-{key}"), "text");
            let entry = gallery.entries().iter().find(|e| e.id == *id).unwrap();
            assert_eq!(name, entry.name);
            assert!(!name.starts_with("ui-layout-"), "{name} is a catalog id");
            let picture = format!("layout-preview-{key}");
            assert!(panel.root.set_text(&picture, "reducedMotion", "true"), "{key}");
            let drawn = panel.app().drawn();
            let frame = thumbnail_preview(
                &NodeId::root(Surface::Preferences),
                key,
                *id,
                &drawn,
                f64::from(drawn.layouts.row_thumbnail_width),
            )
            .preview
            .expect("the core has a picture of the layout");
            assert_paints(&panel, &picture, &frame, panel.text(&picture, "dark") == "true");
        }
        for outside in all.iter().filter(|id| ![all[0], all[1], all[2]].contains(id)) {
            assert!(
                !exists(&panel, &format!("layout-card-{}", outside.key())),
                "{}: outside the cycle, no card",
                outside.key()
            );
        }
    }

    /// The panel reads the page once for each state of it. A draw it has read brings nothing, and
    /// one that only moved the focus, or a new snapshot, still reaches it.
    fn a_told_draw_brings_only_what_was_not_read_yet() {
        use tessera_ui_qt::platform::bridge::{Announcement, announce};

        fn first_anchor(node: &serde_json::Value) -> Option<String> {
            match node {
                serde_json::Value::Object(map) => map
                    .get("searchAnchor")
                    .and_then(|anchor| anchor.as_str().map(str::to_owned))
                    .or_else(|| map.values().find_map(first_anchor)),
                serde_json::Value::Array(items) => items.iter().find_map(first_anchor),
                _ => None,
            }
        }

        let (_probe, open) = gallery_at(1120, false, "en");
        support::settle();
        let text = || open.text("layouts-controller", "data");
        let page = || serde_json::from_str::<serde_json::Value>(&text()).expect("the data");
        let read = text();
        announce(Announcement::Rendered);
        support::settle();
        assert_eq!(text(), read, "a draw already read changes nothing");

        // The controller moves the focus after it drew the page.
        let anchor = first_anchor(&page()["tree"]).expect("a control the search opens");
        let before = page()["heard"]["seq"].as_u64().expect("a count");
        open.app()
            .post(tessera_ui::preferences::window_controller::WindowInput::SearchHit {
                section: tessera_ui::SectionId::Layouts,
                anchor,
            });
        assert!(
            support::until(|| page()["heard"]["seq"].as_u64() > Some(before)),
            "the panel never heard where the focus went"
        );
        assert_ne!(page()["heard"]["focus"], "", "the focus has a place");

        // The session changed its cycle elsewhere.
        let read = text();
        open.held.borrow_mut().layouts.active_cycle.reverse();
        announce(Announcement::Refresh);
        assert!(
            support::until(|| text() != read),
            "the panel never read the new snapshot"
        );
    }

    /// The cards stand in the order of the cycle: the first one first, the next beside it.
    fn the_cards_stand_in_the_order_of_the_cycle() {
        let mut model = gallery_model();
        let all = ids(&model);
        model.layouts.active_cycle = vec![all[2], all[0], all[1]];
        let (_probe, open) = gallery_with(model, 1400, false, "en");
        let at = |id: LayoutId, property: &str| {
            number(&open, &format!("layout-card-{}", id.key()), property)
        };
        let places: Vec<_> = [all[2], all[0], all[1]]
            .into_iter()
            .map(|id| (at(id, "y"), at(id, "x")))
            .collect();
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "the cards follow the order of the cycle: {places:?}"
        );
    }

    /// The Move menu and the remove button of the card shown send the whole new cycle, one
    /// change each.
    fn the_detail_card_buttons_edit_the_cycle_through_the_session() {
        use PreferencesChange::SetLayoutCycle;
        let panel = open_panel(GALLERY_URL, gallery_model());
        let all = ids(&panel.snapshot.borrow());
        // The cycle is [0, 1]; the detail card shows the selected layout (the second), which can
        // only move to the start or earlier.
        assert!(!panel.exists("layout-move-earlier"), "no Earlier button");
        assert!(!panel.exists("layout-move-later"), "no Later button");
        assert_eq!(panel.text("layout-move", "count"), "2");
        assert_eq!(panel.text("layout-remove", "enabled"), "true");
        assert!(panel.changes.borrow().is_empty(), "showing a card saves nothing");

        // Show the first layout and move it later (its first offered move).
        panel.click(&format!("layout-card-{}", all[0].key()));
        assert_eq!(panel.text("layout-move", "count"), "2");
        panel.root.emit_int("layout-move", "activated", 0);
        support::settle();
        // Take the shown layout out of the cycle.
        panel.click("layout-remove");
        assert_eq!(
            *panel.changes.borrow(),
            [
                SetLayoutCycle(vec![all[1], all[0]]),
                SetLayoutCycle(vec![all[1]]),
            ],
            "move later, take out: each sends the whole cycle"
        );
    }

    /// The last layout of the cycle cannot be removed.
    fn the_last_layout_of_the_cycle_cannot_be_removed() {
        let mut model = gallery_model();
        let all = ids(&model);
        model.layouts.active_cycle = vec![all[0]];
        model.selected_layout = all[0];
        let panel = open_panel(GALLERY_URL, model);
        assert_eq!(panel.text("layout-remove", "enabled"), "false");
    }

    /// A refresh of the window reads the session again: the layout in use that another control
    /// changed shows in the card.
    fn the_gallery_follows_the_layout_in_use_when_the_window_is_refreshed() {
        let panel = open_panel(GALLERY_URL, gallery_model());
        let all = ids(&panel.snapshot.borrow());
        // The layout in use (the second) is the one shown: it has no button to use it.
        assert!(!panel.visible("layout-use"), "the layout in use has no button");

        panel.change(|model| model.selected_layout = all[0]);
        panel.refresh();

        assert!(
            support::until(|| panel.visible("layout-use")),
            "the refreshed gallery never offered the layout that is not in use any more"
        );
    }

    /// The spacing preview belongs to Appearance; the layouts page does not repeat it.
    fn the_layouts_page_leaves_the_spacing_preview_to_appearance() {
        let panel = open_panel(GALLERY_URL, gallery_model());
        assert!(!panel.exists("spacing-preview"));
    }

    /// The card shown holds the button that puts its layout in use while it is not, and the
    /// two controls of the main pane; a click on another card shows that one.
    fn the_card_shown_holds_the_use_button_and_the_main_pane_controls() {
        let mut model = gallery_model();
        model.per_workspace_layouts = false;
        let all = ids(&model);
        let panel = open_panel(GALLERY_URL, model);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        // The layout in use (the second) is shown: no button, its controls.
        assert!(
            !panel.visible("layout-use"),
            "the layout in use has no button"
        );

        panel.click(&format!("layout-card-{}", all[0].key()));
        assert!(support::until(|| panel.visible("layout-use")));
        assert_eq!(panel.text("layout-use", "primary"), "true");
        assert_eq!(
            panel.text("layout-use", "text"),
            tessera_ui::preferences::layout_use_in_text(
                &localizer,
                &localizer.text("ui-layouts-all-areas")
            )
        );
        assert!(panel.changes.borrow().is_empty(), "showing a card saves nothing");
        panel.click("layout-use");
        assert_eq!(*panel.changes.borrow(), [PreferencesChange::SelectLayout(all[0])]);
    }

    /// The main-pane controls hold the session's values and send the one the reader sets.
    fn the_main_pane_controls_send_their_value() {
        let mut model = gallery_model();
        let paned = LayoutId::ALL.iter().copied().find(|id| id.is_paned()).unwrap();
        model.layouts.active_cycle = vec![paned];
        model.selected_layout = paned;
        let panel = open_panel(GALLERY_URL, model);
        let (count, ratio) = (
            "layout-knob-session.main-pane-count",
            "layout-knob-session.main-pane-ratio-slider",
        );
        assert_eq!(panel.text(count, "value"), "2");
        assert_eq!(panel.text(ratio, "value"), "70");
        assert!(panel.root.set_text(ratio, "value", "60"));
        assert!(panel.root.emit(ratio, "moved"));
        support::settle();
        assert_eq!(*panel.changes.borrow(), [PreferencesChange::SetMainPaneRatio(60)]);
    }

    /// The page picks each main-pane control by what its node is, so other ids change nothing.
    fn the_main_pane_controls_do_not_depend_on_their_ids() {
        let mut model = gallery_model();
        let paned = LayoutId::ALL.iter().copied().find(|id| id.uses_main_pane_ratio()).unwrap();
        model.layouts.active_cycle = vec![paned];
        model.selected_layout = paned;
        let panel = open_panel(GALLERY_URL, model);
        let data = panel
            .text("layouts-controller", "data")
            .replace("session.main-pane-count", "session.first")
            .replace("session.main-pane-ratio", "session.second");
        assert!(panel.root.set_text("layouts-controller", "data", &data));
        support::settle();
        assert!(!panel.exists("layout-knob-session.main-pane-count"));
        assert_eq!(panel.text("layout-knob-session.first", "value"), "2");
        assert_eq!(panel.text("layout-knob-session.second-slider", "value"), "70");
    }

    /// A layout with no main pane says so instead of showing the controls.
    fn a_layout_with_no_main_pane_says_so_instead_of_the_controls() {
        let mut model = gallery_model();
        let flat = LayoutId::ALL.iter().copied().find(|id| !id.is_paned()).unwrap();
        model.layouts.active_cycle = vec![flat];
        model.selected_layout = flat;
        let panel = open_panel(GALLERY_URL, model);
        assert!(panel.visible("layout-no-main-pane"));
        assert!(!panel.exists("layout-knob-session.main-pane-ratio-slider"));
    }

    /// A layout name is one line, never wrapped to a second line and never cut with an ellipsis.
    fn a_layout_name_stays_on_one_line() {
        crate::qml_diagnostics::without_window_diagnostics(&[("Keycap.qml:", "TypeError:")], || {
            let panel = open_panel(GALLERY_URL, gallery_model());
            let name = format!("layout-name-{}", ids(&panel.snapshot.borrow())[0].key());
            assert_eq!(panel.text(&name, "elide"), "ElideNone");
            assert_eq!(panel.text(&name, "lineCount"), "1");
        });
    }

    /// No layout name is cut at the narrowest width of its locale: 960 px in pt-BR, 800 px in
    /// de and ru.
    fn no_layout_name_is_cut_at_the_narrow_widths() {
        for (locale, width) in [("pt-BR", 960), ("de", 800), ("ru", 800)] {
            let (_probe, open) = gallery_at(width, false, locale);
            for id in ids(&gallery_model()) {
                let name = format!("layout-name-{}", id.key());
                if open.root.text_of(&name, "text").is_some() {
                    assert_eq!(open.text(&name, "truncated"), "false", "{locale} at {width} px: {name} is cut");
                }
            }
        }
    }

    /// In the compact window the list of the cycle stacks over the card and still shows its rows.
    fn the_stacked_list_of_the_cycle_has_the_height_of_its_rows() {
        let (_probe, open) = gallery_at(430, true, "pt-BR");
        let first = ids(&gallery_model())[0].key();
        assert!(
            open.number("layouts-gallery", "height") >= open.number(&format!("layout-card-{first}"), "height"),
            "the stacked list is collapsed"
        );
    }

    /// The Layouts page is one scroll: the cycle list beside the detail card stands in the page
    /// flow and holds every row, so the whole page (cycle and detail, where to use, on start-up,
    /// behavior) is reached in one scroll. In the compact window the core caps the list, which
    /// then scrolls inside, so the card under it stays near.
    fn the_layouts_page_scrolls_as_one() {
        for (width, compact) in [(1120u32, false), (430, true)] {
            let mut model = gallery_model();
            let all = ids(&model);
            model.layouts.active_cycle = all.clone();
            let last = format!("layout-card-{}", all.last().unwrap().key());
            let (_probe, open) = gallery_with(model, width, compact, "en");
            support::settle();
            let content = open.number("layouts-cycle-scroll", "contentHeight");
            let visible = open.number("layouts-gallery", "height");
            let bottom = open.number(&last, "y") + open.number(&last, "height");
            if compact {
                assert!((visible - 320.0).abs() <= 1.0, "{width}px: the list is {visible} px high");
                assert!(bottom <= content + 1.0, "{width}px: the last cycle row cannot be reached");
            } else {
                assert!(
                    content <= visible + 1.0,
                    "{width}px: the cycle list scrolls on its own ({content} px of rows in {visible} px)"
                );
                assert!(
                    bottom <= visible + 1.0,
                    "{width}px: the last cycle row is cut off; the page is not one scroll"
                );
            }
            // The groups stand in one scroll, cycle and detail first and behavior last.
            assert!(
                open.corner("layouts-cycle")[1] < open.corner("layouts-behavior")[1],
                "{width}px: the page does not run its groups in one scroll"
            );
        }
    }

    /// The help of the per-monitor switch says the state the switch is in.
    fn the_per_monitor_help_follows_the_switch() {
        let mut model = gallery_model();
        model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
        let panel = open_panel(GALLERY_URL, model);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let (switch, help) = (
            "layouts-switch-session.arrangement",
            "layouts-switch-session.arrangement-description",
        );
        let mut seen = Vec::new();
        for checked in [true, false] {
            assert!(panel.root.set_text(switch, "checked", &checked.to_string()));
            assert!(panel.root.emit(switch, "toggled"));
            support::settle();
            let key = if checked {
                "ui-tooltip-independent-per-output-on"
            } else {
                "ui-tooltip-independent-per-output"
            };
            assert!(
                support::until(|| panel.text(help, "text") == localizer.text(key)),
                "the help does not follow the switch (on: {checked})"
            );
            seen.push(panel.text(help, "text"));
        }
        assert_ne!(seen[0], seen[1]);
    }

    /// One persistent set of main-pane controls; the count stands on one line with its label,
    /// the slider under its label and value.
    fn the_main_pane_controls_are_one_set_with_the_count_inline_and_the_slider_below() {
        let mut model = gallery_model();
        let paned = LayoutId::ALL.iter().copied().find(|id| id.is_paned()).unwrap();
        model.layouts.active_cycle = vec![paned];
        model.selected_layout = paned;
        let (_probe, open) = gallery_with(model, 1000, false, "en");
        support::settle();
        assert!(open.root.text_of("layout-knob-main-pane-count", "visible").is_none(), "no second set");
        let l = "layout-knob-session.main-pane-count-label";
        let c = "layout-knob-session.main-pane-count";
        assert!(open.number(l, "x") < open.number(c, "x"), "{l} is not left of {c}");
        assert!(
            (open.number(l, "y") - open.number(c, "y")).abs() < open.number(c, "height"),
            "{l} and {c} are not on one line"
        );
        let label = "layout-knob-session.main-pane-ratio-label";
        let unit = "layout-knob-session.main-pane-ratio-unit";
        let slider = "layout-knob-session.main-pane-ratio-slider";
        assert!(open.number(label, "x") < open.number(unit, "x"), "the value is not right of the label");
        assert!(
            (open.number(label, "y") - open.number(unit, "y")).abs() < open.number(unit, "height"),
            "the label and the value are not on one line"
        );
        assert!(open.number(label, "y") < open.number(slider, "y"), "the slider is not under its label");
        assert!(open.text("layout-knob-session.main-pane-ratio-unit", "text").ends_with('%'));
    }

    fn main_size_label_en_1120() { main_size_label("en", 1120); }
    fn main_size_label_en_960() { main_size_label("en", 960); }
    fn main_size_label_en_800() { main_size_label("en", 800); }
    fn main_size_label_pt_br_1120() { main_size_label("pt-BR", 1120); }
    fn main_size_label_pt_br_960() { main_size_label("pt-BR", 960); }
    fn main_size_label_pt_br_800() { main_size_label("pt-BR", 800); }

    /// The per-monitor switch sends its change, and the table has one column for each monitor
    /// while the session keeps a layout for each one.
    fn the_per_monitor_switch_changes_the_where_table() {
        let mut model = gallery_model();
        model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
        model.per_workspace_layouts = false;
        let panel = open_panel(GALLERY_URL, model);
        let switch = "layouts-switch-session.arrangement";
        assert!(!panel.exists("layouts-where-column-DP-1"));
        for (checked, headers) in [(true, true), (false, false)] {
            assert!(panel.root.set_text(switch, "checked", &checked.to_string()));
            assert!(panel.root.emit(switch, "toggled"));
            support::settle();
            assert!(
                support::until(|| panel.exists("layouts-where-column-DP-1") == headers),
                "the table follows the switch (on: {checked})"
            );
        }
        assert_eq!(
            panel.changes.borrow().last(),
            Some(&PreferencesChange::SetArrangement(ArrangementChoice::Shared)),
            "off sends the shared arrangement"
        );
    }

    /// With one layout for each monitor the header and the rows share one column grid: each
    /// monitor's name stands over its choices, and the head's blank stands over the areas.
    fn the_where_header_stands_over_the_columns_of_the_rows() {
        let mut model = gallery_model();
        model.outputs = vec!["DP-2".to_owned(), "DP-0".to_owned()];
        model.arrangement = ArrangementChoice::IndependentPerOutput;
        model.per_workspace_layouts = false;
        let (_probe, panel) = gallery_with(model, 1120, false, "en");
        assert!(support::until(|| panel.root.type_of("layouts-where-column-DP-2").is_some()));
        support::settle();
        let n = |object: &str, property: &str| panel.text(object, property).parse::<f64>().unwrap();
        let area = "tiling.layout";
        let row = format!("layouts-where-row-{area}");
        assert_eq!(panel.root.corner("layouts-where-head")[0], panel.root.corner(&row)[0], "head and row start together");
        let area_label = format!("layouts-where-area-{area}");
        for out in ["DP-2", "DP-0"] {
            let (head, cell) = (format!("layouts-where-column-{out}"), format!("layouts-where-cell-{area}-{out}"));
            let select = format!("layouts-where-{area}-{out}");
            let head_x = panel.root.corner(&head)[0];
            let cell_x = panel.root.corner(&cell)[0];
            assert!((head_x - cell_x).abs() < 0.5, "{out}: header at {head_x}, choice at {cell_x}");
            assert!((n(&head, "width") - n(&cell, "width")).abs() < 0.5, "{out}: header and choice differ in width");
            assert!(n(&select, "x").abs() < 0.5 && (n(&select, "width") - n(&cell, "width")).abs() < 0.5, "{out}: choice does not fill its column");
        }
        assert!(
            (n("layouts-where-head-spacer", "width") - n(&area_label, "width")).abs() < 0.5,
            "the head's blank is as wide as the areas' column"
        );
        assert!(n(&area_label, "width") > 0.0, "the areas have a column");
    }

    /// A row for each area with a choice among the layouts of the cycle; a cell sends the
    /// change of its area on its monitor.
    fn the_where_table_has_a_choice_in_each_cell_and_sends_its_change() {
        let mut model = gallery_model();
        model.per_workspace_layouts = false;
        let all = ids(&model);
        let panel = open_panel(GALLERY_URL, model);
        let cell = "layouts-where-tiling.layout-all";
        assert!(!panel.exists("layouts-where-column-DP-1"), "one monitor: no header");
        // The cell offers the layouts of the cycle and the one it holds now.
        assert_eq!(panel.text(cell, "count"), "2");
        assert!(panel.root.activate(cell, 0));
        support::settle();
        assert_eq!(*panel.changes.borrow(), [PreferencesChange::SelectLayout(all[0])]);
    }

    /// Each cell of "Where to use" paints the picture of the layout it holds, and the picture of
    /// the new layout once the reader chooses another one.
    fn the_where_table_paints_the_picture_of_the_layout_of_each_cell() {
        let mut model = gallery_model();
        model.per_workspace_layouts = false;
        let all = ids(&model);
        // A picture is painted only in a window.
        let (_probe, open) = gallery_with(model, 1120, false, "en");
        let drawn = open.app().drawn();
        let dark = open.text("layouts-where", "dark") == "true";
        let thumbnail = |layout: LayoutId| {
            thumbnail_preview(
                &NodeId::root(Surface::Preferences),
                "cell",
                layout,
                &drawn,
                f64::from(drawn.layouts.cell_thumbnail_width),
            )
            .preview
            .expect("the core has a picture of the layout")
        };
        let picture = "layouts-where-picture-tiling.layout-all";
        assert_paints(&open, picture, &thumbnail(all[1]), dark);
        assert!(
            paints(&open, picture, &thumbnail(all[0]), dark).is_err(),
            "the two layouts have different pictures"
        );
        assert!(open.root.activate("layouts-where-tiling.layout-all", 0));
        assert_paints(&open, picture, &thumbnail(all[0]), dark);
    }

    /// The detail card shows the layout the reader chose, with its preview, its sample stepper,
    /// its name, what it does and the tag that says where it is in use.
    fn the_detail_card_shows_the_layout_its_preview_and_its_description() {
        let mut model = gallery_model();
        model.per_workspace_layouts = false;
        let all = ids(&model);
        // A picture is painted only in a window.
        let (_probe, open) = gallery_with(model, 1120, false, "en");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let gallery = open.state.layouts();

        // The detail card shows the selected layout (the second).
        let shown = all[1];
        assert_eq!(
            open.text("layout-detail-title", "text"),
            gallery.entries().iter().find(|e| e.id == shown).unwrap().name,
            "the card names the layout it shows"
        );
        assert_eq!(
            open.text("layout-detail-title", "font.weight"),
            tessera_ui::toolkit::layout::Weight::Heading.css().to_string(),
            "the name takes the weight of its node"
        );
        // The layout in the active scheme, with the gap, the edges and the main pane the user set.
        let picture = "layout-detail-preview";
        assert!(open.root.set_text(picture, "reducedMotion", "true"));
        let current = open.held.borrow().clone();
        let frame = sample_preview(
            &NodeId::root(Surface::Preferences),
            shown.key(),
            shown,
            &open.app().drawn(),
            Some(layout_spacing_of(&current)),
            SAMPLE_WINDOWS_DEFAULT,
            Some(spacing_of(&current).layout_options()),
        )
        .preview
        .expect("the core has a picture of the layout");
        assert_paints(&open, picture, &frame, open.text(picture, "dark") == "true");
        assert_eq!(
            open.text("layout-sample-value", "value"),
            "4",
            "the sample stepper starts at the default"
        );
        assert_eq!(
            open.text("layout-detail-description", "text"),
            tessera_ui::preferences::layout_description(shown, &localizer),
            "the card says what the layout does"
        );
        assert_eq!(open.text("layout-detail-badge", "visible"), "true", "the layout in use has a tag");
    }

    /// The tag of where the layout is in use stands beside its name in the card, as the
    /// Inline pill, and the icons of the card's buttons map from the bridge's
    /// symbol words.
    fn the_tag_of_use_stands_beside_the_name_in_the_card() {
        let (_probe, open) = gallery_at(1120, false, "en");
        let title_y = number(&open, "layout-detail-title", "y");
        let badge_y = number(&open, "layout-detail-badge", "y");
        assert!(
            (badge_y - title_y).abs() < 8.0,
            "the tag shares the line of the name: title y {title_y}, tag y {badge_y}"
        );
        assert!(
            number(&open, "layout-detail-badge", "x") > number(&open, "layout-detail-title", "x"),
            "the tag follows the name"
        );
    }

    /// The parts of the page stand in the order of the tree: the cycle group above the rows of
    /// the section, which are above the folds of the behavior.
    fn the_parts_of_the_page_stand_in_the_order_of_the_tree() {
        let (_probe, open) = gallery_at(1000, false, "en");
        let tops: Vec<f64> = [
            "layouts-cycle",
            "settings-block-0",
            "layouts-behavior",
            "layouts-custom-heading",
        ]
        .into_iter()
        // In the window: the rows stand in their form list, the other parts in the page.
        .map(|part| open.root.item_rect(part).unwrap_or_else(|| panic!("{part} is in the window"))[1])
        .collect();
        assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    }

    /// The name on a card of the add sheet draws at the weight the core declares for its `name`
    /// child (`pages::dialogs::add_to_cycle`), read off the label itself.
    fn the_add_sheet_card_name_draws_at_the_weight_the_core_declares() {
        // In a window: a sheet is parented to the window's overlay, a bare panel has none.
        let (_probe, open) = gallery_at(1000, false, "en");
        let outside = ids(&gallery_model())[2].key();
        open.click("layouts-add", "the button that opens the add-layout sheet");
        assert!(support::until(|| open.text("layouts-sheet", "visible") == "true"));
        let weight = number(&open, &format!("layouts-sheet-card-name-{outside}"), "font.weight");
        let declared = f64::from(tessera_ui::toolkit::layout::Weight::Semibold.css());
        assert!((weight - declared).abs() < 0.5, "name weight {weight}, core declares {declared}");
    }

    /// The grip carries one cycle row onto another and the drop sends the whole new cycle in
    /// one change; Escape before letting go sends nothing.
    fn dragging_a_cycle_row_onto_another_moves_it_and_escape_cancels() {
        use PreferencesChange::SetLayoutCycle;
        let probe = QmlProbe::write_file(
            "LayoutsDrag.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/LayoutsDrag.qml")),
        );
        let mut model = gallery_model();
        let all = ids(&model);
        model.layouts.active_cycle = vec![all[0], all[1], all[2]];
        let panel = open_panel(&probe.url, model);
        let pair = |from: LayoutId, to: LayoutId| format!("{}|{}", from.key(), to.key());

        tessera_ui_qt::platform::shim::key_trace_start();
        assert!(panel.root.invoke_text("dragRow", &pair(all[2], all[0]), 1));
        support::settle();
        let keys = tessera_ui_qt::platform::shim::key_trace_take();
        assert!(
            panel.changes.borrow().is_empty(),
            "Escape cancels the drag: {:?}; at Escape: {}; windows:\n{}\nkeys:\n{keys}",
            panel.changes,
            panel.root.text("wrapper", "trace"),
            tessera_ui_qt::platform::shim::windows()
        );

        assert!(panel.root.invoke_text("dragRow", &pair(all[2], all[0]), 0));
        assert!(support::until(|| !panel.changes.borrow().is_empty()));
        assert_eq!(*panel.changes.borrow(), [SetLayoutCycle(vec![all[2], all[0], all[1]])]);
    }

    /// A click on a cycle row gives it the keyboard focus, so Alt+Down then moves its layout
    /// one place later.
    fn alt_down_after_a_click_on_a_cycle_row_moves_it_later() {
        use PreferencesChange::SetLayoutCycle;
        let probe = QmlProbe::write_file(
            "LayoutsDrag.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/LayoutsDrag.qml")),
        );
        let panel = open_panel(&probe.url, gallery_model());
        let all = ids(&panel.snapshot.borrow());
        assert!(panel.root.invoke_text("clickThenAltDown", all[0].key(), 0));
        let moved = || {
            panel.changes.borrow().iter().any(|change| matches!(change, SetLayoutCycle(_)))
        };
        assert!(support::until(moved), "Alt+Down after a click moved nothing: {:?}", panel.changes);
        assert_eq!(
            panel.changes.borrow().last(),
            Some(&SetLayoutCycle(vec![all[1], all[0]]))
        );
    }

    /// Alt+Down on a focused cycle row moves its layout one place later.
    fn alt_down_on_a_cycle_row_moves_it_later() {
        use crate::support::fixtures::{ALT, KEY_DOWN};
        use PreferencesChange::SetLayoutCycle;
        let panel = open_panel(GALLERY_URL, gallery_model());
        let all = ids(&panel.snapshot.borrow());
        let row = format!("layout-card-{}", all[0].key());
        assert!(panel.root.press_key(&row, KEY_DOWN, ALT, ""));
        assert!(support::until(|| !panel.changes.borrow().is_empty()));
        assert_eq!(*panel.changes.borrow(), [SetLayoutCycle(vec![all[1], all[0]])]);
    }
}
