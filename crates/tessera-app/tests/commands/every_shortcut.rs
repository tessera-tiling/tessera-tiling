// SPDX-License-Identifier: GPL-3.0-or-later
//! Every action a chord can carry does something the user can notice: a request reaches a
//! window, a card appears, or the controller restarts. The session, the shortcut route and the
//! configuration are the real ones; only the desktop is a fake.

use rstest::rstest;
use tessera_app::wiring::Input;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, ShortcutAction, WindowId};

use tessera_ui::PreferencesChange;
use tessera_ui::tray::TrayAction;

use tessera_app_test_support::control_walk::actions::{
    event, has_no_target, press, scene, scene_focusing,
};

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

use tessera_app_test_support::control_walk::actions as routes;

#[test]
fn every_action_has_an_entry() {
    let ids = tessera_core::actions::action_ids();
    assert!(!ids.is_empty());
    for id in ids {
        assert!(ShortcutAction::from_key(&id).is_some(), "key {id}");
        routes::cli(&id);
    }
    for id in tessera_core::actions::RUNTIME_ACTION_IDS {
        routes::cli(id);
    }
    assert!(!routes::menu(&scene("").session).is_empty());
}

use tessera_ui::Platform;

#[rstest]
fn every_action_by_key(
    #[values(Platform::Linux, Platform::Windows, Platform::MacOs)] platform: Platform,
    #[values(true, false)] enabled: bool,
) {
    let mut faults = routes::Faults::default();
    let ids = tessera_core::actions::action_ids();
    assert!(!ids.is_empty());
    for id in ids {
        let mut fx = routes::on(platform, &id, enabled);
        let before = routes::observed(&mut fx, vec![]);
        let feedback = press(&mut fx, &id);
        if routes::observed(&mut fx, feedback) == before && !has_no_target(&id) {
            faults.record("key", &id);
        }
    }
    faults.check(&["key"], platform, enabled);
}

type Observed = (String, Vec<String>, Vec<String>, Vec<u8>);

/// The actions whose card repeats a state that the other routes answer or show themselves. The
/// menu announces a picked layout in its reply.
const CARD_ONLY_BY_KEY: &[&str] = &[
    "assign-scratchpad",
    "decrease-window-max-count",
    "disable-tiling",
    "enable-tiling",
    "increase-window-max-count",
    "select-tall-layout",
    "select-wide-layout",
    "toggle-new-windows-to-main",
    "toggle-presentation-mode",
    "toggle-tiling",
];

