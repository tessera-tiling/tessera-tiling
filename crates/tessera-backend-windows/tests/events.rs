// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform-neutral event production tests: WinEvent mapping, message classification, and sink rules.

use tessera_backend::{Lifecycle, SinkEvent};
use tessera_backend_windows::events::{
    HookEvent, Hooked, SPI_SETWORKAREA, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE,
    is_display_change_message, is_shell_restart_message, win_event,
};
use tessera_backend_windows::{Hwnd, WinEvent};
use tessera_core::rules::{Eligibility, IneligibleReason};

const A: Hwnd = Hwnd::new(0xA);

/// [`win_event`] for a caller that only knows manageable or not: what it reports now.
fn reported(
    kind: HookEvent,
    window: Hwnd,
    handle_is_valid: bool,
    top_level: impl Fn() -> bool,
    manageable: impl Fn() -> bool,
) -> Option<WinEvent> {
    let verdict = || {
        if manageable() {
            Eligibility::Manageable
        } else {
            Eligibility::Ineligible(IneligibleReason::NotVisible)
        }
    };
    win_event(kind, window, handle_is_valid, top_level, verdict).map(|hooked| match hooked {
        Hooked::Report(event) => event,
        Hooked::Recheck { .. } => unreachable!("the verdict is never undecided"),
    })
}

#[test]
fn display_and_dpi_messages_report_a_display_change_whatever_the_wparam() {
    assert!(is_display_change_message(WM_DISPLAYCHANGE, 0));
    assert!(is_display_change_message(WM_DISPLAYCHANGE, 99));
    assert!(is_display_change_message(WM_DPICHANGED, 0));
    assert!(is_display_change_message(WM_DPICHANGED, 99));
}

#[test]
fn a_setting_change_reports_a_display_change_only_for_the_work_area() {
    assert!(is_display_change_message(WM_SETTINGCHANGE, SPI_SETWORKAREA));
    assert!(!is_display_change_message(WM_SETTINGCHANGE, 0));
    assert!(!is_display_change_message(
        WM_SETTINGCHANGE,
        SPI_SETWORKAREA + 1
    ));
}

#[test]
fn only_the_registered_taskbar_message_reports_a_shell_restart() {
    assert!(is_shell_restart_message(0xC0DE, 0xC0DE));
    assert!(!is_shell_restart_message(0xC0DF, 0xC0DE));
    // A failed registration (id 0) must not turn message 0 into a restart.
    assert!(!is_shell_restart_message(0, 0));
}

#[test]
fn other_messages_are_not_display_changes() {
    assert!(!is_display_change_message(0, SPI_SETWORKAREA));
    assert!(!is_display_change_message(
        WM_DISPLAYCHANGE + 1,
        SPI_SETWORKAREA
    ));
}

#[test]
fn the_hook_table_maps_each_event_to_its_win_event_for_a_top_level_window() {
    let table = [
        (HookEvent::Show, WinEvent::Created(A)),
        (HookEvent::LocationChange, WinEvent::Moved(A)),
        (HookEvent::MinimizeStart, WinEvent::StateChanged(A)),
        (HookEvent::MinimizeEnd, WinEvent::StateChanged(A)),
        (HookEvent::Cloaked, WinEvent::Cloaked(A)),
        (HookEvent::Uncloaked, WinEvent::Uncloaked(A)),
        (HookEvent::NameChange, WinEvent::Renamed(A)),
        (HookEvent::MoveSizeStart, WinEvent::DragStarted(A)),
        (HookEvent::MoveSizeEnd, WinEvent::DragEnded(A)),
        (HookEvent::Foreground, WinEvent::Foreground(Some(A))),
    ];
    for (kind, expected) in table {
        assert_eq!(
            reported(kind, A, true, || true, || true),
            Some(expected),
            "{kind:?}"
        );
    }
}

#[test]
fn a_child_window_reports_nothing_except_a_foreground_loss_and_a_destroy() {
    for kind in [
        HookEvent::Show,
        HookEvent::LocationChange,
        HookEvent::MinimizeStart,
        HookEvent::MinimizeEnd,
        HookEvent::Cloaked,
        HookEvent::Uncloaked,
        HookEvent::NameChange,
        HookEvent::MoveSizeStart,
        HookEvent::MoveSizeEnd,
    ] {
        assert_eq!(reported(kind, A, true, || false, || true), None, "{kind:?}");
    }
    assert_eq!(
        reported(HookEvent::Foreground, A, true, || false, || true),
        Some(WinEvent::Foreground(None)),
        "a foreground change to a non-top-level window clears the foreground"
    );
    for kind in [HookEvent::Destroy, HookEvent::Hide] {
        assert_eq!(
            reported(kind, A, true, || false, || true),
            Some(WinEvent::Destroyed(A)),
            "{kind:?} is forwarded; the sink filters children"
        );
    }
}

