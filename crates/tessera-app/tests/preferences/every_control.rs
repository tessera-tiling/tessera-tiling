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
const KNOWN: &[(&str, &[(&str, Fault)])] = &[];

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

#[test]
fn undo_every_control_in_a_temporary_home() {
    let checked = tessera_app_test_support::control_walk::undo_every_control(Desk::public(
        DESK,
        Platform::Linux,
    ));
    assert!(checked.contains(ControlId::TilingGap.id()), "{checked:?}");
}

#[test]
fn restore_desk() {
    tessera_app_test_support::control_walk::restore_desk(Desk::public(DESK, Platform::Linux));
}

#[test]
fn undo_preserves_unread_edit() {
    tessera_app_test_support::control_walk::undo_preserves_unread_edit(Desk::public(
        DESK,
        Platform::Linux,
    ));
}
