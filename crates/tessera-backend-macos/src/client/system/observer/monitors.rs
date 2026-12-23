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

/// Global left-button monitors need no TCC grant (only key events do) and run on the main
/// run loop. Releasing a button posts no Accessibility notification, so without these the
/// end of a drag is seen only on the next heartbeat.
pub(super) fn mouse_monitors(
    sink: &AxSink,
    registry: Arc<Mutex<TrackedWindows<Element>>>,
) -> Vec<Retained<AnyObject>> {
    let down_sink = sink.clone();
    let down_block = RcBlock::new(move |event: NonNull<NSEvent>| {
        // The press point is the event's: the pointer read when this block runs has already
        // moved on, past the edge of the window being resized.
        // SAFETY: AppKit hands the monitor a live event for the duration of the call.
        let point = unsafe { event.as_ref() }.CGEvent().map(|event| {
            let point = CGEvent::location(Some(&event));
            (point.x.round() as i32, point.y.round() as i32)
        });
        // A frame alone can belong to a window behind a panel or card.
        let hit = point.and_then(|(x, y)| super::super::window_at(&registry, x, y));
        down_sink(match (hit, point) {
            (Some(window), Some(point)) => AxNotification::LeftButtonDownOn(window, point),
            _ => AxNotification::LeftButtonDown(point.or_else(super::super::current_pointer)),
        });
    });
    let up_sink = sink.clone();
    let up_block = RcBlock::new(move |_: NonNull<NSEvent>| {
        up_sink(AxNotification::LeftButtonUp);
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
    fn mouse_edges_are_resolved_in_order_on_the_consumer_thread() {
        let (send, edges) = mouse_channel(Arc::new(Waker::new().unwrap()));
        let producer = std::thread::current().id();
        let point = (12, 34);
        send(MouseEdge::Down(Some(point)));
        send(MouseEdge::Up);
        send(MouseEdge::Down(Some((0, 0))));
        send(MouseEdge::Up);
        let window = WindowId::new(7);
        let notes = std::thread::spawn(move || {
            edges
                .try_iter()
                .map(|edge| {
                    edge.resolve(|p| {
                        assert_ne!(std::thread::current().id(), producer);
                        (p == point).then_some(window)
                    })
                })
                .collect::<Vec<_>>()
        })
        .join()
        .unwrap();
        assert_eq!(
            notes,
            [
                AxNotification::LeftButtonDownOn(window, point),
                AxNotification::LeftButtonUp,
                AxNotification::LeftButtonDown(Some((0, 0))),
                AxNotification::LeftButtonUp,
            ]
        );
    }

    #[test]
    fn panels_and_unknown_kinds_cannot_confirm_a_click() {
        use crate::client::AxWindowKind;
        assert!(clickable(Some(AxWindowKind::Standard)));
        assert!(!clickable(Some(AxWindowKind::Floating)));
        assert!(!clickable(Some(AxWindowKind::Dialog)));
        assert!(!clickable(None));
    }
}
