// SPDX-License-Identifier: GPL-3.0-or-later
//! Every action a chord can carry does something the user can notice: a request reaches a
//! window, a card appears, or the controller restarts. The session, the shortcut route and the
//! configuration are the real ones; only the desktop is a fake.

use rstest::rstest;
use tessera_app::wiring::Input;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, ShortcutAction, WindowId};
use tessera_core::WorkspaceId;
use tessera_ui::PreferencesChange;
use tessera_ui::tray::TrayAction;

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
fn has_no_target(id: &str) -> bool {
    use tessera_core::actions::{IndexedFamily, parse_indexed};
    match parse_indexed(id) {
        Some((IndexedFamily::ThrowSpace, space)) => space > 3,
        Some((_, screen)) => screen > 2,
        // `command1` to `command4` belong to a custom layout, which this build does not run.
        None => id.starts_with("command"),
    }
}

fn press(fx: &mut Fixture, id: &str) -> Vec<String> {
    let action = ShortcutAction::from_key(id).unwrap_or_else(|| panic!("{id} is no shortcut"));
    event(fx, BackendEvent::ShortcutTriggered(action))
}

/// Hands `event` to the session, lets two more ticks settle it, and returns what was shown. The
/// desktop then reports the window that took the focus, as a real one does.
fn event(fx: &mut Fixture, event: BackendEvent) -> Vec<String> {
    fx.shared.events.lock().unwrap().push(event);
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
fn scene(id: &str) -> Fixture {
    scene_focusing("editor", id)
}

/// [`scene`] where the focused window is of the application `focused`.
fn scene_focusing(focused: &str, id: &str) -> Fixture {
    let mut fx = fixture_with(CONFIG, Some(inventory_with_window_four()));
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

#[test]
fn every_shortcut_gives_a_sign() {
    let silent: Vec<String> = tessera_core::actions::action_ids()
        .into_iter()
        .filter(|id| !has_no_target(id))
        .filter(|id| {
            let mut fx = scene(id);
            let shown = press(&mut fx, id);
            shown.is_empty()
                && fx.shared.take().is_empty()
                && !fx.session.relaunch_requested()
                && !fx.session.panel_requested()
        })
        .collect();
    assert_eq!(silent, [""; 0], "the actions without a sign");
}

/// The cards a press shows, one per line, without the marks that isolate a name in the text.
fn cards(fx: &mut Fixture, id: &str) -> String {
    press(fx, id)
        .join("\n")
        .replace(['\u{2068}', '\u{2069}'], "")
}

#[rstest]
#[case::tiling(&[
    ("toggle-tiling", "Tiling paused"),
    ("toggle-tiling", "Tiling resumed"),
    ("disable-tiling", "Tiling paused"),
    ("enable-tiling", "Tiling resumed"),
])]
#[case::new_windows(&[
    ("toggle-new-windows-to-main", "New windows open in the main pane: on"),
    ("toggle-new-windows-to-main", "New windows open in the main pane: off"),
])]
#[case::presentation_mode_silences_the_others(&[
    ("toggle-presentation-mode", "Presentation mode: on"),
    ("toggle-tiling", ""),
    ("toggle-presentation-mode", "Presentation mode: off"),
])]
#[case::rule(&[("save-focused-window-rule", "Rule saved for editor")])]
// Zero is no limit, so one press below 1 takes the limit away.
#[case::window_maximum(&[
    ("increase-window-max-count", "Maximum windows: 1"),
    ("increase-window-max-count", "Maximum windows: 2"),
    ("decrease-window-max-count", "Maximum windows: 1"),
    ("decrease-window-max-count", "Maximum windows: no limit"),
    ("decrease-window-max-count", "Maximum windows: no limit"),
])]
#[case::scratchpad(&[("assign-scratchpad", "Scratchpad window: editor")])]
fn a_shortcut_that_changes_a_setting_names_the_new_state(#[case] presses: &[(&str, &str)]) {
    let mut fx = scene("");
    for (id, expected) in presses {
        assert_eq!(cards(&mut fx, id), *expected, "{id}");
    }
}

