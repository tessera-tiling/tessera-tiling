// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn toggle_focus_follows_mouse_gates_pointer_driven_focus() {
    let mut fx = fixture(CONFIG);
    let hover = BackendEvent::PointerEntered(WindowId::new(2));

    // Disabled by default: hover never steals focus.
    fx.push_event(hover);
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(!fx.shared.take().iter().any(|entry| entry == "focus:2"));

    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleFocusFollowsMouse,
    ))
    .map(drop)
    .unwrap();
    assert!(fx.session.state().policy.focus_follows_mouse);

    fx.push_event(hover);
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.shared.take().iter().any(|entry| entry == "focus:2"));

    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleFocusFollowsMouse,
    ))
    .map(drop)
    .unwrap();
    assert!(!fx.session.state().policy.focus_follows_mouse);
}

#[test]
fn user_toggle_float_survives_reobservation_and_is_removed_when_window_closes() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    assert!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );

    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );

    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|info| info.window != WindowId::new(1));
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(1)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.state().window(WindowId::new(1)).is_none());

    inventory
        .windows
        .push(window(1, SCREEN_A, rect(0, 0, 500, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(1)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );
}

/// Regression: a float toggle from a command or a chord must
/// survive every later observation, and toggling back must return the window
/// to the tiling and keep it there.
#[test]
fn toggle_float_by_command_and_shortcut_persists_across_repeated_observation() {
    let mut fx = fixture(CONFIG);
    let window = WindowId::new(1);
    let is_floating = |session: &App| session.state().window(window).unwrap().is_floating();
    // Any backend event forces an observation; the window set stays unchanged.
    let observe_cycles = |fx: &mut Fixture, cycles: usize| {
        for _ in 0..cycles {
            fx.shared
                .events
                .lock()
                .unwrap()
                .push(BackendEvent::WindowAppeared(window));
            fx.session.handle(Input::Tick).result.unwrap();
        }
    };

    assert!(!is_floating(&fx.session));

    // Float by command, then survive repeated observation. Floating, the
    // window is moved away from its tile, so returning to the tiling has a
    // frame to send: an already observed frame is not requested.
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    assert!(is_floating(&fx.session));
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(100, 100, 600, 600);
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    observe_cycles(&mut fx, 3);
    assert!(
        is_floating(&fx.session),
        "command float reverted on observe"
    );

    // Tile again by chord, then survive repeated observation.
    fx.shared.take();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ShortcutTriggered(ShortcutAction::ToggleFloat));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(!is_floating(&fx.session));
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry.starts_with("geometry:1:")),
        "returning to tiling must place the window"
    );
    observe_cycles(&mut fx, 3);
    assert!(
        !is_floating(&fx.session),
        "chord tiling reverted to floating on observe"
    );
    let output = fx.session.state().window(window).unwrap().output();
    assert!(
        fx.session
            .state()
            .tiled_window_ids(output)
            .contains(&window),
        "window must stay in the tiling after observation"
    );
}

#[test]
fn disappeared_focused_window_during_pointer_focus_is_nonfatal() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleFocusFollowsMouse,
    ))
    .map(drop)
    .unwrap();
    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|info| info.window != WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    *fx.shared.faults.fail_focus.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::PointerEntered(WindowId::new(2)));

    assert!(fx.session.handle(Input::Tick).result.is_ok());
    assert!(fx.session.state().window(WindowId::new(2)).is_none());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(2)));
    assert!(fx.session.handle(Input::Tick).result.is_ok());
}

/// A chord the user can press with nothing to act on (main pane already at 1)
/// is refused for that press only: the tick stays Ok, so it never feeds the
/// backend failure streak, and the session keeps working.
#[test]
fn shortcut_refused_by_the_core_does_not_fail_the_tick() {
    let mut fx = fixture(CONFIG);
    for _ in 0..3 {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::ShortcutTriggered(
                ShortcutAction::DecreaseMain,
            ));
        fx.session
            .handle(Input::Tick)
            .result
            .expect("a refused shortcut is not a backend failure");
    }
}

fn press(fx: &mut Fixture, action: ShortcutAction) -> tessera_app::wiring::Handled {
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ShortcutTriggered(action));
    fx.session.handle(Input::Tick)
}

/// Presses `action` on three ticks; a refused press must leave each Ok.
fn assert_refused_press_keeps_ticks_ok(fx: &mut Fixture, action: ShortcutAction) {
    for _ in 0..3 {
        press(fx, action)
            .result
            .expect("a refused shortcut is not a backend failure");
    }
}

/// `throw-space-9` on a 3-workspace desktop: `InvalidWorkspace`, the user's pick.
#[test]
fn throw_space_beyond_the_desktop_does_not_fail_the_tick() {
    let mut fx = fixture(CONFIG);
    assert_refused_press_keeps_ticks_ok(&mut fx, ShortcutAction::ThrowToWorkspace(9));
}

