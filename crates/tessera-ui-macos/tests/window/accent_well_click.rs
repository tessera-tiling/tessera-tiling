// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer click on the accent colour well opens the system colour panel, and a colour picked
//! there reaches the settings as `SetAccentColor(#rrggbb)`.
//!
//! The click is an event of this process, sent to its own window. It never goes through the
//! session, where another window under the pointer would take it.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSColor, NSColorPanel, NSColorWell, NSEvent, NSEventMask,
        NSEventModifierFlags, NSEventType, NSView, NSWindow,
    };
    use objc2_foundation::NSPoint;
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// A left click on the middle of `view`, sent to `window` inside this process.
    fn click(app: &NSApplication, window: &NSWindow, view: &NSView) {
        let rect = view.convertRect_toView(view.bounds(), None);
        let point = NSPoint::new(
            rect.origin.x + rect.size.width / 2.0,
            rect.origin.y + rect.size.height / 2.0,
        );
        let event = |kind| {
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind,
                point,
                NSEventModifierFlags::empty(),
                0.0,
                window.windowNumber(),
                None,
                0,
                1,
                1.0,
            )
            .expect("a mouse event")
        };
        // A control that follows the pointer takes the release from the queue of the application.
        app.postEvent_atStart(&event(NSEventType::LeftMouseUp), true);
        let content = window.contentView().expect("the window has content");
        // SAFETY: the content view is alive, and its superview is the frame of the window.
        let frame = unsafe { content.superview() }.expect("the frame of the window");
        let hit = content
            .hitTest(frame.convertPoint_fromView(point, None))
            .expect("a view under the pointer");
        assert!(hit.isDescendantOf(view), "{hit:?} covers the control");
        window.sendEvent(&event(NSEventType::LeftMouseDown));
        // SAFETY: the default run-loop mode name is a valid static string.
        let mode = unsafe { objc2_foundation::NSDefaultRunLoopMode };
        // One that does not follow it gets the release here: a bare run loop gives no event out.
        while let Some(event) =
            app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, None, mode, true)
        {
            app.sendEvent(&event);
        }
    }

    fn until(what: &str, mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !ready() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            crate::common::spin_for(0.1);
        }
    }

    pub fn main() {
        // The colour panel can take the keyboard.
        tessera_backend_test_support::live_session::needs_disposable_desktop("accent_well_click");
        // Nobody works here, and AppKit can hide the panel of a program that is not active.
        tessera_ui_platform_macos::runloop::set_activation_tap(None);
        let mtm = MainThreadMarker::new().expect("the runner owns the main thread");
        let app = NSApplication::sharedApplication(mtm);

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
        crate::common::take_focus(&window);
        let content = window.contentView().expect("the window has content");
        let well = crate::common::find(&content, &|view: &NSView| {
            view.downcast_ref::<NSColorWell>().is_some()
        })
        .expect("the Application page has a colour well");
        let well = well.downcast_ref::<NSColorWell>().expect("a colour well");
        let panel = NSColorPanel::sharedColorPanel(mtm);
        panel.setAlphaValue(0.0);
        // It is transparent, not away: a click of the person at the computer goes through it.
        panel.setIgnoresMouseEvents(true);
        // The row of the well can stand below the part of the page that shows.
        well.scrollRectToVisible(well.bounds());
        crate::common::settle(&window);
        click(&app, &window, well);
        until("the colour panel to open", || {
            well.isActive() && panel.isVisible()
        });

        panel.setColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.8, 0.2, 0.4, 1.0,
        ));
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
        assert_eq!(picked, "#cc3366", "the settings take the picked colour");
        println!("test a_click_on_the_accent_well_opens_the_panel_and_a_pick_is_written ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
