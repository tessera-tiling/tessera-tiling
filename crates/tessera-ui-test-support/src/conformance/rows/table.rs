// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::pages::about::{Action as A, anchor_of};

/// The search anchor the core About page gives the button of `action`.
pub(super) const fn anchor(action: A) -> &'static str {
    match anchor_of(action) {
        Some(anchor) => anchor,
        None => panic!("the About page names this action by an anchor"),
    }
}
pub(super) use crate::preferences::edit::ControlId as K;

fn row(anchor: &str, action: RowAction) -> PreferenceRow {
    PreferenceRow {
        anchor: anchor.to_owned(),
        action,
        drive: None,
        refused: None,
    }
}

fn toggle(anchor: &str, make: fn(bool) -> PreferencesChange) -> PreferenceRow {
    PreferenceRow {
        drive: Some(Drive::Toggle),
        ..row(anchor, RowAction::Persisted(Box::new(make)))
    }
}

fn persisted(anchor: &str, make: fn(bool) -> PreferencesChange) -> PreferenceRow {
    row(anchor, RowAction::Persisted(Box::new(make)))
}

fn session(anchor: &str, make: fn(bool) -> PreferencesChange) -> PreferenceRow {
    row(anchor, RowAction::Session(Box::new(make)))
}

fn rules(float_rules: &str, small_window_threshold: u32) -> RuleFields {
    RuleFields {
        float_rules: float_rules.to_owned(),
        include_rules: String::new(),
        exclude_rules: String::new(),
        small_window_threshold: Some(small_window_threshold),
    }
}

fn uniform(size: u32) -> Margins {
    Margins {
        top: size,
        right: size,
        bottom: size,
        left: size,
    }
}