/// A key that moves the focus to an output with no window: it is refused, and the user reads why.
#[test]
fn focus_screen_on_an_output_without_windows_is_refused_with_its_reason() {
    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|info| info.output == Some(SCREEN_A));
    let mut fx = fixture_with(CONFIG, Some(inventory));
    assert_refused_press_keeps_ticks_ok(&mut fx, ShortcutAction::FocusOutput(2));

    let handled = press(&mut fx, ShortcutAction::FocusOutput(2));
    let shown: Vec<&str> = handled.feedback.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(shown, ["that monitor has no window to focus"]);
}

/// GNOME keeps the windows of a second monitor on every workspace: the key is refused with that
/// reason, and the active workspace stays.
#[test]
fn a_window_that_no_workspace_can_take_stays_and_the_user_reads_why() {
    let mut fx = fixture(CONFIG);
    fx.shared
        .spanning
        .lock()
        .unwrap()
        .extend([SCREEN_A, SCREEN_B]);
    fx.push_event(BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    fx.shared.take();

    let before = fx.session.state().workspace;
    let handled = press(&mut fx, ShortcutAction::ThrowToWorkspace(2));

    handled
        .result
        .expect("a refused shortcut is not a backend failure");
    assert_eq!(fx.session.state().workspace, before);
    let shown: Vec<&str> = handled.feedback.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        shown,
        ["this monitor shows the same windows on every workspace, so the window stays here"]
    );
    let asked = fx.shared.take().into_iter();
    let asked: Vec<_> = asked
        .filter(|entry| entry.starts_with("workspace:") || entry.starts_with("activate:"))
        .collect();
    assert_eq!(asked, Vec::<String>::new());
}

#[test]
fn a_workspace_command_on_a_spanning_monitor_returns_the_reason_without_moving() {
    let mut fx = fixture(CONFIG);
    fx.shared.spanning.lock().unwrap().insert(SCREEN_A);
    fx.push_event(BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    fx.shared.take();
    let before = fx.session.state().workspace;

    let error = fx
        .handle(Input::Command(Command::ThrowWorkspace(
            WorkspaceTarget::Right,
        )))
        .map(drop)
        .unwrap_err();

    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_COMMAND_MONITOR_WITHOUT_WORKSPACES
    );
    assert_eq!(fx.session.state().workspace, before);
    assert!(fx.shared.take().is_empty());
}

/// "Sticky window" on a desktop without that feature is refused the same way.
#[test]
fn a_key_the_desktop_does_not_support_is_refused_with_its_reason() {
    let mut fx = fixture(CONFIG);
    *fx.shared.faults.hide_sticky.lock().unwrap() = true;
    assert_refused_press_keeps_ticks_ok(&mut fx, ShortcutAction::ToggleSticky);

    let handled = press(&mut fx, ShortcutAction::ToggleSticky);
    let reason = tessera_i18n::Localizer::with_locale("en").text(message_ids::BACKEND_UNSUPPORTED);
    assert!(
        handled
            .feedback
            .iter()
            .any(|notice| notice.text.starts_with(&reason)),
        "{:?}",
        handled.feedback
    );
}

/// `focus-screen-9` with two outputs: `InvalidScreenIndex`.
#[test]
fn focus_screen_beyond_the_outputs_does_not_fail_the_tick() {
    let mut fx = fixture(CONFIG);
    assert_refused_press_keeps_ticks_ok(&mut fx, ShortcutAction::FocusOutput(9));
}

/// A desktop reporting no workspaces: `throw-space-1` hits `WorkspaceTopologyUnavailable`.
#[test]
fn throw_space_without_workspace_topology_does_not_fail_the_tick() {
    let mut fx = fixture(CONFIG);
    let mut inventory = snapshot();
    inventory.workspaces.clear();
    inventory.workspace_names.clear();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(0)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.state().workspace_count(), None);
    assert_refused_press_keeps_ticks_ok(&mut fx, ShortcutAction::ThrowToWorkspace(1));
}

/// Shutdown must hand every window back the frame it had before tiling, not
/// the arrangement the layout left behind.
#[test]
fn restore_initial_geometry_puts_windows_back_at_their_original_frames() {
    // The padding keeps the only window of the second monitor off its first frame too.
    let mut fx = fixture(&format!("{CONFIG}screen-padding-top: 32\n"));
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();

    // The window manager now reports windows 1 and 2 at tiled frames, not
    // the ones they had when the session first saw them, and window 3 away
    // from its own: a window already at its first frame gets no request.
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(200, 200, 300, 300);
    inventory.windows[1].frame = rect(0, 400, 1000, 400);
    inventory.windows[2].frame = rect(1100, 100, 800, 600);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: rect(200, 200, 300, 300),
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "geometry:1:0,0,500x800"));
    assert!(log.iter().any(|entry| entry == "geometry:2:500,0,500x800"));
    let original_third = log
        .iter()
        .any(|entry| entry == "geometry:3:1000,0,1000x800");
    assert!(original_third);
    let frames = |desktop: &tessera_backend::Snapshot| -> Vec<_> {
        desktop.windows.iter().map(|window| window.frame).collect()
    };
    let shown = fx.shared.inventory.lock().unwrap();
    assert_eq!(frames(shown.as_ref().unwrap()), frames(&snapshot()));
}

