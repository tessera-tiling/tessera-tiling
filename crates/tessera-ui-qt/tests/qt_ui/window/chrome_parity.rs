// SPDX-License-Identifier: GPL-3.0-or-later
//! The chrome shows and the core declares: the organization switch sits in the
//! window's title bar (not in the page), and the reorderable rule row draws the six-dot
//! handle the core declares as `grip`.

use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, art_keys};
use tessera_ui::SectionId;
use tessera_ui::preferences::WorkspaceAssignmentRow;
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::WindowSpec;

crate::support::qt_tests! {
    /// The window's `header` is the title bar and it holds the organization switch.
    fn the_organization_switch_sits_in_the_title_bar() {
        let open = super::navigation_common::open();
        assert_eq!(open.text("preferences", "header.objectName"), "title-bar");
        assert!(
            open.number("title-bar", "height") > 0.0,
            "the title bar has no height"
        );
        assert_eq!(open.text("header.tiling", "visible"), "true");
        assert!(
            open.number("header.tiling", "y") < open.number("title-bar", "height"),
            "the switch is not inside the title bar"
        );
        assert!(
            open.root.type_of("page-header-tiling").is_none(),
            "the page header still holds a switch"
        );
    }

    /// The title row has the size of the core's window bar: the application icon at its start,
    /// the title at its centre, then minimize, maximize and close.
    fn the_title_row_centres_the_title_between_the_icon_and_three_controls() {
        let open = super::navigation_common::open();
        let bar = DrawnValues::for_design(Design::Kde).window_bar;
        let row = open.number("title-bar", "width");
        assert_eq!(open.number("title-bar", "height"), f64::from(bar.min_height));

        assert_eq!(open.text("titlebar.icon", "visible"), "true");
        assert_eq!(open.number("titlebar.icon", "x"), 0.0, "the icon starts the row");
        let caption = open.number("titlebar.caption", "x");
        let width = open.number("titlebar.caption", "width");
        assert!(caption >= open.number("titlebar.icon", "width"), "the title covers the icon");
        let centre = open.number("title-bar", "leftPadding") + caption + width / 2.0;
        assert!(
            (centre - row / 2.0).abs() <= 1.0,
            "the title is centred at {centre} in a row of {row}"
        );

        let controls = ["titlebar.minimize", "titlebar.maximize", "titlebar.close"];
        for control in controls {
            assert_eq!(open.text(control, "visible"), "true", "{control}");
            assert_eq!(open.number(control, "width"), f64::from(bar.caption_width), "{control}");
            assert_eq!(open.number(control, "height"), f64::from(bar.caption_height), "{control}");
        }
        assert!(
            controls.map(|control| open.number(control, "x")).is_sorted_by(|a, b| a < b),
            "minimize, maximize and close stand in this order"
        );
    }

    /// The height of the core's window bar is the least one: a large font makes the row higher.
    fn the_title_row_grows_with_the_font() {
        let open = super::navigation_common::open();
        let least = f64::from(DrawnValues::for_design(Design::Kde).window_bar.min_height);
        let font = open.text("titlebar.caption", "font");
        let mut fields: Vec<&str> = font.split(',').collect();
        fields[1] = "40";
        assert!(open.root.set_text("titlebar.caption", "font", &fields.join(",")));
        crate::support::settle();
        let caption = open.number("titlebar.caption", "implicitHeight");
        assert!(caption > least, "the font of the title did not change: {caption}");
        assert!(open.number("title-bar", "height") >= caption, "the title row cuts its title");
    }

    /// The maximize control is live only when the core lets the window maximize.
    fn the_maximize_control_obeys_the_window_spec() {
        let open = super::navigation_common::open();
        assert_eq!(
            open.text("titlebar.maximize", "enabled"),
            WindowSpec::PREFERENCES.maximizable().to_string()
        );
        assert_eq!(
            open.root.accessible_name("titlebar.maximize").as_deref(),
            Some(open.state.text("ui-window-maximize").as_str())
        );
    }

    /// The minimize control says what it does on KDE Plasma, in a language whose macOS menu names
    /// the Dock.
    fn the_minimize_control_does_not_name_the_dock() {
        let open = OpenWindow::builder().locale("de").open();
        let name = open.root.accessible_name("titlebar.minimize");
        assert_eq!(name.as_deref(), Some(open.state.text("ui-window-minimize").as_str()));
    }

    /// A title longer than its room elides between the icon and the organization switch.
    fn a_long_title_stays_between_the_icon_and_the_switch() {
        let open = super::navigation_common::open();
        assert!(open.root.set_text("preferences", "title", &"Fensterverwaltung ".repeat(40)));
        crate::support::settle();
        let start = open.number("titlebar.caption", "x");
        let end = start + open.number("titlebar.caption", "width");
        assert!(start >= open.number("titlebar.icon", "width"), "the title covers the icon");
        assert!(end <= open.number("header.row", "x"), "the title covers the switch");
    }

    /// The reorderable rule handle uses its core-declared symbol.
    fn the_rule_grip_uses_the_core_symbol() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
                    id: "org.x".to_owned(),
                    window_titles: Vec::new(),
                    destination: tessera_core::rules::RuleDestination::named(tessera_core::model::WorkspaceId::new(0)),
                    enabled: true,
                }];
            })
            .open();
        open.show(SectionId::Rules);
        assert_eq!(open.text("rules-areas-grip-0", "visible"), "true");
        let key = open.painted_symbol("rules-areas-grip-0");
        let data = serde_json::from_str(&open.text("rules-controller", "data")).expect("the page data");
        assert!(art_keys(&data, "symbol", "grip").contains(&key));
    }

    /// The window draws the system theme's background, not a hardcoded light color: its
    /// color is what Kirigami reports for the background role on this system.
    fn qt_colors_come_from_kirigami_theme_not_hex() {
        let open = super::navigation_common::open();
        let probe = QmlProbe::write_file(
            "ThemeBackground.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport org.kde.kirigami as Kirigami\nQQC2.ApplicationWindow { objectName: \"theme-probe\"; width: 100; height: 100; visible: true; readonly property color systemBackground: Kirigami.Theme.backgroundColor }",
        );
        let theme = OpenWindow::builder().open_at(&probe.url);
        assert_eq!(
            open.text("preferences", "color"),
            theme.text("theme-probe", "systemBackground"),
            "the window background is the system theme role, not a hex literal"
        );
    }
}
