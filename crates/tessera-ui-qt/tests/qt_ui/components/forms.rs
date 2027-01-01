// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, art_keys, screenshot_dir};
use tessera_ui::view_model::UiModel;
use tessera_ui::{SectionId, toolkit::layout::WindowSpec};

use super::common::{ABOUT_URL, ACCESSIBLE_HEADING, Rules, Session, a_summary, at, open_panel};

/// Opens the delegates of `FormProbe.qml`, outside the rows model.
fn form_probe() -> (QmlProbe, Rules) {
    let probe = QmlProbe::write_file(
        "FormProbe.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/FormProbe.qml"
        )),
    );
    let page = Session::with(&[]).open_at(&probe.url);
    (probe, page)
}

/// Opens the delegates of `CompactProbe.qml`, using the core's window widths.
fn compact_probe() -> (QmlProbe, Rules) {
    let spec = WindowSpec::PREFERENCES;
    let qml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/qml/CompactProbe.qml"
    ))
    .replace("@COMPACT_WIDTH@", &spec.compact_width().to_string())
    .replace("@TIGHT_WIDTH@", &spec.tight_width().to_string())
    .replace("@NARROW_WIDTH@", &spec.narrow_width().to_string());
    let probe = QmlProbe::write_file("CompactProbe.qml", &qml);
    let page = Session::with(&[]).open_at(&probe.url);
    (probe, page)
}

/// A switch row in the compact window: label over help at the left, the switch to the right of
/// both and centred on them.
fn assert_switch_beside_text(open: &OpenWindow, row: &str) {
    let (label, help, controls) = (
        format!("{row}-label"),
        format!("{row}-description"),
        format!("{row}-controls"),
    );
    assert!(
        open.number(&help, "y") >= open.number(&label, "y") + open.number(&label, "height") - 1.0,
        "{row}: the help is not under the label"
    );
    assert!(
        open.number(&controls, "x") >= open.number(&help, "x") + open.number(&help, "width") - 1.0,
        "{row}: the switch is not to the right of the help"
    );
    let text_mid =
        (open.number(&label, "y") + open.number(&help, "y") + open.number(&help, "height")) / 2.0;
    let switch_mid = open.number(&controls, "y") + open.number(&controls, "height") / 2.0;
    assert!(
        (text_mid - switch_mid).abs() <= 2.0,
        "{row}: the switch is not centred on the text"
    );
}