/// A late window keeps the frame it had before its first tile.
#[test]
fn restore_initial_geometry_includes_windows_that_appeared_later() {
    let mut fx = fixture(&format!("{CONFIG}float-small-windows: false\n"));
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(300, 300, 200, 200)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.session.handle(Input::Tick).result.unwrap();
    // It moved since: a window already at its first frame gets no request.
    inventory.windows[3].frame = rect(350, 320, 200, 200);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    let log = fx.shared.take();
    let restored = log
        .iter()
        .any(|entry| entry == "geometry:4:300,300,200x200");
    assert!(restored);
}

#[test]
fn shutdown_without_registration_never_requests_a_release() {
    for start_without_hotkeys in [false, true] {
        let mut fx = fixture(CONFIG);
        if start_without_hotkeys {
            *fx.shared.faults.hide_hotkeys.lock().unwrap() = true;
            fx.session.handle(Input::Start).result.unwrap();
        }
        assert_eq!(
            fx.session.handle(Input::Shutdown).result,
            Ok(tessera_app::wiring::Reply::Applied)
        );
        assert_eq!(
            fx.shared
                .take()
                .iter()
                .filter(|entry| *entry == "shortcuts:unregister")
                .count(),
            0
        );
    }
}

/// Shutdown must unregister shortcut bindings from the backend so keys are
/// released when Tessera exits.
#[test]
fn unregister_shortcuts_releases_bindings_on_the_backend() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    fx.shared.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    let log = fx.shared.take();
    assert!(log.contains(&"shortcuts:unregister".to_owned()));
}

#[test]
fn unregister_shortcuts_failure_returns_backend_error() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    *fx.shared.faults.fail_shortcut_unregister.lock().unwrap() = true;

    let error = fx.session.handle(Input::Shutdown).result.unwrap_err();
    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(
        error
            .detail()
            .unwrap()
            .contains("mock unregistration failure")
    );
}

/// A backend that started and later fails is a runtime failure: the message
/// must not claim the backend could not be initialized.
#[test]
fn a_runtime_backend_failure_does_not_say_the_backend_could_not_start() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    *fx.shared.faults.fail_shortcut_unregister.lock().unwrap() = true;

    let error = fx.session.handle(Input::Shutdown).result.unwrap_err();

    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let rendered = error.render(&localizer);
        let start_up = localizer.text(message_ids::BACKEND);
        let runtime = localizer.text(message_ids::OPERATION_REQUEST_FAILED);
        assert!(!rendered.contains(&start_up), "{locale}: {rendered}");
        assert!(rendered.starts_with(&runtime), "{locale}: {rendered}");
        assert!(
            rendered.contains("mock unregistration failure"),
            "{rendered}"
        );
    }
}

/// The controller quits and re-executes itself when it sees the request, so
/// reading it must not clear it: every read until then says yes.
#[test]
fn relaunch_is_a_request_that_reading_does_not_clear() {
    let mut fx = fixture(CONFIG);
    assert!(!fx.session.relaunch_requested());

    fx.session
        .handle(Input::Action("relaunch-controller".into()))
        .result
        .unwrap();

    assert!(fx.session.relaunch_requested());
    assert!(fx.session.relaunch_requested());
}

#[test]
fn diagnostics_relaunch_requests_controller_restart() {
    let mut fx = fixture(CONFIG);
    fx.session
        .handle(Input::Preferences(
            tessera_ui::preferences::PreferencesChange::Relaunch,
        ))
        .result
        .unwrap();
    assert!(fx.session.relaunch_requested());
}

/// The shortcut, a GAction, the tray and the Diagnostics page all request the
/// relaunch on every platform, macOS included, and
/// none refuses it.
#[test]
fn every_relaunch_path_requests_the_relaunch() {
    for input in [
        Input::Tick,
        Input::Action("relaunch-controller".into()),
        Input::Tray(tessera_ui::tray::TrayAction::Relaunch),
        Input::Preferences(PreferencesChange::Relaunch),
    ] {
        let mut fx = fixture(CONFIG);
        fx.session.drain_feedback();
        if input == Input::Tick {
            fx.shared
                .events
                .lock()
                .unwrap()
                .push(BackendEvent::ShortcutTriggered(
                    ShortcutAction::RelaunchController,
                ));
        }
        let handled = fx.session.handle(input.clone());
        assert!(handled.result.is_ok(), "{input:?}: {:?}", handled.result);
        assert!(
            fx.session.relaunch_requested(),
            "{input:?}: {:?}",
            handled.feedback
        );
    }
}