#[test]
fn a_null_handle_reports_nothing_but_a_foreground_loss() {
    let null = Hwnd::new(0);
    for kind in [
        HookEvent::Show,
        HookEvent::Destroy,
        HookEvent::Hide,
        HookEvent::LocationChange,
        HookEvent::MinimizeStart,
        HookEvent::MinimizeEnd,
        HookEvent::Cloaked,
        HookEvent::Uncloaked,
        HookEvent::NameChange,
        HookEvent::MoveSizeStart,
        HookEvent::MoveSizeEnd,
    ] {
        assert_eq!(
            reported(kind, null, false, || true, || true),
            None,
            "{kind:?}"
        );
    }
    assert_eq!(
        reported(HookEvent::Foreground, null, false, || true, || true),
        Some(WinEvent::Foreground(None))
    );
}

#[test]
fn top_level_is_not_asked_when_the_event_does_not_need_it() {
    let ask = || -> bool { panic!("top_level must not be asked") };
    assert!(reported(HookEvent::Destroy, A, true, ask, ask).is_some());
    assert!(reported(HookEvent::Hide, A, true, ask, ask).is_some());
    assert_eq!(reported(HookEvent::Show, A, false, ask, ask), None);
}

#[test]
fn a_window_tessera_does_not_list_reports_no_show_uncloak_or_rename() {
    // A menu or tooltip: top-level, but not manageable.
    for kind in [HookEvent::Show, HookEvent::Uncloaked, HookEvent::NameChange] {
        assert_eq!(reported(kind, A, true, || true, || false), None, "{kind:?}");
    }
    // Its movement and cloaking still follow the top-level test alone.
    assert_eq!(
        reported(HookEvent::LocationChange, A, true, || true, || false),
        Some(WinEvent::Moved(A))
    );
}

#[test]
fn an_unanswered_title_defers_the_show_uncloak_and_rename_instead_of_dropping_them() {
    for (kind, event) in [
        (HookEvent::Show, WinEvent::Created(A)),
        (HookEvent::Uncloaked, WinEvent::Uncloaked(A)),
        (HookEvent::NameChange, WinEvent::Renamed(A)),
    ] {
        assert_eq!(
            win_event(kind, A, true, || true, || Eligibility::Undecided),
            Some(Hooked::Recheck { window: A, event }),
            "{kind:?}"
        );
    }
    // Not asked for a window that is not top-level, and nothing to recheck for a child.
    assert_eq!(
        win_event(
            HookEvent::Show,
            A,
            true,
            || false,
            || { panic!("manageable is only asked of a top-level window") }
        ),
        None
    );
}

#[test]
fn the_sink_classifies_hook_events_by_what_they_mean_for_a_window() {
    use WinEvent as E;
    assert_eq!(E::Created(A).lifecycle(), Lifecycle::Shown(A));
    assert_eq!(E::Uncloaked(A).lifecycle(), Lifecycle::Uncloaked(A));
    assert_eq!(E::Renamed(A).lifecycle(), Lifecycle::Renamed(A));
    assert_eq!(E::Destroyed(A).lifecycle(), Lifecycle::Left(A));
    assert_eq!(E::Cloaked(A).lifecycle(), Lifecycle::Left(A));
    assert_eq!(E::Lost.lifecycle(), Lifecycle::Other);
    assert!(E::Moved(A).coalesces() && E::Renamed(A).coalesces() && !E::Created(A).coalesces());
    assert!(E::PickEnded(Some(A)).survives_flood() && E::Hotkey(1).survives_flood());
    assert!(!E::Moved(A).survives_flood());
}
#[test]
fn the_sink_coalesces_only_moves_and_renames_and_keeps_critical_events() {
    use tessera_backend::EVENT_QUEUE_LIMIT;
    use tessera_backend::events::sink::EventSink;

    let sink: EventSink<WinEvent> = EventSink::default();
    sink.enumerate(|| Ok::<_, ()>(vec![A]), |window| window, |_| true)
        .expect("seed the known window");
    sink.push(WinEvent::Moved(A));
    sink.push(WinEvent::Moved(A));
    sink.push(WinEvent::Renamed(A));
    sink.push(WinEvent::Renamed(A));
    sink.push(WinEvent::StateChanged(A));
    sink.push(WinEvent::StateChanged(A));
    assert_eq!(
        sink.take(),
        [
            WinEvent::Moved(A),
            WinEvent::Renamed(A),
            WinEvent::StateChanged(A),
            WinEvent::StateChanged(A),
        ]
    );

    for window in 1..=EVENT_QUEUE_LIMIT as u64 {
        sink.push(WinEvent::Moved(Hwnd::new(window)));
    }
    let critical = [
        WinEvent::PickEnded(None),
        WinEvent::Hotkey(7),
        WinEvent::ShellRestarted,
    ];
    for event in critical {
        sink.push(event);
    }

    let drained = sink.take();
    assert_eq!(drained.first(), Some(&WinEvent::Lost));
    assert!(critical.iter().all(|event| drained.contains(event)));
}