#[rstest]
fn every_action_from_menu_and_command(
    #[values(Platform::Linux, Platform::Windows, Platform::MacOs)] platform: Platform,
    #[values(true, false)] enabled: bool,
) {
    use tessera_app::wiring::Reply;
    let mut faults = routes::Faults::default();
    let drive = |id: &str, input: Input| {
        let mut fx = routes::on(platform, id, enabled);
        let handled = fx.session.handle(input);
        let mut notices: Vec<_> = handled.feedback.into_iter().map(|n| n.text).collect();
        notices.extend(routes::settle_action(&mut fx));
        (routes::observed(&mut fx, notices), handled.result)
    };
    let by_key = |id: &str| {
        let mut fx = routes::on(platform, id, enabled);
        let notices = press(&mut fx, id);
        routes::observed(&mut fx, notices)
    };
    // The card with the new state is for a key: a command answers, and the menu shows the state.
    let same = |id: &str, actual: Observed, mut expected: Observed| {
        if actual.1.is_empty() && CARD_ONLY_BY_KEY.contains(&id) {
            expected.1.clear();
        }
        if actual != expected {
            eprintln!("{id}:\n  found {actual:?}\n  by key {expected:?}");
        }
        actual == expected
    };
    let ids = tessera_core::actions::action_ids();
    assert!(!ids.is_empty());
    for id in ids {
        let (actual, answer) = drive(&id, Input::Action(routes::cli(&id)));
        let mut expected = by_key(&id);
        if !enabled && REARRANGEMENTS.contains(&id.as_str()) {
            assert_eq!(expected.1, ["Tiling paused"], "{id}");
            // The command line gets its result without the shortcut card.
            expected.1.clear();
        }
        if !same(&id, actual, expected) || (answer.is_err() && !has_no_target(&id)) {
            faults.record("do", &id);
        }
    }
    for id in tessera_core::actions::RUNTIME_ACTION_IDS {
        use tessera_core::actions::ids::*;
        let opposite = match *id {
            SCOPE_ALL_OUTPUTS => SCOPE_FOCUSED_OUTPUT,
            SCOPE_FOCUSED_SCREEN | SCOPE_FOCUSED_OUTPUT => SCOPE_ALL_OUTPUTS,
            ARRANGEMENT_SHARED => ARRANGEMENT_INDEPENDENT_PER_OUTPUT,
            ARRANGEMENT_INDEPENDENT_PER_OUTPUT => ARRANGEMENT_SHARED,
            _ => panic!("undriven runtime action {id}"),
        };
        let mut fx = routes::on(platform, "", enabled);
        fx.handle(Input::Action(routes::cli(opposite))).unwrap();
        routes::settle_action(&mut fx);
        let before = routes::effect(&fx);
        let answer = fx.handle(Input::Action(routes::cli(id)));
        routes::settle_action(&mut fx);
        assert_ne!(before, routes::effect(&fx), "do {id}");
        assert!(answer.is_ok(), "do {id}: {answer:?}");
    }
    let menu = routes::menu(&routes::on(platform, "", enabled).session);
    assert!(!menu.is_empty());
    for entry in menu {
        let key = routes::key(&entry);
        // Some layouts (including BSP) have no dedicated chord. The
        // announcement acknowledges selection. Verify the transition too.
        if let TrayAction::SelectLayout(layout) = &entry {
            let mut fx = routes::on(platform, key.unwrap_or_default(), enabled);
            let selected =
                |fx: &Fixture| tessera_app::wiring::preferences_model(&fx.session).selected_layout;
            if selected(&fx) == *layout {
                press(&mut fx, "cycle-layout-backward");
            }
            assert_ne!(selected(&fx), *layout);
            let answer = fx
                .session
                .handle(Input::Tray(entry.clone()))
                .result
                .unwrap();
            routes::settle_action(&mut fx);
            assert_eq!(selected(&fx), *layout);
            assert!(
                matches!(answer, Reply::Announce(tessera_app::wiring::Announcement::Layout(value)) if value == *layout)
            );
            if key.is_none() {
                continue;
            }
        }
        let (mut actual, reply) = drive(key.unwrap_or_default(), Input::Tray(entry.clone()));
        if let TrayAction::SelectLayout(layout) = &entry {
            // The menu picks as the page does: the file also names the layout of new workspaces.
            let line = format!("active-layout: {}\n", layout.key());
            let saved = String::from_utf8(actual.3).unwrap();
            assert!(saved.contains(&line), "tray {entry:?}: {saved}");
            actual.3 = saved.replace(&line, "").into_bytes();
        }
        let reply = reply.unwrap_or_else(|e| panic!("tray {entry:?}: {e}"));
        if let Some(id) = key {
            if !same(id, actual, by_key(id)) {
                faults.record("tray", id);
            }
        } else {
            let correct = match (&entry, &reply) {
                (TrayAction::OpenPreferences, Reply::OpenPage(_))
                | (TrayAction::OpenPermissions, Reply::OpenPermissions)
                | (TrayAction::Quit, Reply::Quit)
                | (TrayAction::ResetLayouts, Reply::ConfirmResetLayouts) => true,
                (TrayAction::CopyReport, Reply::CopyReport(text)) => !text.is_empty(),
                (TrayAction::OpenPage(a), Reply::OpenPage(b)) => a == b,
                // The desk has no profile, so the automatic choice is already in force.
                (TrayAction::UseProfile(None), Reply::Applied) => true,
                _ => false,
            };
            assert!(correct, "tray {entry:?}: {reply:?}");
        }
    }
    faults.check(&["do", "tray"], platform, enabled);
}

fn paused_pair(x: i32, y: i32) -> Fixture {
    let inventory = mouse::inventory_of(&[rect(400, 300, 200, 200), rect(x, y, 200, 200)], 1);
    let mut fx = fixture_with(
        "tiling-enabled: false\nfloat-small-windows: false\nmouse-follows-focus: false\n",
        Some(inventory),
    );
    fx.session.handle(Input::Start).result.unwrap();
    assert!(!fx.session.state().policy.tiling_enabled);
    fx.shared.take();
    fx
}

#[test]
fn paused_swap_at_the_edge_explains_why_nothing_moved() {
    let mut fx = paused_pair(700, 300);
    assert_eq!(cards(&mut fx, "swap-right"), "Tiling paused");
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));
    assert!(fx.shared.take().is_empty());
}

#[test]
fn paused_swap_to_another_monitor_moves_without_a_card() {
    let mut fx = scene("");
    press(&mut fx, "disable-tiling");
    fx.shared.take();
    assert_eq!(cards(&mut fx, "swap-right"), "");
    let moves = requested_frames(&fx.shared.take());
    assert!(
        moves.iter().any(|&(id, x, _, _, _)| id == 1 && x >= 1000),
        "{moves:?}"
    );
    assert!(moves.iter().all(|entry| entry.0 == 1));
}

#[derive(Clone, Copy, Debug)]
enum FocusState {
    TilingOff,
    AfterPausedSwap,
    FirstQuestion,
    BrokenSettings,
}