#[test]
fn window_max_count_commands_change_the_cap_and_retile() {
    let mut fx = fixture_off_plan(CONFIG);

    fx.handle(tessera_app::wiring::Input::Command(
        Command::IncreaseWindowMaxCount,
    ))
    .map(drop)
    .unwrap();
    assert_eq!(fx.session.state().policy.window_max_count, 1);
    // Only one tiled window remains on output A, so only it is placed there.
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry.starts_with("geometry:1:")));
    assert!(!log.iter().any(|entry| entry.starts_with("geometry:2:")));

    fx.handle(tessera_app::wiring::Input::Command(
        Command::DecreaseWindowMaxCount,
    ))
    .map(drop)
    .unwrap();
    assert_eq!(fx.session.state().policy.window_max_count, 0);
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry.starts_with("geometry:2:"))
    );
}

/// Windows 4 and 5 open next to windows 1 to 3 on output A, under
/// `window-max-count: 3`. Opening them re-tiles without minimizing: the core
/// applies the limit with the next command, so the minimize is not ordered
/// while the session loads.
fn two_windows_open_over_a_limit_of_three() -> Fixture {
    let mut custom = snapshot();
    custom.windows = (1..=3)
        .map(|id| window(id, SCREEN_A, rect(0, 0, 500, 800)))
        .collect();
    let config = "layouts:\n  - tall\nwindow-max-count: 3\n";
    let mut fx = fixture_with(config, Some(custom.clone()));
    for id in [4, 5] {
        custom
            .windows
            .push(window(id, SCREEN_A, rect(0, 0, 500, 800)));
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowAppeared(WindowId::new(id)));
    }
    *fx.shared.inventory.lock().unwrap() = Some(custom);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();
    fx
}

#[test]
fn window_limit_overflow_minimizes_through_the_backend_geometry_facet() {
    let mut fx = two_windows_open_over_a_limit_of_three();

    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Tall,
    )))
    .map(drop)
    .unwrap();

    // Overflow windows (2 and 3) are iconified by the backend, never reported as success by a no-op.
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "minimize:2"));
    assert!(log.iter().any(|entry| entry == "minimize:3"));
    assert!(!log.iter().any(|entry| entry == "minimize:1"));
}

#[test]
fn refused_minimize_surfaces_as_a_backend_error_instead_of_success() {
    let mut fx = two_windows_open_over_a_limit_of_three();
    *fx.shared.faults.fail_minimize.lock().unwrap() = true;

    let error = fx
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            tessera_core::layout::LayoutId::Tall,
        )))
        .map(drop)
        .unwrap_err();

    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(error.detail().unwrap().contains("mock iconify refused"));
}

