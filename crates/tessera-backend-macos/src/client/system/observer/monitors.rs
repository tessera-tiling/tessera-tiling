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

pub(super) struct HitRequest {
    press: u64,
    point: (i32, i32),
}

impl HitRequest {
    pub(super) fn resolve(
        self,
        hit: impl FnOnce((i32, i32)) -> Option<WindowId>,
    ) -> Option<AxNotification> {
        hit(self.point).map(|window| AxNotification::PressTarget(self.press, window))
    }
}

/// The main loop delivers every edge synchronously. Only the optional hit test
/// uses the observer queue. Count even unreadable presses, just as the sink does.
pub(super) fn mouse_channel(
    waker: Arc<Waker>,
    sink: AxSink,
) -> (
    impl Fn(MouseEdge) + Clone,
    std::sync::mpsc::Receiver<HitRequest>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let sequence = std::rc::Rc::new(std::cell::Cell::new(0_u64));
    (
        move |edge| match edge {
            MouseEdge::Down(point) => {
                let press = sequence.get().wrapping_add(1);
                sequence.set(press);
                sink(AxNotification::LeftButtonDown(
                    point.or_else(super::super::current_pointer),
                ));
                if let Some(point) = point
                    && tx.send(HitRequest { press, point }).is_ok()
                {
                    waker.wake();
                }
            }
            MouseEdge::Up => sink(AxNotification::LeftButtonUp),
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
        let (send, pending) = mouse_channel(Arc::new(Waker::new().unwrap()), sink);
        let point = (12, 34);
        let start = clock.now();
        send(MouseEdge::Down(Some(point)));
        clock.advance(std::time::Duration::from_millis(20));
        let end = clock.now();
        send(MouseEdge::Up);
        clock.advance(std::time::Duration::from_secs(1));
        let request = pending.try_recv().unwrap();
        assert!(pending.try_recv().is_err());
        let id = WindowId::new(7);
        assert_eq!(
            request.resolve(|p| (p == point).then_some(id)),
            Some(AxNotification::PressTarget(1, id))
        );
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
        assert!(super::super::super::clickable(
            Some("AXWindow"),
            Some("AXDialog"),
            None
        ));
    }

    #[test]
    fn panels_and_unknown_kinds_cannot_confirm_a_click() {
        use super::super::super::clickable;
        assert!(clickable(Some("AXWindow"), Some("AXStandardWindow"), None));
        for subrole in [
            Some("AXFloatingWindow"),
            Some("AXSheet"),
            Some("AXDrawer"),
            Some("AXAttached"),
            Some("unknown"),
            None,
        ] {
            assert!(!clickable(Some("AXWindow"), subrole, None));
        }
        assert!(!clickable(Some("AXSheet"), Some("AXDialog"), None));
    }
}