crate::support::qt_tests! {
    fn qml_preserves_named_and_drawn_gap_values() {
        let probe = QmlProbe::write_file("DrawnGapProbe.qml", r#"
            import QtQuick
            import QtQuick.Controls as QQC2
            import app.tesseratiling.tessera
            QQC2.ApplicationWindow {
                objectName: "gap-probe"
                width: 240; height: 120; visible: true
                property real named: Ui.space("Tight")
                property real expectedNamed: Translation.values.spacingTight
                property real drawn: Ui.space(41)
                property real zero: Ui.space(0)
            }
        "#);
        let page = Session::with(&[]).open_at(&probe.url);
        assert_eq!(at(&page, "gap-probe", "named"), at(&page, "gap-probe", "expectedNamed"));
        assert_eq!(at(&page, "gap-probe", "drawn"), 41.0, "QML lost a drawn gap");
        assert_eq!(at(&page, "gap-probe", "zero"), 0.0, "QML lost a zero gap");
    }

    fn compact_form_rows_take_their_stack_gap_from_the_core() {
        use tessera_ui::{Design, toolkit::{drawn::DrawnValues, names::Spacing}};
        let qml = "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
            QQC2.ApplicationWindow { width: 430; height: 600; visible: true; property bool compact: true\n\
            Column { width: parent.width\n\
            NumberRow { objectName: \"gap-help\"; width: parent.width; label: \"Margin\"; description: \"Between windows\"; from: 0; to: 40 }\n\
            NumberRow { objectName: \"gap-bare\"; width: parent.width; label: \"Margin\"; from: 0; to: 40 }\n\
            } }";
        for (token, expected) in [(Spacing::Help, 4.0), (Spacing::Page, 22.0)] {
            let probe = QmlProbe::write_file("FormGapProbe.qml", qml);
            let mut model = UiModel::for_locale("en").preferences;
            model.drawn = DrawnValues::for_design(Design::Kde);
            model.drawn.form_rows_stack = Some(token);
            let open = OpenWindow::builder().model(model).open_at(&probe.url);
            support::settle();
            for (row, text) in [("gap-help", "description"), ("gap-bare", "label")] {
                let words = format!("{row}-{text}");
                let controls = format!("{row}-controls");
                assert!(support::until(|| open.root.item_rect(&controls).is_some()));
                let [_, top, _, height] = open.root.item_rect(&words).expect("the form words have bounds");
                let [_, next, _, _] = open.root.item_rect(&controls).expect("the form controls have bounds");
                let gap = next - top - height;
                assert!((gap - expected).abs() <= 1.0,
                    "the form ignores the core stack gap: {row} {token:?}, expected {expected}, got {gap}");
            }
        }
    }

    fn the_where_table_draws_the_gap_its_core_look_declares() {
        use tessera_ui::{Design, preferences::{ArrangementChoice, edit::ControlId}, toolkit::drawn::DrawnValues};
        let qml = "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
            QQC2.ApplicationWindow { width: @WIDTH@; height: 900; visible: true; property bool compact: @COMPACT@\n\
            LayoutGalleryPanel { id: shown; objectName: \"layouts-panel\"; anchors.fill: parent }\n\
            PanelLayout { panel: shown; compact: @COMPACT@ } }";
        for compact in [false, true] {
            for (gap, expected) in [(None, 10), (Some(37), 37)] {
                let width = if compact { 430 } else { 1120 };
                let source = qml.replace("@WIDTH@", &width.to_string()).replace("@COMPACT@", &compact.to_string());
                let probe = QmlProbe::write_file("MatrixGapProbe.qml", &source);
                let mut model = UiModel::for_locale("en").preferences;
                model.drawn = DrawnValues::for_design(Design::Kde);
                if let Some(gap) = gap {
                    model.drawn.layouts.matrix_column_gap = gap;
                }
                model.per_workspace_layouts = false;
                model.outputs = vec!["DP-1".to_owned(), "DP-2".to_owned()];
                model.arrangement = ArrangementChoice::IndependentPerOutput;
                let open = OpenWindow::builder().model(model).open_at(&probe.url);
                support::settle();
                let key = ControlId::TilingLayout.id();
                let first = format!("layouts-where-cell-{key}-DP-1");
                let second = format!("layouts-where-cell-{key}-DP-2");
                let mut pairs = vec![
                    (format!("layouts-where-area-{key}"), first.clone()),
                    (first, second),
                ];
                if !compact {
                    pairs.push(("layouts-where-column-DP-1".to_owned(), "layouts-where-column-DP-2".to_owned()));
                    let [_, top, _, height] = open.root.item_rect("layouts-where-head").expect("the matrix head has bounds");
                    let [_, next, _, _] = open.root.item_rect(&format!("layouts-where-row-{key}")).expect("the matrix row has bounds");
                    assert!((next - top - height).abs() <= 1.0, "the matrix ignores its core gap: extra gap between table rows");
                }
                for (before, after) in pairs {
                    assert!(support::until(|| open.root.item_rect(&after).is_some()));
                    let [left, top, width, height] = open.root.item_rect(&before).expect("the preceding matrix part has bounds");
                    let [next_left, next_top, _, _] = open.root.item_rect(&after).expect("the next matrix part has bounds");
                    let gap = if compact { next_top - top - height } else { next_left - left - width };
                    assert!((gap - f64::from(expected)).abs() <= 1.0,
                        "the matrix ignores its core gap: {before} to {after}, expected {expected}, got {gap}");
                }
            }
        }
    }

    /// The groups follow the order of the plan: identity and environment, state, what the
    /// system does not offer, the notices, then the help (report, recovery, log, license),
    /// whose groups start folded.
    fn the_page_lists_identity_state_missing_notices_and_help_in_that_order() {
        let mut model = UiModel::for_locale("en").preferences;
        model.debug.diagnostic_summary = Some(a_summary(&model, 1, Vec::new()));
        let (_probe, panel) = super::about::open_about(model);
        let order = [
            "about-identity",
            "diag-session",
            "diag-hidden-title",
            "diag-hidden",
            "diag-warnings-box",
            "diag-help-title",
            "diag-help-card",
        ];
        let y = |name: &str| -> f64 {
            assert!(panel.visible(name), "{name} is shown");
            panel.root.corner(name)[1]
        };
        for pair in order.windows(2) {
            // A card that became visible when the diagnostics were read is placed by the next
            // layout pass, not by the load: turn the event loop until it is.
            support::until(|| y(pair[0]) < y(pair[1]));
            assert!(
                y(pair[0]) < y(pair[1]),
                "{} (y {}) comes before {} (y {})",
                pair[0],
                y(pair[0]),
                pair[1],
                y(pair[1])
            );
        }
        for folded in [
            "diag-details",
            "diag-recovery",
            "diag-log",
            "about-license-toggle",
        ] {
            assert_eq!(
                panel.text(folded, "collapsed"),
                "true",
                "{folded} starts open"
            );
        }
    }

    /// A search answer for a control of a folded help group opens that group, and only it.
    fn a_search_answer_unfolds_the_help_group_of_its_control() {
        for (anchor, group) in [
            (tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS, "diag-recovery"),
            ("debug.recovery-relaunch", "diag-recovery"),
            ("debug.recovery-quit", "diag-recovery"),
            ("debug.show-info", "diag-log"),
            ("about.license-view", "about-license-toggle"),
        ] {
            let open = OpenWindow::open();
            let page = i32::try_from(open.show(SectionId::About)).unwrap();
            // What the sidebar's search does: the section and the control to land on.
            assert!(open.root.invoke_text("selectSection", anchor, page));
            support::settle();
            for other in ["diag-recovery", "diag-log", "about-license-toggle"] {
                assert_eq!(
                    open.text(other, "collapsed"),
                    (other != group).to_string(),
                    "{anchor}: {other}"
                );
            }
        }
    }

    fn the_preferences_window_opens_the_gallery_and_the_diagnostics_and_draws_them() {
        let open = OpenWindow::open();
        let (dir, _scratch) = screenshot_dir();
        let mut shots = Vec::new();
        for (section, panel, file) in [
            (SectionId::Layouts, "LayoutGalleryPanel", "gallery.png"),
            (SectionId::About, "AboutPanel", "about.png"),
        ] {
            open.show(section);
            // Both panels are the cards of their page: choosing the section shows them.
            support::settle();
            assert_eq!(open.root.type_of("panel").as_deref(), Some(panel));

            let path = dir.join(file);
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
            let png = std::fs::read(&path).expect("the screenshot was written");
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{path:?} is a PNG");

            // A blank window can be a valid, large-enough PNG: count what was drawn.
            let stats = open.root.grab_stats().expect("the window renders");
            assert!(
                stats.width >= 200 && stats.height >= 200,
                "{panel}: the window is {}x{}",
                stats.width,
                stats.height
            );
            assert!(
                stats.distinct_colors >= 16,
                "{panel} drew only {} colors: {stats:?}",
                stats.distinct_colors
            );
            let pixels = u64::from(stats.width) * u64::from(stats.height);
            assert!(
                u64::from(stats.foreground_pixels) * 100 >= pixels * 5,
                "{panel} drew less than 5% over its background: {stats:?}"
            );
            shots.push(png);
        }
        assert_ne!(
            shots[0], shots[1],
            "the gallery and the diagnostics draw different windows"
        );
    }

    /// KDE's QML components (kirigamiaddons `FormTextFieldDelegate`) call `i18ndc` as a global:
    /// it exists only where the engine's root context has a `KLocalizedQmlContext`.
    fn the_engine_provides_the_ki18n_globals_kde_components_call() {
        let probe = QmlProbe::write_file("I18nProbe.qml", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/I18nProbe.qml")));
        let page = Session::with(&[]).open_at(&probe.url);
        assert_eq!(
            page.text("i18n-probe", "translated"),
            "Hello",
            "i18ndc is defined, and with no catalog returns the message"
        );
    }

    /// A row as wide as a page is the Plasma form: the label, closed by ":", aligned right in
    /// the left column; the slider, the field and the unit in that order in the right column;
    /// the help under the controls. As narrow as a phone, the label goes above the control,
    /// aligned left, and keeps its colon, as a narrow `Kirigami.FormLayout` puts it.
    fn a_row_is_a_two_column_form_that_stacks_when_narrow() {
        let (_probe, page) = form_probe();
        assert_eq!(page.text("probe-wide-label", "text"), "Margin:");
        assert_eq!(
            page.text("probe-wide-label", "horizontalAlignment"),
            "AlignRight"
        );
        let label_end = at(&page, "probe-wide-label", "x") + at(&page, "probe-wide-label", "width");
        let controls = at(&page, "probe-wide-controls", "x");
        assert!(label_end <= controls, "the label runs into the controls");
        assert!(
            (at(&page, "probe-wide-label", "y") - at(&page, "probe-wide-controls", "y")).abs()
                < at(&page, "probe-wide-controls", "height"),
            "the label is not beside the controls"
        );
        assert!(
            at(&page, "probe-wide-slider", "x") < at(&page, "probe-wide-field", "x"),
            "the slider comes before the field"
        );
        assert_eq!(page.text("probe-wide-unit", "text"), "px");
        let description = "probe-wide-description";
        assert!(
            (at(&page, description, "x") - controls).abs() < 0.5,
            "the help is not under the controls"
        );
        assert!(
            at(&page, description, "y")
                >= at(&page, "probe-wide-controls", "y")
                    + at(&page, "probe-wide-controls", "height"),
            "the help is not under the controls"
        );

        assert_eq!(page.text("probe-narrow-label", "text"), "Margin:");
        assert_eq!(
            page.text("probe-narrow-label", "horizontalAlignment"),
            "AlignLeft"
        );
        assert!(
            at(&page, "probe-narrow-label", "y") + at(&page, "probe-narrow-label", "height")
                <= at(&page, "probe-narrow-controls", "y"),
            "the narrow label is not above the controls"
        );
    }

    /// In the compact window a checkable switch row keeps its label on the left and its
    /// help under it, and its switch right-aligned beside both.
    fn a_form_row_stacks_label_help_control_in_the_compact_window() {
        let (_probe, page) = compact_probe();
        assert_eq!(
            page.text("probe-switch-label", "text"),
            "Allow AI agents to connect:"
        );
        assert_eq!(
            page.text("probe-switch-label", "horizontalAlignment"),
            "AlignLeft"
        );
        let (label, help, controls) = (
            "probe-switch-label",
            "probe-switch-description",
            "probe-switch-controls",
        );
        assert!(
            at(&page, controls, "x") > at(&page, label, "x"),
            "the switch is not to the right of the label"
        );
        assert!(
            at(&page, label, "y") + at(&page, label, "height") <= at(&page, help, "y"),
            "the help is not under the label"
        );
        assert!(
            at(&page, controls, "x") >= at(&page, help, "x") + at(&page, help, "width") - 1.0,
            "the switch is not to the right of the help"
        );
        assert!(
            (at(&page, help, "x") - at(&page, label, "x")).abs() < 0.5,
            "the help does not span from the left edge of the label"
        );
    }

    /// A number row in the compact window keeps the slider, the field and the unit inside the
    /// row, whatever its width: the slider gives way, and its width is still the larger of the
    /// two controls.
    fn a_number_row_keeps_its_unit_inside_the_compact_window() {
        let (_probe, page) = compact_probe();
        for (row, unit) in [
            ("probe-number", "probe-number-unit"),
            ("probe-tight", "probe-tight-unit"),
        ] {
            let end = at(&page, unit, "x") + at(&page, unit, "width");
            let inner = at(&page, row, "width")
                - at(&page, row, "leftPadding")
                - at(&page, row, "rightPadding");
            assert!(
                end <= inner + 0.5,
                "{row}: the unit ends at {end} of a {inner} wide row"
            );
            let slider = at(&page, &format!("{row}-slider"), "width");
            let field = at(&page, &format!("{row}-field"), "width");
            assert!(
                slider > field,
                "{row}: the slider is {slider} wide, the field {field}"
            );
        }
    }

    /// The switches of the App page are form rows, not the Mouse page's cards, also after the
    /// Mouse page was open: in the compact window the switch sits right-aligned at the end of
    /// the label and help, which stack at the left.
    fn switches_outside_the_mouse_page_sit_beside_their_text_after_the_mouse_page() {
        let open = OpenWindow::open();
        open.show(SectionId::Mouse);
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        let _ = open.root.set_text("preferences", "width", "430");
        let _ = open.root.set_text("preferences", "height", "900");
        support::settle();
        let (section, anchor) = (SectionId::Application, "application.autostart");
        open.show(section);
        let row = open.row(anchor);
        assert_eq!(open.text(&row, "card"), "false", "{anchor} is a card row");
        assert_switch_beside_text(&open, &row);
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join(format!("{section:?}-430.png"));
            assert!(open.root.grab_png(&path), "the window renders to {path:?}");
        }
    }
    /// A list row pads its content once: the core's block padding above and below, its inline
    /// padding left and right, at the wide window and at 430 px.
    fn row_padding_is_applied_once_at_compact_and_wide_widths() {
        use tessera_ui::toolkit::design_values::DesignValues;
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        let row = open.row("application.autostart");
        let (block, inline) = (
            f64::from(DesignValues::LIST_ROW_PAD_BLOCK),
            f64::from(DesignValues::LIST_ROW_PAD_INLINE),
        );
        for width in [1120, 430] {
            let _ = open.root.set_text("preferences", "width", &width.to_string());
            let _ = open.root.set_text("preferences", "height", "900");
            support::settle();
            for (property, expected) in [
                ("topPadding", block),
                ("bottomPadding", block),
                ("leftPadding", inline),
                ("rightPadding", inline),
            ] {
                let actual = open.number(&row, property);
                assert!(
                    (actual - expected).abs() <= 1.0,
                    "{width} px: {row} {property} is {actual}, the core pads {expected}"
                );
            }
        }
    }

    /// A heading of a group of rows is a heading a reader can jump to: Qt gives it the role
    /// of a heading.
    fn a_group_heading_carries_the_heading_role() {
        let (_probe, page) = form_probe();
        let roles: Vec<(&str, Option<i32>)> = [
            "probe-heading-item",
            "probe-heading-row",
            "probe-heading-label",
            "probe-heading-group",
        ]
        .into_iter()
        .map(|name| (name, page.root.accessible_role(name)))
        .collect();
        assert!(
            roles
                .iter()
                .all(|(_, role)| *role == Some(ACCESSIBLE_HEADING)),
            "the headings of the probe: {roles:?}"
        );
    }

    /// A radio row has its title above the options, bold and without a colon, and an option
    /// shows the help it is given; an option without help shows its name alone.
    fn a_radio_row_shows_the_help_each_option_is_given() {
        let (_probe, page) = form_probe();
        assert_eq!(page.text("probe-radio-label", "text"), "Show notices on");
        assert_eq!(
            page.text("probe-radio-option-0", "description"),
            "A short card in the middle of the monitor."
        );
        assert_eq!(page.text("probe-radio-option-1", "description"), "");
        assert_eq!(page.text("probe-radio-option-0", "checked"), "true");
    }

    /// A fold shows the summary of what it holds beside its title and the chevron of its node:
    /// one picture while closed, another while open, neither turned by the window.
    fn a_fold_shows_its_summary_and_where_it_opens() {
        let (_probe, page) = form_probe();
        assert_eq!(
            page.text("probe-fold-summary", "text"),
            "10 px on every side"
        );
        assert!(page.visible("probe-fold-summary"));
        page.click("probe-fold");
        assert_eq!(page.text("probe-fold", "collapsed"), "false");

        // The chevron is the core's: one picture of the fold node while closed, another while
        // open, neither turned by the window.
        let about = open_panel(ABOUT_URL, UiModel::for_locale("en").preferences);
        let chevron = "diag-details-chevron";
        let source = about.text(chevron, "source");
        let drawn = |name: &str| {
            let (key, art) = about.symbol(name, "source");
            let data = serde_json::from_str(&about.text("about-controller", "data"))
                .expect("the page data");
            let keys = art_keys(&data, "symbol", "disclosure");
            if !keys.is_empty() {
                assert!(keys.contains(&key), "{name} draws another node's symbol");
            }
            assert_eq!(about.text(name, "rotation"), "0");
            (key, art.rgba)
        };
        assert_eq!(about.text("diag-details", "collapsed"), "true");
        let closed = drawn(chevron);
        assert!(about.root.emit("diag-details", "clicked"), "no fold");
        assert!(support::until(|| about.text("diag-details", "collapsed") == "false"));
        assert!(
            support::until(|| {
                about.symbol(chevron, "source").1.rgba != closed.1
                    && about.text(chevron, "source") != source
            }),
            "the open fold keeps the closed chevron"
        );
        let open = drawn(chevron);
        assert_ne!(closed.0, open.0, "the open fold publishes the closed symbol");
    }
}