#[test]
fn window_max_count_with_five_windows_emits_minimize_and_places_only_limit() {
    let mut custom = snapshot();
    custom.windows = vec![
        window(1, SCREEN_A, off_plan_frame()),
        window(2, SCREEN_A, off_plan_frame()),
        window(3, SCREEN_A, off_plan_frame()),
        window(4, SCREEN_A, off_plan_frame()),
        window(5, SCREEN_A, off_plan_frame()),
    ];
    let config = "layouts:\n  - tall\nwindow-max-count: 3\n";
    let mut fx = fixture_with(config, Some(custom));
    fx.windows_went_back();
    let clock = fx.manual_clock();

    // When the session started, window-max-count was 3.
    // In default new-windows-to-main: false, main pane (1) is pinned, windows 2 and 3 are minimized,
    // and windows 1, 4, 5 are tiled.
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Tall,
    )))
    .map(drop)
    .unwrap();
    // The same layout again sends nothing new, but the next inventory
    // contradicts the frames, so the conciliator sends them again.
    fx.session.handle(Input::Tick).result.unwrap();

    let log = fx.shared.take();
    // Windows 1, 4, 5 received geometry placements
    assert!(log.iter().any(|entry| entry.starts_with("geometry:1:")));
    assert!(log.iter().any(|entry| entry.starts_with("geometry:4:")));
    assert!(log.iter().any(|entry| entry.starts_with("geometry:5:")));
    // Minimized windows 2 and 3 received NO geometry placements
    assert!(!log.iter().any(|entry| entry.starts_with("geometry:2:")));
    assert!(!log.iter().any(|entry| entry.starts_with("geometry:3:")));

    // The fake window manager never iconifies windows 2 and 3: the
    // conciliator retries, then gives up, and from the next observation on
    // they count as open windows again.
    for _ in 0..3 {
        clock.advance(tessera_core::conciliation::RetryPolicy::default().settle_timeout);
        fx.session.handle(Input::Tick).result.unwrap();
    }
    fx.shared.take();

    // Now decrease max count to 0 (unlimited)
    apply_change(&mut fx.session, PreferencesChange::SetWindowMaxCount(0)).unwrap();
    let mut log_unlimited = fx.shared.take();
    // Windows 5 and 4 make room first, so 2 and 3 follow in later ticks.
    for _ in 0..3 {
        clock.advance(tessera_core::conciliation::RetryPolicy::default().settle_timeout);
        fx.session.handle(Input::Tick).result.unwrap();
        log_unlimited.extend(fx.shared.take());
    }
    // All 5 windows are now tiled and placed. Window 1 keeps the main pane
    // and is at its frame, so the conciliator does not send it again.
    let output = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .output();
    let tiled: Vec<u64> = fx
        .session
        .state()
        .placements_for_output(output)
        .unwrap()
        .iter()
        .map(|placement| placement.window.raw())
        .collect();
    assert_eq!(tiled, vec![1, 2, 3, 4, 5]);
    assert!(
        !log_unlimited
            .iter()
            .any(|entry| entry.starts_with("geometry:1:"))
    );
    assert!(
        log_unlimited
            .iter()
            .any(|entry| entry.starts_with("geometry:2:"))
    );
    assert!(
        log_unlimited
            .iter()
            .any(|entry| entry.starts_with("geometry:3:"))
    );
    assert!(
        log_unlimited
            .iter()
            .any(|entry| entry.starts_with("geometry:4:"))
    );
    assert!(
        log_unlimited
            .iter()
            .any(|entry| entry.starts_with("geometry:5:"))
    );
}

#[test]
fn toggle_new_windows_to_main_flips_the_policy() {
    let mut fx = fixture(CONFIG);
    assert!(!fx.session.state().policy.new_windows_to_main);

    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleNewWindowsToMain,
    ))
    .map(drop)
    .unwrap();
    assert!(fx.session.state().policy.new_windows_to_main);

    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleNewWindowsToMain,
    ))
    .map(drop)
    .unwrap();
    assert!(!fx.session.state().policy.new_windows_to_main);
}

#[test]
fn bound_toggle_new_windows_to_main_chord_is_grabbed_and_flips_the_policy() {
    // A Tessera extension: no default chord, but a user binding must reach the
    // grab and the reducer rather than being dropped as an unknown key.
    let mut fx = fixture("layouts:\n  - tall\ntoggle-new-windows-to-main: {mod: mod2, key: u}\n");
    start_shortcuts(&mut fx.session).unwrap();
    let grabbed: Vec<ShortcutAction> = fx
        .shared
        .shortcut_registrations
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .iter()
        .map(|binding| binding.action)
        .collect();
    assert!(
        grabbed.contains(&ShortcutAction::ToggleNewWindowsToMain),
        "the configured chord was never registered: {grabbed:?}"
    );

    assert!(!fx.session.state().policy.new_windows_to_main);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ShortcutTriggered(
            ShortcutAction::ToggleNewWindowsToMain,
        ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.state().policy.new_windows_to_main);
}

#[test]
fn screen_and_workspace_commands_reach_the_backend_facets() {
    let mut fx = fixture(CONFIG);

    fx.handle(tessera_app::wiring::Input::Command(Command::FocusScreen(
        ScreenTarget::Next,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(fx.shared.take(), vec!["focus:3".to_owned()]);

    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::ThrowScreen(
        ScreenTarget::Index(1),
    )))
    .map(drop)
    .unwrap();
    let log = fx.shared.take();
    // The thrown window is moved onto output B, then both outputs are retiled.
    assert!(
        requested_frames(&log)
            .iter()
            .any(|&(window, x, ..)| window == 1 && x >= 1000),
        "window 1 never landed on output B: {log:?}"
    );
    // The reducer moved the logical focus with the window.
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));

    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry == "workspace:1:1")
    );
}

#[test]
fn workspace_follow_preference_is_projected_at_startup_and_reload() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    assert!(fx.session.state().policy.follow_space_thrown_windows);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "workspace:1:1"));
    assert!(log.iter().any(|entry| entry == "activate:1"));

    std::fs::write(
        &fx.config,
        "layouts: [tall]\nfollow-space-thrown-windows: false\n",
    )
    .unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert!(!fx.session.state().policy.follow_space_thrown_windows);
}