/// Every row of every section of `SECTIONS`, with the action it requests.
pub fn preference_rows() -> Vec<PreferenceRow> {
    use PreferencesChange as C;

    let mut rows = vec![
        // General.
        toggle("spacing.window-margins", C::SetWindowMargins),
        PreferenceRow {
            refused: Some(C::SetMargins(Margins {
                top: 1,
                right: 2,
                bottom: 3,
                left: 4,
            })),
            ..persisted("spacing.margin-size", |b| {
                C::SetMargins(uniform(if b { 12 } else { 20 }))
            })
        },
        toggle(K::SmartMargins.id(), C::SetSmartWindowMargins),
        persisted("spacing.padding", |b| C::SetPadding(if b { 8 } else { 16 })),
        PreferenceRow {
            refused: Some(C::SetHudDuration(100)),
            ..persisted(K::HudDuration.id(), |b| {
                C::SetHudDuration(if b { 800 } else { 1500 })
            })
        },
        persisted(K::PaddingTop.id(), |b| C::SetPaddingSides {
            top: if b { 4 } else { 9 },
            right: 1,
            bottom: 2,
            left: 3,
        }),
        persisted(K::PaddingRight.id(), |b| C::SetPaddingSides {
            top: 1,
            right: if b { 4 } else { 9 },
            bottom: 2,
            left: 3,
        }),
        persisted(K::PaddingBottom.id(), |b| C::SetPaddingSides {
            top: 1,
            right: 2,
            bottom: if b { 4 } else { 9 },
            left: 3,
        }),
        persisted(K::PaddingLeft.id(), |b| C::SetPaddingSides {
            top: 1,
            right: 2,
            bottom: 3,
            left: if b { 4 } else { 9 },
        }),
        session(K::SessionScope.id(), |_| {
            C::SelectScope(ScopeChoice::AllOutputs)
        }),
        PreferenceRow {
            refused: Some(C::SelectScope(ScopeChoice::Output(
                "no-such-output".to_owned(),
            ))),
            ..session(K::SessionOutput.id(), |_| {
                C::SelectScope(ScopeChoice::AllOutputs)
            })
        },
        persisted(K::Arrangement.id(), |b| {
            C::SetArrangement(if b {
                ArrangementChoice::Shared
            } else {
                ArrangementChoice::IndependentPerOutput
            })
        }),
        persisted(K::MaxCount.id(), |b| {
            C::SetWindowMaxCount(if b { 9 } else { 12 })
        }),
        persisted(K::MinWidth.id(), |b| {
            C::SetWindowMinimumWidth(if b { 300 } else { 400 })
        }),
        persisted(K::MinHeight.id(), |b| {
            C::SetWindowMinimumHeight(if b { 200 } else { 300 })
        }),
        toggle(K::NewWindowsToMain.id(), C::SetNewWindowsToMain),
        toggle("session.follow-space", C::SetFollowSpaceThrownWindows),
        toggle("session.return-monitor", C::SetReturnMonitor),
        toggle(
            "session.workspace-auto-back-and-forth",
            C::SetWorkspaceAutoBackAndForth,
        ),
        row(
            "session.board",
            RowAction::ViewOnly(
                "shows every area with its layout and window count; reports no change",
            ),
        ),
        row(
            "session.window-search",
            RowAction::ViewOnly("filters the window list; reports no change"),
        ),
        row(
            "session.windows",
            RowAction::ViewOnly(
                "moves one window from its row; the move is a session command, not a preference",
            ),
        ),
        toggle(K::DisablePadding.id(), C::SetDisablePaddingOnBuiltinDisplay),
        persisted(K::SmartGaps.id(), |b| {
            C::SetSmartGaps(if b {
                tessera_settings::SmartGapsMode::SingleTiled
            } else {
                tessera_settings::SmartGapsMode::SingleOrZoomed
            })
        }),
        // The header switch: the same command the tray runs, saved as `tiling-enabled`.
        toggle(K::Tiling.id(), C::SetTilingEnabled),
        // The row says "show"; the saved key hides, so the variant inverts.
        toggle(K::ShowTrayIcon.id(), |on| C::SetHideMenuBarIcon(!on)),
        row(
            K::Autostart.id(),
            RowAction::ViewOnly(
                "changes the login autostart through the platform provider, never the configuration; preferences_flow covers it",
            ),
        ),
        toggle(K::NotifyNewVersion.id(), C::SetNotifyNewVersion),
        row(
            K::CheckNewVersion.id(),
            RowAction::Launches(C::CheckNewVersion),
        ),
        toggle(K::IgnoreMenuBar.id(), C::SetIgnoreMenuBar),
        toggle(K::LayoutHud.id(), C::SetEnablesLayoutHud),
        toggle(K::LayoutHudSpace.id(), C::SetEnablesLayoutHudOnSpaceChange),
        toggle(K::WindowCountHud.id(), C::SetEnablesWindowCountHud),
        row(
            K::TestNotification.id(),
            RowAction::Launches(C::TestNotification),
        ),
        persisted(K::NotificationStyle.id(), |b| {
            C::SetNotificationStyle(if b {
                NotificationStyle::Hud
            } else {
                NotificationStyle::System
            })
        }),
        persisted(K::UiStyle.id(), |b| {
            // Two names the configuration schema lists; the row needs two different saved values.
            C::SetUiStyle(UiStyle::new(if b { "gtk" } else { "adwaita" }))
        }),
        persisted(K::Language.id(), |b| {
            // `true` is applied first, so a walk ends on `en`, not `auto`.
            C::SetLanguage(if b { None } else { Some("en") })
        }),
        persisted(K::Theme.id(), |b| {
            C::SetTheme(if b {
                tessera_settings::ThemePreference::Dark
            } else {
                tessera_settings::ThemePreference::Light
            })
        }),
        toggle(K::AccentFollow.id(), C::SetAccentFollow),
        persisted(K::AccentColor.id(), |b| {
            C::SetAccentColor(if b { "#336699" } else { "#abcdef" }.to_owned())
        }),
        persisted(K::OverflowPolicy.id(), |b| {
            C::SetOverflowPolicy(if b {
                OverflowPolicy::Float
            } else {
                OverflowPolicy::Minimize
            })
        }),
        toggle(K::OverflowHudWarning.id(), C::SetOverflowHudWarning),
        // Layouts.
        PreferenceRow {
            refused: Some(C::SetWorkspaceOutputLayout {
                workspace: 0,
                output: "no-such-output".to_owned(),
                layout: LayoutId::Tall,
            }),
            ..row(
                "layouts.table",
                RowAction::ViewOnly(
                    "each cell sends its own change; covered by workspace_layouts::persistence",
                ),
            )
        },
        persisted("layouts.workspace-layouts", |b| C::SetWorkspaceLayout {
            workspace: 1,
            layout: if b { LayoutId::Tall } else { LayoutId::Wide },
        }),
        persisted("layouts.layout", |b| {
            C::SelectLayout(if b { LayoutId::Tall } else { LayoutId::Wide })
        }),
        row(
            K::MainPaneCount.id(),
            RowAction::MainPane(Box::new(|b| C::SetMainPaneCount(if b { 2 } else { 3 }))),
        ),
        row(
            K::MainPaneRatio.id(),
            RowAction::MainPane(Box::new(|b| C::SetMainPaneRatio(if b { 40 } else { 60 }))),
        ),
        PreferenceRow {
            drive: Some(Drive::Text {
                valid: "25".to_owned(),
                reject: "12x",
                error_id: "error-ui-window-resize-interval",
                recorded: false,
            }),
            ..persisted(K::ResizeInterval.id(), |b| {
                C::SetWindowResizeStep(if b { 25.0 } else { 10.0 })
            })
        },
        toggle("layouts.restore-layouts", C::SetRestoreLayoutsOnLaunch),
        toggle(K::LayoutSuggestions.id(), C::SetLayoutSuggestions),
        PreferenceRow {
            refused: Some(C::SetCenteredMaxWidth(10)),
            ..persisted(K::CenteredMaxWidth.id(), |b| {
                C::SetCenteredMaxWidth(if b { 50 } else { 70 })
            })
        },
        PreferenceRow {
            refused: Some(C::SetAdaptiveColumnMinWidth(50)),
            ..persisted(K::AdaptiveMinColumn.id(), |b| {
                C::SetAdaptiveColumnMinWidth(if b { 250 } else { 400 })
            })
        },
        row(
            "layouts.custom-layouts-folder",
            RowAction::Launches(C::OpenCustomLayoutsFolder),
        ),
        persisted("layouts.cycle", |b| {
            C::SetLayoutCycle(if b {
                vec![LayoutId::Tall, LayoutId::Wide]
            } else {
                vec![LayoutId::Tall]
            })
        }),
        persisted("layouts.available", |b| {
            C::SetLayoutCycle(if b {
                vec![LayoutId::Tall, LayoutId::Wide]
            } else {
                vec![LayoutId::Wide]
            })
        }),
        // Rules: what happens to the windows no rule names. The two mode
        // choices are one setting: the first is the mode on, the second off.
        persisted("rules.mode-tile", C::SetFloatingIsBlacklist),
        persisted("rules.mode-float", |b| C::SetFloatingIsBlacklist(!b)),
        persisted("rules.small-windows", |b| {
            C::SetRules(rules("one", if b { 400 } else { 0 }))
        }),
        persisted("rules.small-window-threshold", |b| {
            C::SetRules(rules("one", if b { 300 } else { 500 }))
        }),
        // The list itself changes nothing; its row verbs are tested on the page.
        row(
            "rules.list",
            RowAction::ViewOnly(
                "lists the rules; each row's edit and remove are tested on the page",
            ),
        ),
        // The first of three rules goes to the middle or to the end: two different orders.
        persisted("rules.area-order", |b| C::MoveWorkspaceAssignment {
            index: 0,
            to: if b { 1 } else { 2 },
        }),
        // Mouse.
        toggle("mouse.follows-focus", C::SetMouseFollowsFocus),
        toggle("mouse.focus-follows-mouse", C::SetFocusFollowsMouse),
        toggle(K::MouseSwapsWindows.id(), C::SetMouseSwapsWindows),
        toggle(K::MouseResizesWindows.id(), C::SetMouseResizesWindows),
        // Debug.
        toggle(K::DebugShowInfo.id(), C::SetDebugLayoutInfo),
        row(
            anchor(A::CopyReport),
            RowAction::ViewOnly("copies the report already shown; reports no change"),
        ),
        row(
            anchor(A::Refresh),
            RowAction::ViewOnly("reads the report again; reports no change"),
        ),
        row(
            anchor(A::ResetLayouts),
            RowAction::Launches(C::ResetLayouts),
        ),
        row(
            anchor(A::Relaunch),
            RowAction::ViewOnly("runs the relaunch-controller command; reports no change"),
        ),
        row(anchor(A::Quit), RowAction::Launches(C::Quit)),
        // About: read-only facts, the button that opens the Diagnostics section, and a copy of
        // the environment already shown.
        row(
            "about.version",
            RowAction::ViewOnly("shows the version; reports no change"),
        ),
        row(
            "about.license",
            RowAction::ViewOnly("shows the license; reports no change"),
        ),
        row(
            "about.interface",
            RowAction::ViewOnly("shows the interface provider; reports no change"),
        ),
        row(
            "about.session",
            RowAction::ViewOnly("shows the session type; reports no change"),
        ),
        row(
            "about.window-manager",
            RowAction::ViewOnly("shows the window manager; reports no change"),
        ),
        row(
            "about.language",
            RowAction::ViewOnly("shows the language in use; reports no change"),
        ),
        row(
            "about.copy",
            RowAction::ViewOnly("copies the about text; reports no change"),
        ),
        row(
            "about.license-view",
            RowAction::ViewOnly("opens the license dialog; reports no change"),
        ),
    ];

    // One entry per configurable shortcut; every row's two variants are
    // accelerators no other row uses, so no conflict rule can refuse them.
    assert!(
        ShortcutAction::ALL.len() <= 17,
        "more shortcuts than distinct F-keys"
    );
    for (index, shortcut) in ShortcutAction::ALL.into_iter().enumerate() {
        let accelerator =
            move |b: bool| format!("<Control><Alt><Shift>F{}", index + if b { 1 } else { 18 });
        let make = move |b: bool| PreferencesChange::SetShortcut {
            shortcut,
            accelerator: accelerator(b),
        };
        rows.push(PreferenceRow {
            anchor: format!("shortcuts.{}", shortcut.action_id()),
            action: RowAction::Persisted(Box::new(make)),
            drive: Some(Drive::Text {
                valid: accelerator(true),
                reject: "nope",
                error_id: "error-ui-shortcut-accelerator-invalid",
                recorded: true,
            }),
            refused: None,
        });
    }
    // Every other command of the page is one row of the table: `focus-screen-1`
    // stands for them all (each row runs on a fresh session, so F1 is free).
    let accelerator = move |b: bool| format!("<Control><Alt><Shift>F{}", if b { 1 } else { 18 });
    rows.push(PreferenceRow {
        anchor: "shortcuts.command".to_owned(),
        action: RowAction::Persisted(Box::new(move |b| PreferencesChange::SetCommandShortcut {
            command: "focus-screen-1".to_owned(),
            accelerator: accelerator(b),
        })),
        drive: Some(Drive::Text {
            valid: accelerator(true),
            reject: "nope",
            error_id: "error-ui-shortcut-accelerator-invalid",
            recorded: true,
        }),
        refused: None,
    });
    // The four base combinations are one row: `mod3` stands for them all.
    rows.push(PreferenceRow {
        refused: Some(C::SetModifierGroup {
            group: 1,
            modifiers: Vec::new(),
        }),
        ..persisted("shortcuts.modifier-group", |b| C::SetModifierGroup {
            group: 3,
            modifiers: if b {
                vec!["command".to_owned()]
            } else {
                vec!["command".to_owned(), "shift".to_owned()]
            },
        })
    });
    rows
}
