// SPDX-License-Identifier: GPL-3.0-or-later
//! The decorative images of the Preferences sidebar, of the Accessibility permissions page and
//! of the HUD stay out of the accessibility tree: each sits next to a text that already says
//! what it means, and its SF Symbol's own description is English whatever the interface
//! language, so VoiceOver would read "hide" or "sparkle" under pt-BR.
//!
//! `harness = false`: the views only exist on the process main thread, which libtest never
//! gives a test. The preferences window is opened through the application's own action, made
//! transparent and click-through before the run loop can draw it, and closed at the end; the
//! permissions page view is built off screen. Needs a macOS session with a window server.
//!
//! The tree read here is the one AppKit serves to assistive apps (`accessibilityChildren`,
//! which skips ignored elements); what VoiceOver speaks needs a Mac with VoiceOver on.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSScreen, NSView,
        NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::preferences::HUD_TIMEOUT;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{
        OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WindowPlacement,
        WorkspaceAssignmentRow,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::{ActionBus, AppLifecycle, HudSurface, PreferencesHost};
    use tessera_ui_macos::preferences::permission::view::permission_page;
    use tessera_ui_macos::{AppKitHudSurface, AppKitRuntimeAdapter};

    /// `element`'s accessibility attribute `name`, read the way an assistive app reads it: the
    /// attribute API also answers for AppKit's own elements (table rows) that have no
    /// `NSAccessibility` protocol getters.
    fn attribute(element: &AnyObject, name: &str) -> Option<Retained<AnyObject>> {
        // SAFETY: every element of the AppKit accessibility tree answers
        // `accessibilityAttributeValue:`, on the main thread.
        unsafe { msg_send![element, accessibilityAttributeValue: &*NSString::from_str(name)] }
    }

    fn string(element: &AnyObject, name: &str) -> String {
        attribute(element, name)
            .and_then(|value| value.downcast::<NSString>().ok())
            .map(|value| value.to_string())
            .unwrap_or_default()
    }

    /// Every element of the accessibility tree under `element` whose role is `AXImage`, as
    /// `image "<description>"` lines.
    fn images(element: &AnyObject, found: &mut Vec<String>) {
        if string(element, "AXRole") == "AXImage" {
            found.push(format!("image \"{}\"", string(element, "AXDescription")));
        }
        let children =
            attribute(element, "AXChildren").and_then(|value| value.downcast::<NSArray>().ok());
        for child in children.into_iter().flatten() {
            images(&child, found);
        }
    }

    fn the_permission_page_announces_no_image(localizer: &Localizer) {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let (page, _panel) = permission_page(mtm, localizer, DrawnValues::DEFAULT, || {}, || {});
        let window = off_screen_window(mtm, &page);
        let mut found = Vec::new();
        images(&page, &mut found);
        window.close();
        assert!(
            found.is_empty(),
            "the permissions page announces decorative images:\n{}",
            found.join("\n")
        );
    }

    /// An off-screen window holding `root`, so AppKit builds its accessibility tree.
    fn off_screen_window(mtm: MainThreadMarker, root: &NSView) -> Retained<NSWindow> {
        // SAFETY: a plain titled window on the main thread, released by `close`.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(
                    NSPoint::new(-10_000.0, -10_000.0),
                    NSSize::new(640.0, 640.0),
                ),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is closed by the test, which keeps its own reference.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.setContentView(Some(root));
        root.layoutSubtreeIfNeeded();
        spin();
        window
    }

    /// A window to list on the Areas and windows page (its row shows the application's icon)
    /// and an area rule on the Rules page (its row shows the drag grip).
    fn model() -> PreferencesModel {
        let mut model = PreferencesModel::new(&Localizer::with_locale("pt-BR"));
        model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
            enabled: true,
            id: "mail".to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            ),
        }];
        model
    }

    fn listed() -> OpenWindows {
        OpenWindows::Listed(vec![OpenWindowRow {
            app_name: None,
            size: None,
            app: "Mail".to_owned(),
            instance: "mail".to_owned(),
            title: Some("Mail window".to_owned()),
            placement: Some(WindowPlacement::new(
                tessera_core::layout::WindowId::new(1),
                0,
            )),
            workspace: Some(0),
            identity: Default::default(),
        }])
    }

    /// The pages with decorative images besides the sidebar's own.
    const PAGES: [SectionId; 3] = [SectionId::Session, SectionId::Rules, SectionId::About];

    fn the_preferences_window_announces_no_image(adapter: &AppKitRuntimeAdapter) {
        let app = NSApplication::sharedApplication(
            MainThreadMarker::new().expect("the test owns the main thread"),
        );
        let mut found = Vec::new();
        for section in PAGES {
            adapter.activate_action(&preferences_page_action(section));
            let failures = adapter.take_failures();
            assert!(failures.is_empty(), "the window did not open: {failures:?}");
            let window = app
                .windows()
                .into_iter()
                .find(|window| window.isVisible())
                .expect("the preferences window is on screen");
            // Before the run loop turns, so the window is never drawn on the screen.
            window.setAlphaValue(0.0);
            window.setIgnoresMouseEvents(true);
            for _ in 0..6 {
                spin();
            }
            let mut on_page = Vec::new();
            images(
                &window.contentView().expect("the window has content"),
                &mut on_page,
            );
            found.extend(
                on_page
                    .into_iter()
                    .map(|line| format!("{section:?}: {line}")),
            );
            window.close();
        }
        assert!(
            found.is_empty(),
            "the preferences window announces decorative images:\n{}",
            found.join("\n")
        );
    }

    /// The main screen's visible frame in screen-root space (top-left origin, y down): the
    /// area the core hands the HUD.
    fn main_screen_area() -> tessera_core::geometry::Rect {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let primary = NSScreen::screens(mtm).iter().next().expect("a screen");
        let view = NSScreen::mainScreen(mtm)
            .expect("a main screen")
            .visibleFrame();
        tessera_core::geometry::Rect::new(
            view.origin.x.round() as i32,
            (primary.frame().size.height - view.origin.y - view.size.height).round() as i32,
            view.size.width.round() as u32,
            view.size.height.round() as u32,
        )
        .expect("a screen has an area")
    }

    /// The HUD's layout thumbnail, and the notice without one.
    fn the_hud_announces_no_image() {
        let app = NSApplication::sharedApplication(
            MainThreadMarker::new().expect("the test owns the main thread"),
        );
        let english = std::sync::Arc::new(Localizer::with_locale("en"));
        let hud = AppKitHudSurface::new(
            HUD_TIMEOUT,
            english.clone(),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        let mut found = Vec::new();
        for notice in [
            HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Wide"),
            HudNotice::layout_card(LayoutId::Wide, None, None, &english),
        ] {
            hud.place_within(main_screen_area());
            hud.show(&Hud::tree(&notice));
            let panel = crate::common::shown_cards(app.mtm())
                .into_iter()
                .next()
                .expect("the HUD panel is on screen");
            crate::common::make_invisible(&panel);
            spin();
            let badge = panel.childWindows().and_then(|all| all.firstObject());
            for window in [panel, badge.expect("the badge")] {
                images(&window.contentView().expect("content"), &mut found);
            }
            hud.destroy();
        }
        assert!(
            found.is_empty(),
            "the HUD announces decorative images:\n{}",
            found.join("\n")
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(listed),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        the_preferences_window_announces_no_image(&adapter);
        println!("test the_preferences_window_announces_no_image ... ok");
        the_permission_page_announces_no_image(&Localizer::with_locale("pt-BR"));
        println!("test the_permission_page_announces_no_image ... ok");
        the_hud_announces_no_image();
        println!("test the_hud_announces_no_image ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