#[test]
fn following_thrown_windows_applies_to_the_live_state_immediately() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: false\n");
    let clock = fx.manual_clock();
    assert!(!fx.session.state().policy.follow_space_thrown_windows);

    // The switch in the preferences window must reach the running session, not
    // only the YAML on disk: the very next throw has to follow the window.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetFollowSpaceThrownWindows(true),
    )
    .unwrap();
    assert!(fx.session.state().policy.follow_space_thrown_windows);

    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "workspace:1:1"));
    assert!(log.iter().any(|entry| entry == "activate:1"));
    // The user stays on the destination instead of being brought back.
    clock.advance(THROWN_WINDOW_RETURN_DELAY + Duration::from_millis(100));
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry == "activate:0"),
        "the live state did not honour the switch: {log:?}"
    );

    // Turning it off is equally immediate.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetFollowSpaceThrownWindows(false),
    )
    .unwrap();
    assert!(!fx.session.state().policy.follow_space_thrown_windows);
}

struct PreferencesInspection {
    fail_lookup: bool,
}

impl tessera_backend::InspectionFacet for PreferencesInspection {
    fn windows(
        &self,
        _request: InspectionRequest,
        _rules: &tessera_core::rules::WindowRuleSet,
    ) -> Result<Vec<tessera_backend::WindowDebugInfo>, tessera_backend::BackendError> {
        if self.fail_lookup {
            return Err(tessera_backend::BackendError::protocol(
                tessera_backend::BackendOperation::WindowInspect,
                "not scripted",
            ));
        }
        Ok([2, 3]
            .into_iter()
            .map(|id| tessera_backend::WindowDebugInfo {
                id,
                title: String::new(),
                app_name: tessera_app::APPLICATION_ID.into(),
                application_instance: String::new(),
                frame: rect(0, 0, 800, 600),
                frame_extents: None,
                is_managed: true,
                unmanaged_reason: None,
                placement: tessera_core::rules::WindowPlacementClass::Floating,
                fullscreen: tessera_core::observed::Observed::Unknown(
                    tessera_core::observed::Unobserved::Unread,
                ),
                pid: (id == 3).then(std::process::id),
            })
            .collect())
    }

    fn apps(
        &self,
        _scope: InspectionScope,
        _rules: &tessera_core::rules::WindowRuleSet,
    ) -> Result<Vec<tessera_backend::AppDebugInfo>, tessera_backend::BackendError> {
        Err(tessera_backend::BackendError::malformed(
            "apps",
            "not scripted",
        ))
    }

    fn environment(
        &self,
    ) -> Result<tessera_backend::EnvironmentDebugInfo, tessera_backend::BackendError> {
        Err(tessera_backend::BackendError::malformed(
            "environment",
            "not scripted",
        ))
    }
}

struct PreferencesInspectionFactory {
    shared: Arc<Shared>,
    workspace_move: bool,
    fail_lookup: bool,
}

impl tessera_backend::BackendFactory for PreferencesInspectionFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> tessera_backend::Probe {
        let operations = FULL_X11_OPERATIONS.with(tessera_backend::BackendOperation::WindowInspect);
        tessera_backend::Probe::available(if self.workspace_move {
            operations
        } else {
            operations.without(tessera_backend::BackendOperation::WindowWorkspaceMove)
        })
    }

    fn open(
        &self,
        probe: &tessera_backend::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        Ok(Box::new(
            common::Decorated::new(Factory(Arc::clone(&self.shared)).open(probe)?).with_inspection(
                Arc::new(PreferencesInspection {
                    fail_lookup: self.fail_lookup,
                }),
            ),
        ))
    }
}

fn preferences_move_fixture(follow: bool, workspace_move: bool, fail_lookup: bool) -> Fixture {
    static FACTORIES: std::sync::LazyLock<[PreferencesInspectionFactory; 3]> =
        std::sync::LazyLock::new(|| {
            std::array::from_fn(|index| PreferencesInspectionFactory {
                shared: Arc::new(Shared::default()),
                workspace_move: index != 0,
                fail_lookup: index == 2,
            })
        });
    let factory = &FACTORIES[if fail_lookup {
        2
    } else {
        usize::from(workspace_move)
    }];
    load_fixture_in(
        tempfile::tempdir().unwrap(),
        &format!("layouts: [tall]\nfollow-space-thrown-windows: {follow}\n"),
        None,
        Arc::clone(&factory.shared),
        factory,
        "en",
    )
}

#[test]
fn preferences_area_move_brings_its_own_window_only_when_following() {
    for follow in [true, false] {
        let mut fx = preferences_move_fixture(follow, true, false);
        apply_change(
            &mut fx.session,
            PreferencesChange::MoveWindowToArea {
                window: tessera_core::layout::WindowId::new(1),
                area: 1,
            },
        )
        .unwrap();
        let log = fx.shared.take();
        assert!(log.iter().any(|entry| entry == "workspace:1:1"), "{log:?}");
        assert_eq!(
            log.iter().any(|entry| entry == "workspace:3:1"),
            follow,
            "Preferences must follow only when requested: {log:?}"
        );
        assert!(
            !log.iter().any(|entry| entry.starts_with("workspace:2:")),
            "a matching app id without our process id is not our window: {log:?}"
        );
    }
}

