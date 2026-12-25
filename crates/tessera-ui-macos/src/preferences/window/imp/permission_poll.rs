// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accessibility permission poll timer and the permissions page's answer.

use super::*;
use tessera_ui::preferences::pages::permission::{
    POLL_INTERVAL, PermissionState, should_poll, window_watched,
};

/// The grant changes in System Settings without any event for us: a run-loop timer
/// re-reads it while the window is visible or access is missing ([`should_poll`], the core's
/// rule). The timer ends otherwise; showing the window arms it again.
pub(super) fn start_permission_poll() {
    if POLLING.replace(true) {
        return;
    }
    crate::platform::runloop::every(
        POLL_INTERVAL,
        Box::new(|| {
            let Some(app) = APP.with_borrow(Clone::clone) else {
                POLLING.set(false);
                return false;
            };
            // isVisible is NO while miniaturized: the window stays watched for restore.
            let (visible, watched) = PREFS.with_borrow(|prefs| {
                prefs.as_ref().map_or((false, false), |prefs| {
                    let visible = prefs.window.is_visible();
                    (
                        visible,
                        window_watched(visible, prefs.window.is_miniaturized()),
                    )
                })
            });
            // Without a window there is no page to redraw: the next open reads the grant and
            // arms the timer again.
            let Some(permission) =
                PREFS.with_borrow(|prefs| prefs.as_ref().map(|prefs| Rc::clone(&prefs.permission)))
            else {
                POLLING.set(false);
                return false;
            };
            // The page was drawn when it was shown: redraw it only when the grant moved.
            let poll = should_poll(permission.borrow().state(), watched);
            if poll && permission.borrow_mut().refresh() {
                PREFS.with_borrow(|prefs| {
                    if let Some(prefs) = prefs {
                        prefs.permission_page.render(permission.borrow().page());
                    }
                });
            }
            if visible
                && (poll
                    || app
                        .controller
                        .borrow()
                        .page()
                        .is_none_or(|page| page.follow_due()))
            {
                // The pages read the session again, and the title bar the grant.
                app.post(WindowInput::ModelChanged);
            }
            // The core says when the page leaves the sidebar: it can keep a page whose grant
            // arrived, so each read repeats the answer until the listing follows it.
            let listed = permission.borrow().listed();
            if visible && app.permission_listed() != listed {
                app.set_permission_listed(listed);
            }
            let keep = should_poll(permission.borrow().state(), watched);
            if !keep {
                POLLING.set(false);
            }
            keep
        }),
    );
}
/// Re-reads the grant (it can change behind our back in System Settings) and redraws the page.
pub(super) fn refresh_permission_page(prefs: &Prefs) {
    prefs.permission.borrow_mut().refresh();
    prefs
        .permission_page
        .render(prefs.permission.borrow().page());
}

/// The permissions page's request: the system prompt, then the page as the grant is now.
///
/// The prompt is refused for a build without a Team ID (macOS logs `phase=notEntitled`) and
/// macOS shows it only once per app, so a press that did not grant falls through to the pane
/// where the grant can still be given, and the poll picks the change up from there.
pub(super) fn request_access() {
    PREFS.with_borrow(|prefs| {
        if let Some(prefs) = prefs {
            prefs.permission.borrow_mut().request();
            refresh_permission_page(prefs);
        }
    });
    let granted = PREFS.with_borrow(|prefs| {
        prefs
            .as_ref()
            .is_some_and(|prefs| prefs.permission.borrow().state() == PermissionState::Granted)
    });
    if !granted {
        open_system_settings();
    }
    start_permission_poll();
}

impl App {
    /// A "Give permission…" button outside the permissions page: the core orders the steps and
    /// no page opens. An open window follows the grant.
    pub(crate) fn ask_permission(&self) {
        let permission = Rc::clone(&self.host.permission);
        permission.borrow_mut().ask(open_system_settings);
        self.with_prefs(refresh_permission_page);
        start_permission_poll();
    }
}

pub(super) fn open_system_settings() {
    // A failure only leaves the pane closed.
    if let Some(opener) = APP.with_borrow(|app| app.as_ref().map(|app| app.host.opener.clone())) {
        let _ = opener.open(tessera_ui::OpenRequest {
            target: tessera_ui::OpenTarget::Url(ACCESSIBILITY_PANE.to_owned()),
        });
    }
}
