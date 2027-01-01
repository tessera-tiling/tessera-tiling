// SPDX-License-Identifier: GPL-3.0-or-later
//! Entry points offered by the running desk.
use tessera_app::wiring::{App, tray_model, tray_tree};
use tessera_core::actions;
use tessera_ui::tray::TrayAction;

pub fn cli(id: &str) -> String {
    let parsed = tessera_app::parse_args(["do", id]).unwrap_or_else(|e| panic!("do {id}: {e}"));
    let tessera_app::CliMode::Do { action } = parsed.mode else {
        panic!("do {id}")
    };
    assert_eq!(action, id);
    action
}

pub fn menu(app: &App) -> Vec<TrayAction> {
    let (_, tree) = tray_tree(&tray_model(app));
    tree.nodes()
        .filter(|n| n.enabled)
        .filter_map(|n| n.action.clone())
        .collect()
}

pub fn key(action: &TrayAction) -> Option<&'static str> {
    use actions::ids::*;
    Some(match action {
        TrayAction::ToggleTiling => TOGGLE_TILING,
        TrayAction::SelectLayout(layout) => {
            actions::layout_selection_definitions()
                .iter()
                .find(|d| d.layout == *layout)?
                .id
        }
        TrayAction::Reevaluate => REEVALUATE_WINDOWS,
        TrayAction::RestoreWindowPositions => RESTORE_WINDOW_POSITIONS,
        TrayAction::ArrangeAgain => ENABLE_TILING,
        TrayAction::Relaunch => RELAUNCH_CONTROLLER,
        TrayAction::ShowShortcuts => SHOW_SHORTCUTS,
        TrayAction::SelectCustomLayout(_)
        | TrayAction::OpenConfigFile
        | TrayAction::OpenPreferences
        | TrayAction::OpenWelcome
        | TrayAction::OpenPage(_)
        | TrayAction::AskIntegrationInstall
        | TrayAction::OpenPermissions
        | TrayAction::NewVersionNotes(_)
        | TrayAction::CopyReport
        | TrayAction::ResetLayouts
        | TrayAction::UseProfile(_)
        | TrayAction::SessionCard(_)
        | TrayAction::AnswerSwap { .. }
        | TrayAction::RestoreSession(_)
        | TrayAction::Quit => return None,
    })
}

use crate::harness::*;
use tessera_app::wiring::Input;
use tessera_backend::{BackendEvent, ShortcutAction, WindowId};
use tessera_core::WorkspaceId;
const CONFIG: &str = "layouts:\n  - tall\n  - wide\n  - bsp\n";

/// What has to happen first for the action to have something to do.
fn prelude(id: &str) -> &'static [&'static str] {
    match id {
        "select-tall-layout" => &["select-wide-layout"],
        "decrease-main" => &["increase-main"],
        "swap-main" | "focus-left" | "swap-left" => &["focus-cw"],
        "throw-space-left" | "throw-space-1" => &["throw-space-right"],
        "enable-tiling" => &["disable-tiling"],
        "decrease-window-max-count" => &["increase-window-max-count", "increase-window-max-count"],
        "toggle-scratchpad" => &["assign-scratchpad"],
        "focus-screen-1" | "throw-screen-1" | "swap-screen-1" => &["focus-screen-2"],
        "equalize-splits" => &["expand-main"],
        "flip-bsp-split" => &["cycle-layout-backward"],
        _ => &[],
    }
}

/// Whether the desktop of the test lacks what the action names, so that there is nothing to do.
pub fn has_no_target(id: &str) -> bool {
    use tessera_core::actions::{IndexedFamily, parse_indexed};
    match parse_indexed(id) {
        Some((IndexedFamily::ThrowSpace, space)) => space > 3,
        Some((_, screen)) => screen > 2,
        // `command1` to `command4` belong to a custom layout, which this build does not run.
        None => id.starts_with("command"),
    }
}

pub fn press(fx: &mut Fixture, id: &str) -> Vec<String> {
    let action = ShortcutAction::from_key(id).unwrap_or_else(|| panic!("{id} is no shortcut"));
    event(fx, BackendEvent::ShortcutTriggered(action))
}

/// Hands `event` to the session, lets two more ticks settle it, and returns what was shown. The
/// desktop then reports the window that took the focus, as a real one does.
pub fn event(fx: &mut Fixture, event: BackendEvent) -> Vec<String> {
    fx.shared.events.lock().unwrap().push(event);
    settle_action(fx)
}

pub fn settle_action(fx: &mut Fixture) -> Vec<String> {
    let mut shown = Vec::new();
    for _ in 0..3 {
        let handled = fx.session.handle(Input::Tick);
        handled.result.expect("a shortcut never fails the tick");
        shown.extend(handled.feedback.into_iter().map(|notice| notice.text));
        let focused = fx.shared.log.lock().unwrap().iter().rev().find_map(|line| {
            let id = line.strip_prefix("focus:")?.parse().ok()?;
            Some(WindowId::new(id))
        });
        if let (Some(focused), Some(inventory)) =
            (focused, fx.shared.inventory.lock().unwrap().as_mut())
            && inventory.active_window != Some(focused)
        {
            inventory.active_window = Some(focused);
            let event = BackendEvent::ActiveWindowChanged(Some(focused));
            fx.shared.events.lock().unwrap().push(event);
        }
    }
    shown
}

/// Three windows on one monitor and one on the other, two of the same application, each of
/// them focused once, on a desktop with three workspaces.
pub fn scene(id: &str) -> Fixture {
    scene_focusing("editor", id)
}