#[test]
fn preferences_followed_area_move_without_workspace_move_is_unsupported() {
    let mut fx = preferences_move_fixture(true, false, false);
    let error = apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToArea {
            window: tessera_core::layout::WindowId::new(1),
            area: 1,
        },
    )
    .unwrap_err();
    assert_eq!(error.message_id(), message_ids::BACKEND_UNSUPPORTED);
    assert!(fx.shared.take().is_empty());
}

#[test]
fn preferences_followed_area_move_survives_a_failing_own_window_lookup() {
    let mut fx = preferences_move_fixture(true, true, true);
    apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToArea {
            window: tessera_core::layout::WindowId::new(1),
            area: 1,
        },
    )
    .unwrap();
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "workspace:1:1"), "{log:?}");
    assert!(
        !log.iter().any(|entry| entry == "workspace:3:1"),
        "no own window can be found when the lookup fails: {log:?}"
    );
}

#[test]
fn a_thrown_window_brings_the_user_back_to_the_source_space_after_the_delay() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: false\n");
    let clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    let log = fx.shared.take();
    // The window reached the destination and the user followed it there.
    assert!(log.iter().any(|entry| entry == "workspace:1:1"));
    assert!(log.iter().any(|entry| entry == "activate:1"));
    // The return is not immediate: the throw is seen first.
    assert!(!log.iter().any(|entry| entry == "activate:0"));

    // The return happens once the delay elapsed.
    clock.advance(THROWN_WINDOW_RETURN_DELAY + Duration::from_millis(100));
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry == "activate:0"),
        "the user was never brought back to the source space: {log:?}"
    );
}

#[test]
fn the_delayed_return_is_cancelled_when_the_user_leaves_the_destination() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: false\n");
    let clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    fx.shared.take();
    // The user picks another space on their own.
    *fx.shared.active_workspace.lock().unwrap() = WorkspaceId::new(2);
    clock.advance(THROWN_WINDOW_RETURN_DELAY + Duration::from_millis(100));
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry == "activate:0"),
        "the return dragged the user back: {log:?}"
    );
}

#[test]
fn a_thrown_window_keeps_the_user_where_it_went_when_follow_is_enabled() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    fx.shared.take();
    clock.advance(THROWN_WINDOW_RETURN_DELAY + Duration::from_millis(100));
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry == "activate:0"),
        "the user was taken back although the space follows the window: {log:?}"
    );
}

#[test]
fn throwing_to_a_missing_workspace_is_a_typed_refusal() {
    let mut fx = fixture(CONFIG);
    let error = fx
        .handle(tessera_app::wiring::Input::Command(
            Command::ThrowWorkspace(WorkspaceTarget::Index(9)),
        ))
        .map(drop)
        .unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_COMMAND_INVALID_VALUE
    );
    assert!(fx.shared.take().is_empty());
}

#[test]
fn toggle_sticky_dispatches_set_window_sticky_effect_and_updates_state() {
    let mut fx = fixture(CONFIG);
    let active = fx.session.state().active_window().unwrap();
    assert!(!fx.session.state().window(active).unwrap().is_sticky());

    // Toggle on via action id "toggle-sticky"
    fx.session
        .handle(Input::Action("toggle-sticky".into()))
        .result
        .unwrap();
    let log = fx.shared.take();
    assert!(
        log.iter()
            .any(|entry| entry == &format!("sticky:{}:true", active.raw())),
        "expected sticky:true in log: {log:?}"
    );
    assert!(
        fx.session
            .state()
            .effective_membership(fx.session.state().window(active).unwrap())
            .is_sticky()
    );

    // Toggle off via Command::ToggleSticky
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleSticky))
        .map(drop)
        .unwrap();
    let log = fx.shared.take();
    assert!(
        log.iter()
            .any(|entry| entry == &format!("sticky:{}:false", active.raw())),
        "expected sticky:false in log: {log:?}"
    );
    assert!(
        !fx.session
            .state()
            .effective_membership(fx.session.state().window(active).unwrap())
            .is_sticky()
    );
}

#[test]
fn focusing_an_empty_output_is_refused_with_its_reason() {
    // Output B has no windows, so the reducer can only ask the adapter to
    // focus the output itself, which no backend facet can do.
    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|info| info.output == Some(SCREEN_A));
    let mut fx = fixture_with(CONFIG, Some(inventory));

    let error = fx
        .handle(tessera_app::wiring::Input::Command(Command::FocusScreen(
            ScreenTarget::Next,
        )))
        .map(drop)
        .unwrap_err();

    assert_eq!(error.message_id(), message_ids::OUTPUT_WITHOUT_WINDOW);
    assert!(fx.shared.take().is_empty());
}

