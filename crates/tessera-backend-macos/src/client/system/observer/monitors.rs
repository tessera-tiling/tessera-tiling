// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace notifications and the mouse monitors that wake the observer.

use super::*;

pub(super) type Handler = RcBlock<dyn Fn(NonNull<NSNotification>)>;

pub(super) fn handler(f: impl Fn() + 'static) -> Handler {
    RcBlock::new(move |_: NonNull<NSNotification>| f())
}

/// A handler that logs `what`, calls `raise`, and announces `note` when there is one.
pub(super) fn wake(
    what: &'static str,
    raise: impl Fn() + 'static,
    sink: &AxSink,
    note: Option<fn() -> AxNotification>,
) -> Handler {
    let sink = sink.clone();
    handler(move || {
        tessera_backend::trace::log_event_detail(
            crate::adapter::MACOS_SLUG,
            &format_args!("NSWorkspace notification event={}", what),
        );
        raise();
        if let Some(note) = note {
            sink(note());
        }
    })
}

/// Each `NSWorkspace` notification and what the main thread does when it fires.
pub(super) fn notifications(
    wakeups: &Wakeups,
    sink: &AxSink,
) -> Vec<(&'static NSNotificationName, Handler)> {
    let resync = |what, note| wake(what, wakeups.raise(&wakeups.resync), sink, note);
    // A hidden or unhidden app moves all its windows off or onto the screen: the observer
    // thread re-reads every window's state, so the main thread does no AX IPC here.
    let hide = wake("hide", wakeups.raise(&wakeups.refresh), sink, None);
    // Cmd-Tab or a click on another app's window moves focus without an AX notification
    // from either app; the observer thread resolves the new app's focused window.
    let activate = wake("activate", wakeups.raise(&wakeups.activated), sink, None);
    // The windows of a started app sent no notification: ask for a read at once.
    let apps = |what| resync(what, Some(|| AxNotification::ApplicationsChanged));
    // Windows of the Space switched to start answering, the others stop: attach the apps
    // again and tell the session to re-read.
    let space = resync("space", Some(|| AxNotification::SpaceChanged));
    // After a sleep, or when the login session returns, the apps must be attached again and
    // the inventory re-read; while it is away the session is told to stop touching windows.
    let awake = resync("wake", Some(|| AxNotification::Awake));
    let active = resync(
        "session active",
        Some(|| AxNotification::SessionActive(true)),
    );
    let inactive = handler({
        let sink = sink.clone();
        move || sink(AxNotification::SessionActive(false))
    });
    // SAFETY: reading immutable `NSWorkspace` notification-name statics.
    unsafe {
        vec![
            (NSWorkspaceDidLaunchApplicationNotification, apps("launch")),
            (
                NSWorkspaceDidTerminateApplicationNotification,
                apps("terminate"),
            ),
            (NSWorkspaceDidActivateApplicationNotification, activate),
            (NSWorkspaceDidHideApplicationNotification, hide.clone()),
            (NSWorkspaceDidUnhideApplicationNotification, hide),
            (NSWorkspaceActiveSpaceDidChangeNotification, space),
            (NSWorkspaceDidWakeNotification, awake.clone()),
            (NSWorkspaceScreensDidWakeNotification, awake),
            (NSWorkspaceSessionDidBecomeActiveNotification, active),
            (NSWorkspaceSessionDidResignActiveNotification, inactive),
        ]
    }
}

pub(super) enum MouseEdge {
    Down(Option<(i32, i32)>),
    Up,
}

impl MouseEdge {
    pub(super) fn resolve(
        self,
        hit: impl FnOnce((i32, i32)) -> Option<WindowId>,
    ) -> AxNotification {
        match self {
            Self::Down(Some(point)) => match hit(point) {
                Some(window) => AxNotification::LeftButtonDownOn(window, point),
                None => AxNotification::LeftButtonDown(Some(point)),
            },
            Self::Down(None) => AxNotification::LeftButtonDown(super::super::current_pointer()),
            Self::Up => AxNotification::LeftButtonUp,
        }
    }
}

pub(super) fn clickable(kind: Option<crate::client::AxWindowKind>) -> bool {
    matches!(kind, Some(crate::client::AxWindowKind::Standard))
}

/// Both edges travel together so a release cannot overtake a slow AX hit test.
pub(super) fn mouse_channel(
    waker: Arc<Waker>,
) -> (
    impl Fn(MouseEdge) + Clone,
    std::sync::mpsc::Receiver<MouseEdge>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    (
        move |edge| {
            if tx.send(edge).is_ok() {
                waker.wake();
            }
        },
        rx,
    )
}

/// Global left-button monitors need no TCC grant (only key events do) and run on the main
/// run loop. Releasing a button posts no Accessibility notification, so without these the
/// end of a drag is seen only on the next heartbeat.
pub(super) fn mouse_monitors(
    send: impl Fn(MouseEdge) + Clone + 'static,
) -> Vec<Retained<AnyObject>> {
    let down = send.clone();
    let down_block = RcBlock::new(move |event: NonNull<NSEvent>| {
        // The press point is the event's: the pointer read when this block runs has already
        // moved on, past the edge of the window being resized.
        // SAFETY: AppKit hands the monitor a live event for the duration of the call.
        let point = unsafe { event.as_ref() }.CGEvent().map(|event| {
            let point = CGEvent::location(Some(&event));
            (point.x.round() as i32, point.y.round() as i32)
        });
        down(MouseEdge::Down(point));
    });
    let up_block = RcBlock::new(move |_: NonNull<NSEvent>| {
        send(MouseEdge::Up);
    });
    [
        (NSEventMask::LeftMouseDown, &down_block),
        (NSEventMask::LeftMouseUp, &up_block),
    ]
    .into_iter()
    .filter_map(|(mask, block)| NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, block))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_hit_never_delays_either_drag_edge() {
        use tessera_backend_test_support::FakeClock;
        let clock = Arc::new(FakeClock::new());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink: AxSink = Arc::new({
            let seen = seen.clone();
            let clock = clock.clone();
            move |note| seen.lock().unwrap().push((clock.now(), note))
        });
        let (send, pending) = mouse_channel(Arc::new(Waker::new().unwrap()));
        let point = (12, 34);
        let start = clock.now();
        send(MouseEdge::Down(Some(point)));
        clock.advance(std::time::Duration::from_millis(20));
        let end = clock.now();
        send(MouseEdge::Up);
        clock.advance(std::time::Duration::from_secs(1));
        for edge in pending.try_iter() {
            sink(edge.resolve(|_| None));
        }
        assert_eq!(
            *seen.lock().unwrap(),
            [
                (start, AxNotification::LeftButtonDown(Some(point))),
                (end, AxNotification::LeftButtonUp),
            ]
        );
    }

    #[test]
    fn managed_dialog_counts_as_a_click() {
        use crate::client::AxWindowKind;
        assert!(clickable(AxWindowKind::from_ax(
            Some("AXWindow"),
            Some("AXDialog"),
            None
        )));
    }

    #[test]
    fn panels_and_unknown_kinds_cannot_confirm_a_click() {
        use crate::client::AxWindowKind;
        assert!(clickable(Some(AxWindowKind::Standard)));
        assert!(!clickable(Some(AxWindowKind::Floating)));
        assert!(!clickable(None));
    }
}
