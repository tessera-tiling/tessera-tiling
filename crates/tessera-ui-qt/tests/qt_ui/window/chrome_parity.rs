// SPDX-License-Identifier: GPL-3.0-or-later
//! The chrome shows and the core declares: the organization switch sits in the
//! window's title bar (not in the page), and the reorderable rule row draws the six-dot
//! handle the core declares as `grip`.

use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, art_keys};
use tessera_ui::SectionId;
use tessera_ui::preferences::WorkspaceAssignmentRow;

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