#[test]
fn a_window_without_an_application_name_gets_no_rule_and_the_card_says_so() {
    let mut fx = scene_focusing("", "");
    assert_eq!(
        cards(&mut fx, "save-focused-window-rule"),
        "No rule saved: this window has no application name"
    );
}

/// The Preferences window and the tray show the state themselves.
#[rstest]
#[case::preferences(Input::Preferences(PreferencesChange::SetTilingEnabled(false)))]
#[case::tray(Input::Tray(TrayAction::ToggleTiling))]
fn tiling_switched_where_its_state_is_shown_needs_no_card(#[case] input: Input) {
    let mut fx = scene("");
    let handled = fx.session.handle(input);
    handled.result.expect("tiling is switched");
    assert!(!fx.session.state().policy.tiling_enabled);
    assert_eq!(handled.feedback, []);
}

/// [`scene`] after the focused window closed and the desktop focused no other one.
fn scene_without_focus(id: &str) -> Fixture {
    let mut fx = scene(id);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .active_window = None;
    event(&mut fx, BackendEvent::ActiveWindowChanged(None));
    fx.shared.take();
    fx
}

/// [`scene`] where Tessera organizes only the monitor that has not the focus.
fn scene_outside_the_scope(id: &str) -> Fixture {
    let mut fx = scene(id);
    for window in [3, 1] {
        let window = WindowId::new(window);
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .active_window = Some(window);
        event(&mut fx, BackendEvent::ActiveWindowChanged(Some(window)));
        if window == WindowId::new(3) {
            let scoped = fx
                .session
                .handle(Input::Action("scope-focused-output".into()));
            scoped.result.expect("the scope is the second monitor");
        }
    }
    fx.shared.take();
    fx
}

const NO_FOCUS: &str = "there is no active window to act on";
const OUTSIDE_SCOPE: &str = "Nothing changed: the monitor is outside the organization scope";

#[rstest]
#[case::no_window_has_the_focus(scene_without_focus, NO_FOCUS)]
#[case::the_monitor_is_outside_the_scope(scene_outside_the_scope, OUTSIDE_SCOPE)]
fn a_shortcut_without_a_target_gives_the_reason_once(
    #[case] scene: fn(&str) -> Fixture,
    #[case] reason: &str,
) {
    let mut without_sign = Vec::new();
    let mut reasons = 0;
    for id in tessera_core::actions::action_ids() {
        if has_no_target(&id) {
            continue;
        }
        let mut fx = scene(&id);
        let shown = press(&mut fx, &id);
        let requests = fx.shared.take();
        if shown.iter().any(|card| card == reason) {
            reasons += 1;
            assert_eq!((shown.len(), requests), (1, vec![]), "{id}");
        } else if shown.is_empty()
            && requests.is_empty()
            && !fx.session.relaunch_requested()
            && !fx.session.panel_requested()
        {
            without_sign.push(id);
        }
    }
    assert_eq!(without_sign, [""; 0], "the actions without a sign");
    assert!(reasons > 20, "only {reasons} shortcuts gave the reason");
}

/// The command arranges every monitor in the scope, so the focused one does not matter. Window 3
/// is alone on the monitor in the scope.
#[test]
fn reorganize_windows_answers_for_the_scope_when_the_focus_is_outside_it() {
    let mut fx = scene_outside_the_scope("reevaluate-windows");
    assert_eq!(
        cards(&mut fx, "reevaluate-windows"),
        "The windows are already in place"
    );
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[2]
        .frame = rect(20, 20, 600, 600);
    assert_eq!(cards(&mut fx, "reevaluate-windows"), "1 window in place");
}

#[rstest]
#[case::scratchpad_without_a_window("toggle-scratchpad", "No window in the scratchpad")]
// The window has the focus; there is only nothing on that side.
#[case::no_neighbour_on_that_side("focus-left", "")]
fn a_focused_window_is_never_reported_as_missing(#[case] id: &str, #[case] expected: &str) {
    let mut fx = scene("");
    assert_eq!(cards(&mut fx, id), expected);
}

