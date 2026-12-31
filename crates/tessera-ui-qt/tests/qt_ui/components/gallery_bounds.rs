// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page (`qml/LayoutGalleryPanel.qml`) offscreen: the cards of the cycle, the card
//! of the layout shown and its main-pane controls stay inside the panel at the page width of the
//! default window, at the 430 px compact size (the card of the layout shown stacks under the
//! list) and at the 800, 960 and 1120 px windows, whose sample row used to stick out of the
//! card. The real window capped by a narrow work area needs a screen of its own and is
//! `tests/x11/capped_window.rs`.

use crate::support::fixtures::{
    OpenWindow, PinnedAccent, Probe, QmlProbe, kept_screenshot_dir, logged_on_stderr,
};
use tessera_ui::toolkit::layout::{WindowSpec, split_cells};

use super::common::gallery_model;

/// The control `name` is on the screen: the geometry of a hidden control proves nothing.
fn assert_shown(open: &OpenWindow, name: &str, what: &str) {
    assert_eq!(
        open.text(name, "visible"),
        "true",
        "{what}: {name} is shown"
    );
}

/// The limits and the layout of the gallery in the panel of `open`. Every card and the row that
/// adds one end inside the gallery list, and the list and the card of the layout shown end
/// inside the split. The parts of the card stand in the order of the tree. The main-pane
/// controls end inside the card. `compact` says the two columns stack, `cards` names the cards
/// of the cycle, and `what` names the case in the failure message.
pub(super) fn assert_gallery_bounds(
    open: &OpenWindow,
    cards: &[String],
    compact: bool,
    what: &str,
) {
    for name in ["layouts-gallery", "layouts-detail"] {
        assert_shown(open, name, what);
    }
    let panel = open.number("panel", "width");
    let split = open.number("layouts-split", "width");
    let gallery = open.number("layouts-gallery", "width");
    let detail = open.number("layouts-detail", "width");
    for (part, width) in [
        ("layouts-split", split),
        ("layouts-gallery", gallery),
        ("layouts-detail", detail),
    ] {
        assert!(
            width <= panel + 0.5,
            "{what}: {part} is {width} wide, the panel is {panel}"
        );
    }
    for (part, width) in [("layouts-gallery", gallery), ("layouts-detail", detail)] {
        let end = open.corner(part)[0] - open.corner("layouts-split")[0] + width;
        assert!(
            end <= split + 0.5,
            "{what}: {part} ends at {end}, the split is {split} wide"
        );
    }
    let [list_x, list_y] = open.corner("layouts-gallery");
    let [card_x, card_y] = open.corner("layouts-detail");
    // The arrangement is the core's (`split_cells`): the card stands in the cell the core gives
    // it and no column outgrows the width it caps them to.
    let cells = split_cells(compact);
    assert_eq!(
        card_x > list_x,
        cells.detail.column > cells.gallery.column,
        "{what}: the card is beside the list as the core says ({list_x},{list_y} then {card_x},{card_y})"
    );
    assert_eq!(
        card_y > list_y + 0.5,
        cells.detail.row > cells.gallery.row,
        "{what}: the card is under the list as the core says ({list_x},{list_y} then {card_x},{card_y})"
    );
    if let Some(max) = cells.max_width {
        for (part, width) in [("layouts-gallery", gallery), ("layouts-detail", detail)] {
            assert!(
                width <= f64::from(max) + 0.5,
                "{what}: {part} is {width} wide, the core caps a column at {max}"
            );
        }
    } else {
        assert_eq!(
            list_x, card_x,
            "{what}: stacked, the card and the list share a column"
        );
    }
    for name in cards {
        assert_shown(open, name, what);
        let end = open.number(name, "x") + open.number(name, "width");
        assert!(
            end <= gallery + 0.5,
            "{what}: {name} ends at {end}, the list is {gallery} wide"
        );
    }
    assert_shown(open, "layouts-add", what);
    let add = open.number("layouts-add", "x") + open.number("layouts-add", "width");
    assert!(
        add <= gallery + 0.5,
        "{what}: layouts-add ends at {add}, the list is {gallery} wide"
    );
    let tops: Vec<f64> = [
        "layout-detail-preview",
        "layouts-sample-row",
        "layout-detail-head",
        "layout-detail-knobs",
        "layout-detail-actions",
    ]
    .into_iter()
    .map(|part| {
        assert_shown(open, part, what);
        open.number(part, "y")
    })
    .collect();
    assert!(
        tops.windows(2).all(|pair| pair[0] < pair[1]),
        "{what}: the parts of the card shown stand in the order of the tree: {tops:?}"
    );
    let knobs = open.number("layout-detail-knobs", "width");
    assert!(
        knobs <= detail + 0.5,
        "{what}: the main-pane area is {knobs} wide, the card is {detail}"
    );
    for knob in [
        "layout-knob-session.main-pane-count",
        "layout-knob-session.main-pane-ratio-slider",
    ] {
        assert_shown(open, knob, what);
        let end = open.number(knob, "x") + open.number(knob, "width");
        assert!(
            end <= knobs + 0.5,
            "{what}: {knob} ends at {end}, its area is {knobs} wide"
        );
    }
    // The sample row of the card shown ends inside the card: its x counts from the body the
    // padding puts inside the card, so the card's own width bounds it at every width.
    assert_shown(open, "layouts-sample-row", what);
    let row_end =
        open.number("layouts-sample-row", "x") + open.number("layouts-sample-row", "width");
    assert!(
        row_end <= detail + 0.5,
        "{what}: layouts-sample-row ends at {row_end}, the card is {detail} wide"
    );
}