#[rstest]
#[case("focus-left", 100, 300)]
#[case("focus-right", 700, 300)]
#[case("focus-up", 400, 0)]
#[case("focus-down", 400, 600)]
fn paused_focus_only_requests_the_neighbour(
    #[case] id: &str,
    #[case] x: i32,
    #[case] y: i32,
    #[values(
        FocusState::TilingOff,
        FocusState::AfterPausedSwap,
        FocusState::FirstQuestion,
        FocusState::BrokenSettings
    )]
    state: FocusState,
) {
    use tessera_app::wiring::{App, StartupEnv, SystemClock};
    use tessera_backend::BackendRegistry;

    let mut fx = match state {
        FocusState::TilingOff => paused_pair(x, y),
        FocusState::AfterPausedSwap => {
            let mut fx = paused_pair(x, y);
            assert_eq!(cards(&mut fx, "swap-cw"), "Tiling paused");
            assert!(requested_frames(&fx.shared.take()).is_empty());
            fx
        }
        FocusState::FirstQuestion | FocusState::BrokenSettings => {
            let inventory =
                mouse::inventory_of(&[rect(400, 300, 200, 200), rect(x, y, 200, 200)], 1);
            let mut fx = if matches!(state, FocusState::FirstQuestion) {
                let mut fx = fixture_with("tiling-enabled: true\n", Some(inventory));
                std::fs::write(fx.config.with_file_name("welcome-pending"), []).unwrap();
                let mut env = StartupEnv::hermetic();
                env.detect_first_start(&fx.config, None);
                let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
                fx.session = App::load_with_registry_and_env(
                    fx.config.clone(),
                    "en",
                    &BackendRegistry::new().register(factory),
                    Box::new(SystemClock),
                    env,
                )
                .unwrap()
                .0;
                fx
            } else {
                fixture_with("window-max-count: ]\n", Some(inventory))
            };
            fx.session.handle(Input::Start).result.unwrap();
            fx.shared.take();
            fx
        }
    };
    let before = std::fs::read(&fx.config).unwrap();
    assert!(!fx.session.state().policy.tiling_enabled);
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));
    assert_eq!(cards(&mut fx, id), "");
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(2)));
    assert_eq!(fx.shared.take(), ["focus:2"]);
    assert!(!fx.session.state().policy.tiling_enabled);
    assert_eq!(std::fs::read(&fx.config).unwrap(), before);
    if matches!(state, FocusState::FirstQuestion) {
        assert!(fx.session.welcome().is_some());
        assert!(fx.config.with_file_name("welcome-pending").exists());
    }
    if matches!(state, FocusState::BrokenSettings) {
        assert_eq!(
            cards(&mut fx, "enable-tiling"),
            "Fix the file to change settings"
        );
    }
}

const REARRANGEMENTS: &[&str] = &[
    "swap-cw",
    "swap-ccw",
    "swap-main",
    "flip-bsp-split",
    "equalize-splits",
    "expand-main",
    "shrink-main",
    "increase-main",
    "decrease-main",
];

#[test]
fn resuming_uses_the_order_and_splits_chosen_while_paused() {
    for &id in REARRANGEMENTS {
        let mut fx = routes::on(Platform::Linux, id, false);
        let output = fx.session.state().focused_output().unwrap();
        press(&mut fx, id);
        assert!(requested_frames(&fx.shared.take()).is_empty(), "{id}");
        press(&mut fx, "enable-tiling");
        let resumed = fx.session.state();
        assert!(resumed.policy.tiling_enabled);
        let order = match id {
            "swap-cw" | "swap-main" => [2, 1, 4],
            "swap-ccw" => [4, 2, 1],
            _ => [1, 2, 4],
        };
        assert_eq!(
            resumed.tiled_window_ids(output),
            order.map(WindowId::new),
            "{id}"
        );

        let mut tiled = routes::on(Platform::Linux, id, true);
        let before = tiled.session.state().placements_for_output(output).unwrap();
        press(&mut tiled, id);
        let expected = tiled.session.state().placements_for_output(output).unwrap();
        assert_ne!(expected, before, "{id}");
        assert_eq!(
            resumed.placements_for_output(output).unwrap(),
            expected,
            "{id}"
        );
    }
}

#[rstest]
fn paused_rearrangements_explain_the_delay_once(
    #[values(Platform::Linux, Platform::Windows, Platform::MacOs)] platform: Platform,
) {
    for &id in REARRANGEMENTS {
        let mut fx = routes::on(platform, id, false);
        assert_eq!(press(&mut fx, id), ["Tiling paused"], "{id}");
        assert!(requested_frames(&fx.shared.take()).is_empty(), "{id}");
    }
}

#[test]
fn paused_shortcuts_with_a_visible_result_keep_their_own_feedback() {
    let mut fx = routes::on(Platform::Linux, "", false);
    assert_eq!(cards(&mut fx, "focus-cw"), "");
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(2)));
    assert_eq!(
        cards(&mut fx, "increase-window-max-count"),
        "Maximum windows: 1"
    );
}

#[test]
fn a_paused_command_reorders_without_shortcut_feedback() {
    let mut fx = routes::on(Platform::Linux, "", false);
    let command =
        tessera_core::actions::action_command_for("swap-cw", fx.session.state().focused_output())
            .unwrap();
    let handled = fx.session.handle(Input::Command(command));
    handled.result.unwrap();
    assert!(handled.feedback.is_empty());
    assert!(routes::settle_action(&mut fx).is_empty());
}