#[test]
fn shortcuts_entry_and_shortcut_toggle_the_same_panel() {
    let mut fx = scene("show-shortcuts");
    fx.session
        .handle(Input::Tray(TrayAction::ShowShortcuts))
        .result
        .unwrap();
    assert!(fx.session.panel_requested());
    press(&mut fx, "show-shortcuts");
    assert!(!fx.session.panel_requested());
    fx.session
        .handle(Input::Action("show-shortcuts".into()))
        .result
        .unwrap();
    assert!(fx.session.panel_requested());
    press(&mut fx, "cycle-layout");
    assert!(!fx.session.panel_requested());
}

#[test]
fn shortcuts_panel_page_and_action_leave_the_desktop_alone() {
    let mut fx = scene("show-shortcuts");
    let _ = fx.shared.take();
    fx.session
        .handle(Input::Preferences(PreferencesChange::ShowShortcuts))
        .result
        .unwrap();
    assert!(fx.session.panel_requested());
    fx.session
        .handle(Input::Action("show-shortcuts".into()))
        .result
        .unwrap();
    assert!(!fx.session.panel_requested());
    assert!(fx.shared.take().is_empty());
}

#[test]
fn first_arrangement_one_notice_for_a_fresh_desktop() {
    let mut fx = fixture_with(CONFIG, Some(inventory_with_window_four()));
    let marker = fx.config.with_file_name("first-arrangement-notice");
    std::fs::write(&marker, []).unwrap();
    fx.session.handle(Input::Start).result.unwrap();
    let mut feedback = vec![];
    for _ in 0..3 {
        let handled = fx.session.handle(Input::Tick);
        handled.result.unwrap();
        feedback.extend(handled.feedback.into_iter().map(|n| n.text));
    }
    assert!(!marker.exists());
    let notices = feedback
        .iter()
        .filter(|text| text.contains("Your windows are arranged"))
        .collect::<Vec<_>>();
    assert_eq!(notices.len(), 1);
    assert!(notices[0].contains('/'));
}

#[test]
fn first_arrangement_with_a_removed_binding_keeps_the_way_back() {
    let mut fx = fixture_with(
        "layouts: [tall]\nshow-shortcuts: false\n",
        Some(inventory_with_window_four()),
    );
    let marker = fx.config.with_file_name("first-arrangement-notice");
    std::fs::write(&marker, []).unwrap();
    fx.session.handle(Input::Start).result.unwrap();
    let mut count = 0;
    for _ in 0..3 {
        let handled = fx.session.handle(Input::Tick);
        handled.result.unwrap();
        for notice in handled
            .feedback
            .iter()
            .filter(|n| n.text.contains("Your windows are arranged"))
        {
            assert!(notice.actions.is_some() || notice.text.contains("Put my windows back"));
            assert!(!notice.text.contains("All shortcuts"));
            count += 1;
        }
    }
    assert_eq!(count, 1);
    assert!(!marker.exists());
}

#[test]
fn shortcuts_panel_transient_focus_loss_keeps_the_former_client() {
    let mut fx = scene("show-shortcuts");
    let active = fx.session.state().active_window();
    assert!(active.is_some());
    let count = fx.session.state().tiled_window_count();
    let _ = fx.shared.take();
    press(&mut fx, "show-shortcuts");
    assert!(fx.session.panel_requested());
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .active_window = None;
    event(&mut fx, BackendEvent::ActiveWindowChanged(None));
    assert_eq!(fx.session.state().active_window(), active);
    assert_eq!(fx.session.state().tiled_window_count(), count);
    assert!(fx.shared.take().is_empty());
    press(&mut fx, "show-shortcuts");
    assert!(!fx.session.panel_requested());
    assert_eq!(fx.session.state().active_window(), active);
}

#[test]
fn put_windows_back_has_one_shortcut_notice_unless_presenting() {
    let mut fx = scene("restore-window-positions");
    assert_eq!(press(&mut fx, "restore-window-positions").len(), 1);
    press(&mut fx, "toggle-presentation-mode");
    assert!(press(&mut fx, "restore-window-positions").is_empty());
}
