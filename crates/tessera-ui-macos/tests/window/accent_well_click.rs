// SPDX-License-Identifier: GPL-3.0-or-later
//! A real pointer click (CGEvent) on the accent colour well opens the system colour panel, and a
//! click on the panel's wheel reaches the settings as `SetAccentColor(#rrggbb)`.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. Needs a
//! macOS session with a window server and the Accessibility grant that lets a process post
//! events: without it the run prints UNRUN (owner-blocked) and passes nothing.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSColorPanel, NSColorWell, NSEventMask,
        NSScreen, NSView, NSWindow,
    };
    use objc2_core_foundation::{CGPoint, CGRect};
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
        CGEventType, CGMouseButton,
    };
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode};
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
    }

    /// Runs the application's event queue for `seconds`: events the window server delivers reach
    /// the windows only through `sendEvent`, which a bare run loop never calls.
    fn pump(seconds: f64) {
        let mtm = MainThreadMarker::new().expect("the runner owns the main thread");
        let app = NSApplication::sharedApplication(mtm);
        let until = NSDate::dateWithTimeIntervalSinceNow(seconds);
        // SAFETY: the default run-loop mode name is a valid static string.
        let mode = unsafe { NSDefaultRunLoopMode };
        while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            mode,
            true,
        ) {
            app.sendEvent(&event);
        }
    }

    /// A left click at `point` (top-left origin screen points).
    fn click(point: CGPoint) {
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
        for kind in [
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
        ] {
            let event =
                CGEvent::new_mouse_event(source.as_deref(), kind, point, CGMouseButton::Left)
                    .expect("a mouse event");
            CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, 1);
            CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&event));
            pump(0.15);
        }
    }

    /// `rect` of `window` in screen points with a top-left origin.
    fn on_screen(window: &NSWindow, view: &NSView, rect: CGRect, mtm: MainThreadMarker) -> CGPoint {
        let in_window = view.convertRect_toView(rect, None);
        let screen = window.convertRectToScreen(in_window);
        let height = NSScreen::screens(mtm).objectAtIndex(0).frame().size.height;
        CGPoint::new(
            screen.origin.x + screen.size.width / 2.0,
            height - (screen.origin.y + screen.size.height / 2.0),
        )
    }

    fn until(what: &str, mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !ready() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            pump(0.1);
        }
    }

    pub fn main() {
        // SAFETY: a plain query of the process's Accessibility grant.
        if !unsafe { AXIsProcessTrusted() } {
            tessera_backend_test_support::live_session::unrun(
                "accent_well_click",
                "Accessibility",
                "this process may not post events (Accessibility grant) - owner-blocked",
            );
            return;
        }
        let mtm = MainThreadMarker::new().expect("the runner owns the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        // The case needs the product policy: a shown window makes the app regular (Dock tile).
        tessera_ui_macos::set_shown_window_policy(NSApplicationActivationPolicy::Regular);

        let changes = Rc::new(RefCell::new(Vec::<PreferencesChange>::new()));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let localizer = Localizer::with_locale("en");
        let mut model = crate::common::mac_model(&localizer);
        model.general.accent_follow = false;
        model.general.accent_color = "#336699".into();
        let snapshot = model.clone();
        let sink = Rc::clone(&changes);
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Application);
        // A real click needs the window on screen and receiving the pointer.
        window.setAlphaValue(1.0);
        window.setIgnoresMouseEvents(false);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        window.makeKeyAndOrderFront(None);
        window.displayIfNeeded();
        crate::common::settle(&window);
        until("the window to become key", || {
            app.isActive() && window.isKeyWindow()
        });
        pump(0.1);
        let content = window.contentView().expect("the window has content");
        let well = crate::common::find(&content, &|view: &NSView| {
            view.downcast_ref::<NSColorWell>().is_some()
        })
        .expect("the Application page has a colour well");
        let target = on_screen(&window, &well, well.bounds(), mtm);
        click(target);
        let panel = NSColorPanel::sharedColorPanel(mtm);
        until("the colour panel to open", || panel.isVisible());

        // The wheel is the big circle in the upper middle of the panel; pick off its centre.
        let frame = panel.frame();
        let height = NSScreen::screens(mtm).objectAtIndex(0).frame().size.height;
        let spot = CGPoint::new(
            frame.origin.x + frame.size.width * 0.62,
            height - (frame.origin.y + frame.size.height * 0.68),
        );
        click(spot);
        until("the pick to reach the settings", || {
            changes
                .borrow()
                .iter()
                .any(|change| matches!(change, PreferencesChange::SetAccentColor(_)))
        });
        let picked = changes
            .borrow()
            .iter()
            .find_map(|change| match change {
                PreferencesChange::SetAccentColor(hex) => Some(hex.clone()),
                _ => None,
            })
            .expect("a pick");
        panel.close();
        window.close();
        assert!(
            tessera_ui::accent::parse_hex_rgb(&picked).is_some() && picked != "#336699",
            "the click picked a new colour, got {picked}"
        );
        println!(
            "test a_real_click_on_the_accent_well_opens_the_panel_and_a_pick_is_written ... ok"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