/// [`scene`] where the focused window is of the application `focused`.
pub fn scene_focusing(focused: &str, id: &str) -> Fixture {
    prepared(
        fixture_with(CONFIG, Some(inventory_with_window_four())),
        focused,
        id,
    )
}

pub fn on(platform: tessera_ui::Platform, id: &str, enabled: bool) -> Fixture {
    on_with(platform, id, enabled, |_| {})
}

pub fn on_with(
    platform: tessera_ui::Platform,
    id: &str,
    enabled: bool,
    setup: impl FnOnce(&mut Fixture),
) -> Fixture {
    let mut fx = fixture_on(platform, CONFIG);
    setup(&mut fx);
    let mut inventory = inventory_with_window_four();
    // Paused outputs have no placements. Give cardinal navigation a real
    // monitor edge to cross, as it already has on the right.
    if !enabled {
        let origin = match id {
            "focus-left" | "swap-left" => Some((-1000, 0)),
            "focus-up" | "swap-up" => Some((0, -800)),
            "focus-down" | "swap-down" => Some((0, 800)),
            _ => None,
        };
        if let Some((x, y)) = origin {
            let frame = rect(x, y, 1000, 800);
            inventory.outputs[1].frame = Some(frame);
            // The load read the area of the monitor at its first place.
            fx.shared.own_work_areas.lock().unwrap().clear();
            inventory.windows[2].frame = frame;
            inventory.windows[2].client = frame;
            inventory.screen = rect(
                x.min(0),
                y.min(0),
                1000 + x.unsigned_abs(),
                800 + y.unsigned_abs(),
            );
        }
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut fx = prepared(fx, "editor", id);
    if fx.session.state().policy.tiling_enabled != enabled {
        press(&mut fx, "toggle-tiling");
    }
    assert_eq!(
        fx.session.state().policy.tiling_enabled,
        enabled,
        "setup {id}"
    );
    fx.shared.take();
    fx
}

fn prepared(mut fx: Fixture, focused: &str, id: &str) -> Fixture {
    for (id, class) in [(1, focused), (2, "editor"), (3, "mail"), (4, "browser")] {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(id), app_metadata(class, class, class));
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Start).result.unwrap();
    for id in [2, 4, 1] {
        let id = WindowId::new(id);
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .active_window = Some(id);
        event(&mut fx, BackendEvent::ActiveWindowChanged(Some(id)));
    }
    for before in prelude(id) {
        press(&mut fx, before);
    }
    match id {
        // The desktop moved a window and told nobody.
        "reevaluate-windows" => {
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .windows[1]
                .frame = rect(20, 20, 600, 600);
        }
        // The user went to the second workspace.
        "select-previous-workspace" => {
            let second = WorkspaceId::new(1);
            *fx.shared.active_workspace.lock().unwrap() = second;
            let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
            inventory.workspace = second;
            *fx.shared.inventory.lock().unwrap() = Some(inventory);
            event(&mut fx, BackendEvent::WorkspaceChanged(second));
        }
        _ => {}
    }
    fx.shared.take();
    fx
}

/// Stable, observable parts of the engine and desktop, excluding clocks and notices.
pub fn effect(fx: &Fixture) -> String {
    let model = tessera_app::wiring::preferences_model(&fx.session);
    let inventory = fx.shared.inventory.lock().unwrap();
    let desktop = inventory.as_ref().unwrap();
    format!(
        "{:?}",
        (
            (
                &fx.session.state().policy,
                model.tiling_enabled,
                fx.session.state().zoomed_window,
                model.mouse.focus_follows_mouse
            ),
            model.selected_layout,
            model.arrangement,
            model.scope,
            model.main_pane_count,
            model.main_pane_ratio_percent,
            model.general.new_windows_to_main,
            model.general.window_max_count,
            (
                fx.session.relaunch_requested(),
                fx.session.panel_requested(),
            ),
            desktop.active_window,
            (
                desktop.workspace,
                fx.session
                    .state()
                    .areas
                    .iter()
                    .map(|(key, area)| (key, &area.rank, &area.bsp))
                    .collect::<Vec<_>>()
            ),
            desktop
                .windows
                .iter()
                .map(|w| (
                    w.frame,
                    &w.membership,
                    fx.session
                        .state()
                        .window(w.window)
                        .map(|window| window.is_floating())
                ))
                .collect::<Vec<_>>()
        )
    )
}

pub fn observed(
    fx: &mut Fixture,
    notices: Vec<String>,
) -> (String, Vec<String>, Vec<String>, Vec<u8>) {
    fx.write_scheduled_save();
    (
        effect(fx),
        notices,
        fx.shared.take(),
        std::fs::read(&fx.config).unwrap(),
    )
}

/// Each verified exception names its fixing change. Check both directions so
/// the exception expires as soon as the change lands.
#[derive(Default)]
pub struct Faults(std::collections::BTreeSet<String>);
impl Faults {
    pub fn record(&mut self, route: &str, id: &str) {
        self.0.insert(format!("{route} {id}"));
    }
    pub fn check(self, routes: &[&str], platform: tessera_ui::Platform, enabled: bool) {
        const KNOWN: &[(&str, tessera_ui::Platform, bool, &str)] = &[];
        let expected: std::collections::BTreeSet<_> = KNOWN
            .iter()
            .filter(|(fix, p, on, entry)| {
                assert!(fix.starts_with("fix-"));
                *p == platform
                    && *on == enabled
                    && routes.contains(&entry.split_whitespace().next().unwrap())
            })
            .map(|(_, _, _, entry)| entry.to_string())
            .collect();
        assert_eq!(self.0, expected, "{platform:?} tiling={enabled} {KNOWN:?}");
    }
}
