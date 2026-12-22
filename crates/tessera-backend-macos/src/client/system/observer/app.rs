// SPDX-License-Identifier: GPL-3.0-or-later
//! One application's Accessibility observer context and the notifications it receives.

use super::*;

/// What the notification callback of one app needs; boxed so its address is the `refcon`.
pub(super) struct AppCtx {
    pub(super) shared: Shared,
    pub(super) subscribed: Mutex<Vec<CFRetained<AXUIElement>>>,
    pub(super) pid: i32,
    pub(super) app_id: String,
}

impl AppCtx {
    pub(super) fn refcon(&self) -> *mut c_void {
        std::ptr::from_ref(self).cast_mut().cast()
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, TrackedWindows<Element>> {
        lock(&self.shared.registry)
    }

    /// The app was heard from: its next inventory read does not wait for the read backoff.
    pub(super) fn answered(&self) {
        if let Ok(pid) = u32::try_from(self.pid) {
            lock(&self.shared.heard).insert(pid);
        }
    }

    /// Registers a managed window and subscribes to its own notifications.
    pub(super) fn track(
        &self,
        observer: &AXObserver,
        window: &AXUIElement,
    ) -> Option<(WindowId, bool)> {
        if !is_managed(window) {
            return None;
        }
        for kind in WINDOW_NOTIFICATIONS {
            // SAFETY: valid observer, element and name; `refcon` outlives the observer
            // (`AppObserver` drops the observer before the context). A repeated
            // registration answers `AlreadyRegistered`, which is harmless.
            let code = unsafe {
                observer.add_notification(window, &CFString::from_str(kind.name()), self.refcon())
            };
            // Any non-settled code leaves the window un-subscribed: do not intern it.
            if AxError::from_code(code.0).is_err_and(|error| !error.registration_settled()) {
                return None;
            }
        }
        let id = self
            .lock()
            .intern_seen(u32::try_from(self.pid).ok()?, &self.app_id, window);
        let mut subscribed = lock(&self.subscribed);
        let wanted: &CFType = window.as_ref();
        let new = !subscribed.iter().any(|known| {
            let known: &CFType = (**known).as_ref();
            known == wanted
        });
        if new {
            subscribed.push(window.retain());
        }
        Some((id, new))
    }

    /// Subscribes to every managed window the registry holds for this app and announces the
    /// ones whose subscription succeeds now. The registry is filled by the session's inventory
    /// read; this reads no `AXWindows`. A failed registration stays eligible for the next call.
    pub(super) fn track_registered(&self, observer: &AXObserver) {
        let pid = u32::try_from(self.pid).ok();
        let registered: Vec<CFRetained<AXUIElement>> = self
            .lock()
            .entries()
            .iter()
            .filter(|entry| Some(entry.pid) == pid)
            .map(|entry| entry.element.0.clone())
            .collect();
        subscribe_missing(
            &registered,
            &self.subscribed,
            |window, known| {
                let known: &CFType = (**known).as_ref();
                let wanted: &CFType = (**window).as_ref();
                known == wanted
            },
            |window| {
                if let Some((id, true)) = self.track(observer, window) {
                    (self.shared.sink)(AxNotification::WindowCreated(id));
                }
            },
        );
    }

    /// A copy of the registry entry of `element`, so its AX reads run unlocked.
    pub(super) fn entry_of(&self, element: &AXUIElement) -> Option<Entry<Element>> {
        let reg = self.lock();
        reg.element_id(element).and_then(|id| reg.get(id)).cloned()
    }
    pub(super) fn handle(&self, observer: &AXObserver, element: &AXUIElement, name: &str) {
        let Some(kind) = Kind::from_name(name) else {
            return;
        };
        self.answered();
        match kind {
            Kind::Created => {
                if let Some((id, _)) = self.track(observer, element) {
                    (self.shared.sink)(AxNotification::WindowCreated(id));
                }
            }
            Kind::Destroyed => {
                lock(&self.subscribed).retain(|known| {
                    let known: &CFType = (**known).as_ref();
                    let destroyed: &CFType = element.as_ref();
                    known != destroyed
                });
                let report = {
                    let mut reg = self.lock();
                    reg.element_id(element).filter(|&id| reg.destroyed(id))
                };
                if let Some(id) = report {
                    (self.shared.sink)(AxNotification::WindowDestroyed(id));
                }
            }
            Kind::Moved | Kind::Resized => {
                // The AX read happens outside the lock: it is an IPC to the app.
                if let Some(entry) = self.entry_of(element)
                    && let Ok(snap) = snapshot(&entry)
                {
                    let n = if kind == Kind::Moved {
                        AxNotification::WindowMoved(entry.id, snap.frame)
                    } else {
                        AxNotification::WindowResized(entry.id, snap.frame)
                    };
                    (self.shared.sink)(n);
                }
            }
            Kind::TitleChanged => {
                if let Some(entry) = self.entry_of(element) {
                    (self.shared.sink)(AxNotification::WindowMetadataChanged(entry.id));
                }
            }
            Kind::Miniaturized | Kind::Deminiaturized => {
                if let Some(entry) = self.entry_of(element)
                    && let Ok(snap) = snapshot(&entry)
                {
                    (self.shared.sink)(AxNotification::WindowStateChanged(
                        entry.id,
                        AxWindowState::from(&snap),
                    ));
                }
            }
            Kind::FocusedWindowChanged => {
                // The notified element is the newly focused window; only an application
                // element (some apps notify that way) needs `AXFocusedWindow` resolved.
                let find = |el: &AXUIElement| self.lock().element_id(el);
                let mut id = find(element);
                if id.is_none()
                    && read_string(element, AxAttribute::Role).as_deref() == Some("AXApplication")
                {
                    id = copy(element, AxAttribute::Custom("AXFocusedWindow"))
                        .ok()
                        .and_then(|v| v.downcast::<AXUIElement>().ok())
                        .and_then(|w| find(&w));
                }
                (self.shared.sink)(AxNotification::FocusedWindowChanged(id));
            }
        }
    }
}

/// `AXObserverCallback`.
///
/// # Safety
/// Called by the system with live observer, element and name; `refcon` is the
/// `AppCtx` registered with them.
pub(super) unsafe extern "C-unwind" fn on_notification(
    observer: NonNull<AXObserver>,
    element: NonNull<AXUIElement>,
    notification: NonNull<CFString>,
    refcon: *mut c_void,
) {
    // SAFETY: `refcon` is the address of the boxed `AppCtx` owned by the `AppObserver`
    // whose source delivers this callback; the source is removed before the box drops.
    // The three CF pointers are valid for the duration of the callback.
    let (ctx, observer, element, name) = unsafe {
        (
            &*refcon.cast::<AppCtx>(),
            observer.as_ref(),
            element.as_ref(),
            notification.as_ref().to_string(),
        )
    };
    tessera_backend::trace::log_event_detail(
        crate::adapter::MACOS_SLUG,
        &format_args!("AXObserver notification notification={}", name),
    );
    ctx.handle(observer, element, &name);
}