/// The reason reads as a sentence in every language, with no name of an internal effect.
#[test]
fn the_reason_of_an_empty_output_is_a_sentence_in_every_language() {
    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|info| info.output == Some(SCREEN_A));
    let mut fx = fixture_with(CONFIG, Some(inventory));

    let error = fx
        .handle(tessera_app::wiring::Input::Command(Command::FocusScreen(
            ScreenTarget::Next,
        )))
        .map(drop)
        .unwrap_err();

    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let rendered = error.render(&localizer);
        assert_eq!(
            rendered,
            localizer.text(message_ids::OUTPUT_WITHOUT_WINDOW),
            "{locale}"
        );
        assert!(
            !rendered.contains(&localizer.text(message_ids::BACKEND)),
            "{locale}: {rendered}"
        );
    }
}

#[test]
fn screen_and_direction_keys_select_an_output_with_only_minimized_windows() {
    for action in [ShortcutAction::FocusOutput(2), ShortcutAction::FocusRight] {
        let mut inventory = snapshot();
        inventory
            .windows
            .retain(|info| info.window != WindowId::new(2));
        let target = inventory
            .windows
            .iter_mut()
            .find(|info| info.output == Some(SCREEN_B))
            .unwrap();
        target.state.iconic = tessera_core::observed::Observed::Known(true);
        let mut fx = fixture_with(CONFIG, Some(inventory));
        fx.shared.take();

        let handled = press(&mut fx, action);
        handled.result.unwrap();
        let calls = fx.shared.take();
        assert!(
            !calls.iter().any(|call| call.starts_with("focus:")),
            "{calls:?}"
        );
        let selected = output_id(&fx.session, "B");
        assert_eq!(fx.session.state().focused_output(), Some(selected));
        fx.push_event(BackendEvent::OutputsChanged);
        fx.handle(Input::Tick).unwrap();
        assert_eq!(fx.session.state().focused_output(), Some(selected));
        assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));
    }
}

fn selected_minimized_monitor() -> Fixture {
    let mut inventory = snapshot();
    inventory.screen = rect(0, 0, 3000, 800);
    let mut empty = inventory.outputs[1].clone();
    empty.output = tessera_backend::OutputId::new(3);
    empty.name = "C".into();
    empty.frame = Some(rect(2000, 0, 1000, 800));
    inventory.outputs.push(empty);
    inventory.windows[2].state.iconic = tessera_core::observed::Observed::Known(true);
    let mut fx = fixture_with(CONFIG, Some(inventory));
    press(&mut fx, ShortcutAction::FocusOutput(2))
        .result
        .unwrap();
    assert_eq!(
        fx.session.state().focused_output(),
        Some(output_id(&fx.session, "B"))
    );
    fx.shared.take();
    fx
}

#[test]
fn refused_direction_to_empty_c_keeps_b_selected() {
    use tessera_core::commands::CardinalDirection;

    let mut fx = selected_minimized_monitor();
    let handled = press(&mut fx, ShortcutAction::FocusRight);
    handled.result.unwrap();
    let shown: Vec<&str> = handled.feedback.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(shown, ["that monitor has no window to focus"]);
    assert_eq!(
        fx.session.state().focused_output(),
        Some(output_id(&fx.session, "B"))
    );

    let error = fx
        .handle(Input::Command(Command::FocusCardinal(
            CardinalDirection::Right,
        )))
        .map(drop)
        .unwrap_err();
    assert_eq!(error.message_id(), message_ids::OUTPUT_WITHOUT_WINDOW);
    assert_eq!(
        fx.session.state().focused_output(),
        Some(output_id(&fx.session, "B"))
    );
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|call| call.starts_with("focus:"))
    );
}

#[test]
fn only_a_click_on_the_still_active_window_ends_monitor_selection() {
    let mut fx = selected_minimized_monitor();
    let active = WindowId::new(1);
    let b = output_id(&fx.session, "B");
    for event in [
        BackendEvent::ActiveWindowChanged(Some(active)),
        BackendEvent::PointerEntered(active),
        BackendEvent::WindowClicked(WindowId::new(2)),
        BackendEvent::WindowClicked(WindowId::new(900)),
    ] {
        fx.push_event(event);
        fx.handle(Input::Tick).unwrap();
        assert_eq!(fx.session.state().focused_output(), Some(b));
    }

    fx.push_event(BackendEvent::WindowClicked(active));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.session.state().focused_output(),
        Some(output_id(&fx.session, "A"))
    );
    assert_eq!(fx.session.state().active_window(), Some(active));
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|call| call.starts_with("focus:"))
    );
}
