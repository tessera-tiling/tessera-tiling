// SPDX-License-Identifier: GPL-3.0-or-later
//! Walks every control of every Preferences page over a session with two monitors, a layout per
//! workspace and per monitor, and stored splits. A control that has no effect fails here.
use std::collections::BTreeSet;

use tessera_app_test_support::assert_eq;
use tessera_app_test_support::control_walk::{Desk, Fault, walk};
use tessera_ui::Platform;
use tessera_ui::preferences::edit::ControlId;

const DESK: &str = include_str!("every_control/desk.yml");

/// The faults that are known, under the change that removes them. The fix of a fault removes its
/// lines from here; a fault that is not here fails the walk.
const KNOWN: &[(&str, &[(&str, Fault)])] = &[
    (
        "fix-about-debug-info-switch-shows-old-value",
        &[(
            "page:about/help/card/advanced/body/row:debug.show-info/control:debug.show-info",
            Fault::NotShown,
        )],
    ),
    (
        "fix-areas-card-layout-ignored-per-output",
        &[("page:session/board/card:0/layout", Fault::IdlePerMonitor)],
    ),
    (
        "fix-independent-per-output-switch-not-saved",
        &[
            (
                "page:layouts/where/form/row:session.arrangement/control",
                Fault::NotInForce,
            ),
            (
                "page:layouts/where/form/row:session.arrangement/control",
                Fault::NotSaved,
            ),
        ],
    ),
    (
        "fix-number-ends-that-tessera-does-not-apply",
        &[
            (
                "page:layouts/split/detail/main-area/row:session.main-pane-ratio",
                Fault::NotShown,
            ),
            (
                "page:layouts/split/detail/main-area/row:session.main-pane-ratio",
                Fault::NotShownAgain,
            ),
            (
                "page:layouts/split/detail/main-area/row:session.main-pane-ratio",
                Fault::NotSaved,
            ),
            (
                "page:rules/others/card/small-windows/threshold",
                Fault::NotShownAgain,
            ),
            (
                "page:rules/others/card/small-windows/threshold",
                Fault::NotSaved,
            ),
            (
                "page:rules/others/card/small-windows/threshold",
                Fault::NotInForce,
            ),
        ],
    ),
    (
        "fix-rule-editor-open-fullscreen-has-no-effect",
        &[(
            "preferences/window/dialog:rule-editor/then/open-fullscreen",
            Fault::Dead,
        )],
    ),
    (
        "fix-shortcuts-cheat-sheet-never-opens",
        &[("page:shortcuts/page-head/line/cheat-sheet", Fault::Dead)],
    ),
    (
        "fix-sizes-lost-at-restart-with-one-layout-for-every-area",
        &[
            (
                "page:layouts/where/table/row:tiling.layout/line:all/cell",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:layouts/where/form/row:workspaces.per-workspace-layouts/control",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:layouts/where/table/row:tiling.layout/line:A/cell",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:layouts/where/table/row:tiling.layout/line:B/cell",
                Fault::NotInForce,
            ),
        ],
    ),
    (
        "fix-spacing-screen-padding-ignored-per-output",
        &[
            (
                "page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:bottom-left/row:spacing.padding-bottom/control",
                Fault::IdlePerMonitor,
            ),
            (
                "page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:bottom-left/row:spacing.padding-left/control",
                Fault::IdlePerMonitor,
            ),
            (
                "page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:top-right/row:spacing.padding-right/control",
                Fault::IdlePerMonitor,
            ),
            (
                "page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:top-right/row:spacing.padding-top/control",
                Fault::IdlePerMonitor,
            ),
            (
                "page:spacing/group:ui-section-spacing-screen-edges/card/row:tiling.padding/control",
                Fault::IdlePerMonitor,
            ),
            (
                "per monitor: page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:bottom-left/row:spacing.padding-bottom/control",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:bottom-left/row:spacing.padding-left/control",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:top-right/row:spacing.padding-right/control",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:spacing/group:ui-section-spacing-screen-edges/card/row:padding-each-side/group:padding-sides/group:top-right/row:spacing.padding-top/control",
                Fault::NotInForce,
            ),
            (
                "per monitor: page:spacing/group:ui-section-spacing-screen-edges/card/row:tiling.padding/control",
                Fault::NotInForce,
            ),
        ],
    ),
];

/// The settings the walk finds no row for. The rules page draws its settings outside of rows, and
/// the walk drives them there; the desk of the walk does not offer the others.
const WITHOUT_A_ROW: &[ControlId] = &[
    ControlId::IgnoreMenuBar,
    ControlId::Look,
    ControlId::McpEnabled,
    ControlId::McpMode,
    ControlId::McpToolsScope,
    ControlId::OpenAutostartSettings,
    ControlId::OpenNotificationSettings,
    ControlId::RuleApplications,
    ControlId::RuleBlacklist,
    ControlId::RuleSmallThreshold,
    ControlId::RuleSmallWindows,
    ControlId::SessionOutput,
    ControlId::SessionScope,
    ControlId::Tiling,
    ControlId::UiStyle,
    ControlId::UiStyleRelaunch,
];

#[rstest::rstest]
#[case::macos(Platform::MacOs, &[ControlId::DisablePadding])]
#[case::linux(Platform::Linux, &[])]
#[case::windows(Platform::Windows, &[])]
fn every_control_has_the_effect_it_shows(
    #[case] platform: Platform,
    #[case] without_a_row: &[ControlId],
) {
    let found = walk(Desk::public(DESK, platform));

    let known: BTreeSet<(String, Fault)> = KNOWN
        .iter()
        .flat_map(|(_, faults)| *faults)
        .map(|(control, fault)| ((*control).to_owned(), *fault))
        .collect();
    assert_eq!(found.faults, known);

    let missing: BTreeSet<&str> = ControlId::ALL
        .iter()
        .map(|setting| setting.id())
        .filter(|setting| !found.settings.contains(setting))
        .collect();
    let expected = WITHOUT_A_ROW.iter().chain(without_a_row);
    assert_eq!(missing, expected.map(|setting| setting.id()).collect());
}
