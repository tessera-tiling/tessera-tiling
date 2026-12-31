// SPDX-License-Identifier: GPL-3.0-or-later
//! `AxClient` for `SystemAxClient`: every Accessibility request the session makes.

use super::*;

impl AxClient for SystemAxClient {
    fn is_process_trusted(&self) -> bool {
        accessibility_trusted()
    }

    fn application_name(&self, bundle_id: &str) -> Option<String> {
        let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &NSString::from_str(bundle_id),
        );
        apps.iter().find_map(|app| {
            let (_, name) = app_names(&app);
            (!name.trim().is_empty()).then_some(name)
        })
    }

    fn executable_path(&self, pid: u32) -> Option<String> {
        executable_path(pid)
    }

    fn foreign_windows_unreadable(&self) -> bool {
        self.foreign_unreadable.load(Ordering::Relaxed)
    }

    fn stale_windows(&self) -> HashSet<WindowId> {
        lock(&self.last_known).stale()
    }

    fn tracked_windows(&self) -> Option<Vec<WindowId>> {
        let tracked = lock(&self.registry);
        Some(tracked.entries().iter().map(|entry| entry.id).collect())
    }

    fn supports_observation(&self) -> bool {
        true
    }

    fn supports_hotkeys(&self) -> bool {
        true
    }

    fn register_hotkey(
        &self,
        key_code: u32,
        modifiers: u32,
        sink: HotkeySink,
    ) -> Result<HotkeyRegistration, HotkeyError> {
        super::super::hotkey::register(key_code, modifiers, sink)
    }

    fn observe(&self, sink: AxSink) -> Option<AxObservation> {
        if self.force_poll {
            return None;
        }
        // The observer attaches to every regular app.
        #[cfg(feature = "test-doubles")]
        if self.owned.is_some() {
            return None;
        }
        observer::start(
            observer::Shared {
                registry: self.registry.clone(),
                heard: self.heard.clone(),
                only_app: self.only_app,
                sink,
            },
            self.inventory_ready.clone(),
            self.clock.0.clone(),
        )
    }

    fn left_button_down(&self) -> bool {
        if self.only_app.is_some() {
            return false;
        }
        CGEventSource::button_state(
            CGEventSourceStateID::CombinedSessionState,
            CGMouseButton::Left,
        )
    }

    fn any_button_down(&self) -> bool {
        if self.only_app.is_some() {
            return false;
        }
        [
            CGMouseButton::Left,
            CGMouseButton::Right,
            CGMouseButton::Center,
        ]
        .into_iter()
        .any(|button| {
            CGEventSource::button_state(CGEventSourceStateID::CombinedSessionState, button)
        })
    }

    fn pointer_location(&self) -> Option<(i32, i32)> {
        #[cfg(feature = "test-doubles")]
        if self.only_app.is_some() {
            return lock(&self.probe_target).map(|target| target.point);
        }
        current_pointer()
    }

    fn supports_pointer(&self) -> bool {
        true
    }

    fn system_hotkeys(&self) -> Option<Vec<crate::hotkeys::SystemHotkey>> {
        super::super::keyboard::system_hotkeys()
    }

    fn keyboard_layout(&self) -> Option<crate::hotkeys::KeyboardLayout> {
        super::super::keyboard::keyboard_layout()
    }

    fn watch_keyboard_layout(&self, sink: HotkeySink) -> Option<AxObservation> {
        Some(super::super::keyboard::watch_layout(sink))
    }

    fn screen_windows(&self) -> Option<Vec<ScreenWindow>> {
        // Geometry, layer and owner come without the Screen Recording grant (only titles
        // need it). Front to back; layer 0 is the normal window layer, so the menu bar,
        // Dock and overlays are skipped rather than hiding the window under them.
        let query = (
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
            0,
        );
        #[cfg(feature = "test-doubles")]
        let query = if self.only_app.is_some() {
            // Even the inventory worker's warm-up must never enumerate the desktop.
            let Some(target) = *lock(&self.probe_target) else {
                return Some(Vec::new());
            };
            (CGWindowListOption::OptionIncludingWindow, target.number)
        } else {
            query
        };
        let list = CGWindowListCopyWindowInfo(query.0, query.1)?;
        // SAFETY: every entry is a dictionary of CFString keys to CFType values.
        let list =
            unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFType>>>(list) };
        let mut out = Vec::new();
        for dict in list.iter() {
            // SAFETY: the keys are the CGWindow constants, valid for the process lifetime.
            let (layer, pid, bounds) = unsafe {
                (
                    dict.get(kCGWindowLayer),
                    dict.get(kCGWindowOwnerPID),
                    dict.get(kCGWindowBounds),
                )
            };
            let number = |v: Option<CFRetained<CFType>>| {
                v.and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_cgfloat))
            };
            let (Some(pid), Some(bounds)) = (number(pid), bounds) else {
                continue;
            };
            let Some(bounds) = bounds.downcast_ref::<CFDictionary>() else {
                continue;
            };
            let mut rect = CGRect::default();
            // SAFETY: `rect` is a valid out-pointer; `bounds` is a rect dictionary.
            let read =
                unsafe { CGRectMakeWithDictionaryRepresentation(Some(bounds), &raw mut rect) };
            let (width, height) = (rect.size.width.round(), rect.size.height.round());
            if number(layer) != Some(0.0) || !read || width < 1.0 || height < 1.0 {
                continue;
            }
            if let Some(frame) = Rect::new(
                rect.origin.x.round() as i32,
                rect.origin.y.round() as i32,
                width as u32,
                height as u32,
            ) {
                out.push(ScreenWindow {
                    pid: pid as u32,
                    frame,
                });
            }
        }
        Some(out)
    }

    fn warp_pointer(&self, x: i32, y: i32) -> Result<(), AxError> {
        if self.restricted() {
            return Err(AxError::ActionUnsupported);
        }
        let point = CGPoint {
            x: f64::from(x),
            y: f64::from(y),
        };
        // Public API, no TCC grant; the cursor keeps its position, the event suppression
        // interval after a warp is the system default.
        if CGWarpMouseCursorPosition(point) == CGError::Success {
            Ok(())
        } else {
            Err(AxError::Failure)
        }
    }

    fn supports_pick(&self) -> bool {
        true
    }

    fn stage_manager_enabled(&self) -> bool {
        let key = CFString::from_str("GloballyEnabled");
        let domain = CFString::from_str("com.apple.WindowManager");
        // SAFETY: both strings outlive the call; the optional existence out-pointer is null.
        unsafe { CFPreferencesGetAppBooleanValue(&key, &domain, std::ptr::null_mut()) }
    }

    fn native_drag_tiling_enabled(&self) -> bool {
        // Keys of `com.apple.WindowManager` (macOS 15+, the app's floor is 27). An absent
        // key is the system default, which is on; only an explicit `false` turns it off.
        let domain = CFString::from_str("com.apple.WindowManager");
        [
            "EnableTilingByEdgeDrag",
            "EnableTilingOptionAccelerator",
            "EnableTopTilingByEdgeDrag",
        ]
        .into_iter()
        .any(|name| {
            let key = CFString::from_str(name);
            let mut valid = 0;
            // SAFETY: both strings outlive the call; `valid` is a live out-pointer.
            let on = unsafe { CFPreferencesGetAppBooleanValue(&key, &domain, &raw mut valid) };
            valid == 0 || on
        })
    }

    fn begin_pick(&self, sink: super::super::PickSink) -> Result<(), AxError> {
        // The hit-test under the click is an Accessibility call; without the grant no overlay
        // is worth showing.
        self.authorize_write()?;
        let registry = self.registry.clone();
        pick::begin(Box::new(move |end| {
            sink(end.and_then(|(x, y)| window_at(&registry, x, y)));
        }))
    }

    fn cancel_pick(&self) {
        pick::cancel();
    }

    fn displays(&self) -> Result<Vec<AxDisplaySnapshot>, DisplayReadError> {
        let mut ids = [0u32; 32];
        let mut count = 0u32;
        // SAFETY: the buffer holds `ids.len()` entries and `count` is a valid out-pointer.
        let code =
            unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &raw mut count) };
        if code.0 != 0 {
            return Err(AxError::Failure.into());
        }
        let main = CGMainDisplayID();
        let screens = screens(CGDisplayBounds(main).size.height);
        let listed: Vec<(u32, u32)> = ids
            .iter()
            .take(count as usize)
            .map(|&id| (id, CGDisplayMirrorsDisplay(id)))
            .collect();
        without_mirrors(&listed)
            .into_iter()
            .map(|id| -> Result<AxDisplaySnapshot, DisplayReadError> {
                let b = CGDisplayBounds(id);
                let area = Rect::new(
                    px(b.origin.x),
                    px(b.origin.y),
                    extent(b.size.width),
                    extent(b.size.height),
                )
                .ok_or(AxError::NoValue)?;
                // No screen: off the main thread, or AppKit has not caught up with a display
                // reconfiguration yet. Nothing is invented for it; the next read retries.
                let screen = screen_info_of(id, area, &screens);
                let uuid = display_uuid(id);
                Ok(AxDisplaySnapshot {
                    output_id: tessera_backend::output_id_from_identity(
                        uuid.as_deref(),
                        screen.map(|s| s.name.as_str()),
                    )
                    .ok_or(DisplayReadError::IdentityUnknown)?,
                    // No screen: no name; tessera-ui labels the monitor from its id.
                    name: screen.map_or_else(String::new, |s| s.name.clone()),
                    full_area: area,
                    work_area: screen
                        .map(|s| s.visible)
                        .ok_or(DisplayReadError::OffMainThread),
                    primary: id == main,
                    scale: screen.map_or(Err(DisplayReadError::OffMainThread), |s| s.scale),
                    builtin: CGDisplayIsBuiltin(id),
                    rotation: rotation_of(CGDisplayRotation(id)),
                    uuid,
                    edid_numbers: tessera_backend::Redacted([
                        CGDisplayVendorNumber(id),
                        CGDisplayModelNumber(id),
                        CGDisplaySerialNumber(id),
                    ]),
                    size_mm: {
                        let size = CGDisplayScreenSize(id);
                        (extent(size.width), extent(size.height))
                    },
                })
            })
            .collect()
    }

    fn windows(&self) -> Result<Vec<AxWindowSnapshot>, AxError> {
        let guard = begin_enumeration(&self.registry);
        let scan = self.scan_apps();
        self.record_scan(&scan);
        let ScanOutcome {
            fresh,
            off_list,
            failed,
            ..
        } = scan;
        // The scan ran without the lock, so it may have missed a window the observer interned
        // while it ran, or a window of an app that did not answer; TopLevelTracker tombstones
        // close the enumeration-versus-destroy race.
        let (scanned_ids, unmatched, scanned) = {
            let mut tracked = lock(&self.registry);
            let (scanned_ids, unmatched_ids) = tracked.seed_scan(fresh, |a, b| a == b);
            DropGuard::dismiss(guard);
            let unmatched: Vec<Entry<Element>> = unmatched_ids
                .iter()
                .filter_map(|id| tracked.get(*id))
                .cloned()
                .collect();
            let scanned: Vec<Entry<Element>> = scanned_ids
                .iter()
                .filter_map(|id| tracked.get(*id))
                .cloned()
                .collect();
            (scanned_ids, unmatched, scanned)
        };
        #[cfg(feature = "test-doubles")]
        if let Some(owned) = &self.owned {
            owned.register(&scanned);
        }
        let off_list_ids: HashSet<WindowId> = scanned_ids
            .iter()
            .zip(&off_list)
            .filter_map(|(id, off)| off.then_some(*id))
            .collect();
        let mut last = lock(&self.last_known);
        let mut windows = Vec::with_capacity(scanned.len());
        let mut gone = Vec::new();
        for entry in &unmatched {
            if self.is_gone_unless_failed(&entry.element, &failed) {
                gone.push(entry.id);
            } else if let Some(state) = last.get(entry.id) {
                let list_failed = failed.contains(&entry.pid);
                last.set_stale(entry.id, list_failed);
                windows.push(replayed(state, !list_failed));
            }
        }
        for (entry, read) in self.read_scanned(scanned) {
            match last.settle(
                entry.id,
                read,
                |error| error.failure(),
                || self.is_gone_unless_failed(&entry.element, &failed),
            ) {
                Settled::Fresh(state) => windows.push(state),
                Settled::Stale(state) => windows.push(replayed(state, false)),
                Settled::Gone => gone.push(entry.id),
                Settled::Unread => {}
            }
        }
        {
            let mut tracked = lock(&self.registry);
            for id in gone {
                tracked.destroyed(id);
            }
            last.retain(|id| tracked.get(id).is_some());
        }
        mark_off_list(&mut windows, &off_list_ids);
        drop(last);
        self.inventory_ready.store(true, Ordering::Release);
        Ok(windows)
    }

    fn window(&self, id: WindowId) -> Result<AxWindowSnapshot, AxError> {
        let (element, pid, app_id) = self.element(id)?;
        snapshot(&Entry {
            id,
            pid,
            app_id,
            element: Element(element),
        })
    }

    fn is_attribute_settable(&self, id: WindowId, attr: AxAttribute) -> Result<bool, AxError> {
        let (el, _, _) = self.element(id)?;
        settable(&el, &CFString::from_str(attr.as_str()))
    }

    fn set_position(&self, id: WindowId, x: i32, y: i32) -> Result<(), AxError> {
        // SAFETY: `CGPoint` matches `AXValueType::CGPoint`.
        let v = unsafe {
            make_ax_value(
                AXValueType::CGPoint,
                CGPoint {
                    x: f64::from(x),
                    y: f64::from(y),
                },
            )?
        };
        self.write(id, AxAttribute::Position, v.as_ref())
    }

    fn set_size(&self, id: WindowId, width: u32, height: u32) -> Result<(), AxError> {
        // SAFETY: `CGSize` matches `AXValueType::CGSize`.
        let v = unsafe {
            make_ax_value(
                AXValueType::CGSize,
                CGSize {
                    width: f64::from(width),
                    height: f64::from(height),
                },
            )?
        };
        self.write(id, AxAttribute::Size, v.as_ref())
    }

    fn set_focused(&self, id: WindowId, raise_first: bool) -> Result<(), AxError> {
        self.authorize_write()?;
        let (el, pid, _) = self.element(id)?;
        if raise_first {
            // SAFETY: valid element and CFString.
            let _ = unsafe { el.perform_action(&CFString::from_str("AXRaise")) };
        }
        // Keyboard focus follows the frontmost app: activate the owner first (best effort;
        // the session reads `AXFrontmost` back and reports a refusal).
        // SAFETY: a valid pid; the call has no other preconditions.
        let app = unsafe { AXUIElement::new_application(pid as i32) };
        // SAFETY: valid element, CFString and CFBoolean.
        let _ = unsafe {
            app.set_attribute_value(
                &CFString::from_str("AXFrontmost"),
                CFBoolean::new(true).as_ref(),
            )
        };
        let _ = self.write(id, AxAttribute::Main, CFBoolean::new(true).as_ref());
        // macOS 27.3 windows refuse `AXFocused` (not settable); `AXMain` plus the app's
        // `AXFrontmost` and `AXRaise` carry the focus, and the session rereads the result.
        let _ = self.write(id, AxAttribute::Focused, CFBoolean::new(true).as_ref());
        if !raise_first {
            // SAFETY: valid element and CFString.
            let _ = unsafe { el.perform_action(&CFString::from_str("AXRaise")) };
        }
        Ok(())
    }

    fn app_frontmost(&self, id: WindowId) -> Result<bool, AxError> {
        let (_, pid, _) = self.element(id)?;
        // SAFETY: a valid pid; the call has no other preconditions.
        let app = unsafe { AXUIElement::new_application(pid as i32) };
        Ok(read_bool(&app, AxAttribute::Custom("AXFrontmost")))
    }
    fn app_focused_window_is(&self, id: WindowId) -> Result<bool, AxError> {
        let (window, pid, _) = self.element(id)?;
        // SAFETY: a valid pid; the call has no other preconditions.
        let app = unsafe { AXUIElement::new_application(pid as i32) };
        let focused = copy(&app, AxAttribute::Custom("AXFocusedWindow"))?
            .downcast::<AXUIElement>()
            .map_err(|_| AxError::NoValue)?;
        let (focused, window): (&CFType, &CFType) = (focused.as_ref(), window.as_ref());
        Ok(focused == window)
    }

    fn is_minimized(&self, id: WindowId) -> Result<bool, AxError> {
        let (element, _, _) = self.element(id)?;
        // The inventory defaults an unreadable flag to false. That cannot confirm a restore.
        copy(&element, AxAttribute::Minimized)?
            .downcast_ref::<CFBoolean>()
            .map(CFBoolean::as_bool)
            .ok_or(AxError::NoValue)
    }

    fn set_minimized(&self, id: WindowId, minimized: bool) -> Result<(), AxError> {
        self.write(
            id,
            AxAttribute::Minimized,
            CFBoolean::new(minimized).as_ref(),
        )
    }

    fn set_fullscreen(&self, id: WindowId, fullscreen: bool) -> Result<(), AxError> {
        // `AXFullScreen` owns a dedicated Space on the window's own display
        // (AppKit fullscreen semantics): no frame write precedes it, so a
        // multi-display window never jumps to the main display.
        self.write(
            id,
            AxAttribute::Fullscreen,
            CFBoolean::new(fullscreen).as_ref(),
        )
    }

    fn enhanced_user_interface(&self, id: WindowId) -> Result<bool, AxError> {
        let (_, pid, _) = self.element(id)?;
        // SAFETY: valid pid from registry.
        let app = unsafe { AXUIElement::new_application(pid as i32) };
        let attr_name = CFString::from_str("AXEnhancedUserInterface");
        let mut out: *const CFType = std::ptr::null();
        // SAFETY: `out` outlives the call.
        let code = unsafe { app.copy_attribute_value(&attr_name, NonNull::from(&mut out)) };
        match check(code) {
            Ok(()) => {
                let Some(ptr) = NonNull::new(out.cast_mut()) else {
                    return Ok(false);
                };
                // SAFETY: "Copy" rule.
                let val = unsafe { CFRetained::from_raw(ptr) };
                Ok(val
                    .downcast_ref::<CFBoolean>()
                    .map(CFBoolean::as_bool)
                    .unwrap_or(false))
            }
            // When the application does not support this attribute or has no value,
            // treat as false so frame writes proceed normally.
            Err(AxError::AttributeUnsupported | AxError::NoValue) => Ok(false),
            Err(err) => Err(err),
        }
    }

    fn set_enhanced_user_interface(&self, id: WindowId, enabled: bool) -> Result<(), AxError> {
        self.authorize_write()?;
        let (_, pid, _) = self.element(id)?;
        // SAFETY: valid pid from registry.
        let app = unsafe { AXUIElement::new_application(pid as i32) };
        let attr_name = CFString::from_str("AXEnhancedUserInterface");
        let val = CFBoolean::new(enabled);
        // SAFETY: `attr_name` and `val` are valid CF objects for the call.
        let code = unsafe { app.set_attribute_value(&attr_name, val.as_ref()) };
        check(code)
    }
}