/// The panel in a full window of `width` px (`compact` says so, as the Preferences window does),
/// in Portuguese, whose long labels are the ones that overflowed.
fn assert_probe_inside(width: u32, compact: bool, what: &str) {
    let model = gallery_model();
    let cards: Vec<String> = model
        .layouts
        .active_cycle
        .iter()
        .map(|id| format!("layout-card-{}", id.key()))
        .collect();
    let probe = QmlProbe::write_file(
        "GalleryProbe.qml",
        &format!(
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {{\n width: {width}\n height: 900\n visible: true\n \
             property bool compact: {compact}\n \
             LayoutGalleryPanel {{ id: shown; objectName: \"panel\"; x: compact ? 0 : Translation.values.measureSidebarWidth; height: parent.height; width: Math.min(parent.width - x, Translation.values.measurePageColumnMaxWidth + 2 * Translation.values.spacingPage) }}\n \
             PanelLayout {{ panel: shown; compact: {compact} }}\n}}\n"
        ),
    );
    let open = OpenWindow::builder()
        .locale("pt-BR")
        .model(model)
        .open_at(&probe.url);
    if let Some(dir) = kept_screenshot_dir() {
        let path = dir.join(format!("gallery-{}.png", what.replace(' ', "-")));
        assert!(open.root.grab_png(&path), "the window renders to {path:?}");
    }
    assert_gallery_bounds(&open, &cards, compact, what);
}

crate::support::qt_tests! {
    /// The button row of the custom folder is built before the core has realized a node, while
    /// `drawn` is still null: it logs no `TypeError` for the button it has nothing to draw yet.
    fn the_gallery_opens_without_a_button_row_warning() {
        let (_open, logged) = logged_on_stderr(|| {
            let probe = QmlProbe::write_file(
                "GalleryWarningProbe.qml",
                "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
                 QQC2.ApplicationWindow {\n width: 800\n height: 900\n visible: true\n \
                 LayoutGalleryPanel { id: shown; objectName: \"panel\"; anchors.fill: parent }\n \
                 PanelLayout { panel: shown; compact: false }\n}\n",
            );
            OpenWindow::builder().model(gallery_model()).open_at(&probe.url)
        });
        assert!(!logged.contains("ButtonRow.qml"), "the gallery logged: {logged}");
    }

    /// The page of the default window (the panel is what is left of it beside the sidebar).
    fn the_cards_stay_inside_the_panel_at_the_default_window_width() {
        assert_probe_inside(
            WindowSpec::PREFERENCES.width(),
            false,
            "default window width",
        );
    }

    /// The narrowest window, compact: the card of the layout shown stacks under the list.
    fn the_cards_stay_inside_the_panel_at_430_px() {
        assert_probe_inside(430, true, "430 px");
    }

    /// A window of each width the sample row used to overflow at; panel fills the area beside
    /// the sidebar, wide at all three (all over the compact breakpoint).
    fn the_cards_stay_inside_the_panel_at_800_960_and_1120_px() {
        for width in [800, 960, 1120] {
            assert_probe_inside(width, false, &format!("{width} px"));
        }
    }
    /// The real preferences window keeps the core detail width at 960×780.
    fn the_layout_detail_matches_core_size_at_960_by_780() {
        let model = gallery_model();
        let cards: Vec<String> = model
            .layouts
            .active_cycle
            .iter()
            .map(|id| format!("layout-card-{}", id.key()))
            .collect();
        let open = OpenWindow::builder()
            .locale("pt-BR")
            .model(model)
            .open();
        assert!(open.root.set_text("preferences", "fixedWidth", "960"));
        assert!(open.root.set_text("preferences", "openHeight", "780"));
        open.show(tessera_ui::SectionId::Layouts);
        assert_gallery_bounds(&open, &cards, false, "960x780");
        let detail_width = open.number("layouts-detail", "width");
        let detail_height = open.number("layouts-detail", "height");
        let gallery_width = open.number("layouts-gallery", "width");
        let core_split = tessera_ui::toolkit::layout::split_cells(false);
        let split_width = open.number("layouts-split", "width");
        let split_gap = open.corner("layouts-detail")[0]
            - open.corner("layouts-gallery")[0]
            - gallery_width;
        let core_max_width =
            f64::from(core_split.max_width.expect("wide split has a core column cap"));
        let expected_width =
            ((split_width - split_gap) / f64::from(core_split.columns)).min(core_max_width);
        assert!(
            (detail_width - expected_width).abs() <= 0.5,
            "960x780: detail is {detail_width} px wide, expected {expected_width} px from a {split_width} px split, {split_gap} px gap and {core_max_width} px core cap"
        );
        assert!(
            (split_width - split_gap - gallery_width - detail_width).abs() <= 0.5,
            "960x780: snapped columns are {gallery_width} px and {detail_width} px, with a {split_gap} px gap in a {split_width} px split"
        );
        // The split stretches the cycle and the card to the taller of the two, here the card: it
        // ends one drawn padding under its last part.
        let bottom = |name: &str| open.corner(name)[1] + open.number(name, "height");
        let under = bottom("layouts-detail") - bottom("layout-detail-actions");
        let pad = f64::from(
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
                .layouts
                .detail_padding,
        );
        assert!(
            (0.0..=pad + 1.0).contains(&under),
            "960x780: {under} px under the last part of a detail {detail_height} px tall, padded by {pad}"
        );
    }

    /// A long in-use workspace label stays on one line, cut at its end, in the ink of accent
    /// text; the tag of the layout shown takes the shape and the ink the core declares.
    fn the_in_use_line_and_the_detail_tag_follow_the_core() {
        // The theme's highlight apart from its link: the accent as a face is not its text ink.
        let _accent = PinnedAccent::new((0x3d, 0xae, 0xe9));
        let tag = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.areas.tag;
        for (width, compact) in [(430, true), (800, false)] {
            let mut model = gallery_model();
            let cards: Vec<String> = model
                .layouts
                .active_cycle
                .iter()
                .map(|id| format!("layout-card-{}", id.key()))
                .collect();
            model.selected_layout = tessera_core::layout::LayoutId::Tall;
            model.per_workspace_layouts = true;
            model.workspace_layout_rows = vec![tessera_ui::preferences::WorkspaceLayoutRow {
                workspace: 0,
                name: "Área de trabalho com nome muito longo para caber em uma única linha do cartão".to_owned(),
                layout: tessera_core::layout::LayoutId::Tall,
            }];
            let probe = QmlProbe::write_file(
                "GalleryTallWrapProbe.qml",
                &format!(
                    "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
                     QQC2.ApplicationWindow {{\n width: {width}\n height: 900\n visible: true\n \
                     objectName: \"ink-probe\"\n property color accentText: Ui.tagInk\n property color accentFace: Ui.accentColor\n \
                     property bool compact: {compact}\n \
                     LayoutGalleryPanel {{ id: shown; objectName: \"panel\"; x: compact ? 0 : Translation.values.measureSidebarWidth; height: parent.height; width: Math.min(parent.width - x, Translation.values.measurePageColumnMaxWidth + 2 * Translation.values.spacingPage) }}\n \
             PanelLayout {{ panel: shown; compact: {compact} }}\n}}\n"
                ),
            );
            let open = OpenWindow::builder()
                .locale("pt-BR")
                .model(model)
                .open_at(&probe.url);
            assert_gallery_bounds(&open, &cards, compact, &format!("long in-use at {width} px"));
            assert_eq!(open.number("layout-in-use-tall", "lineCount"), 1.0, "{width} px");
            assert_eq!(open.text("layout-in-use-tall", "truncated"), "true", "{width} px");
            let ink = open.text("ink-probe", "accentText");
            assert_ne!(ink, open.text("ink-probe", "accentFace"), "the theme tells the two apart");
            assert_eq!(open.text("layout-in-use-tall", "color"), ink, "{width} px");

            let badge = "layout-detail-badge";
            assert_shown(&open, badge, "the tag of the layout shown");
            assert_eq!(open.text(badge, "ink"), ink, "{width} px");
            let half = open.number(badge, "height") / 2.0;
            assert_eq!(open.number(badge, "radius"), f64::from(tag.radius).min(half), "{width} px");
            assert_eq!(open.number(badge, "inlinePadding"), f64::from(tag.padding_inline));
        }
    }
}
