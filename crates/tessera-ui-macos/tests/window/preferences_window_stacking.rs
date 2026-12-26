// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window stacks like any other window of the session and the HUD above the
//! others: the core declares the value (`tessera_ui::stacking`), the library maps it to the
//! AppKit window level and never decides it.
//!
//! `harness = false`: the windows only exist on the process main thread. The preferences
//! window is opened through the application's preferences action and made transparent before
//! the run loop can draw it; the HUD panel is shown the same way. Both are closed at the end.
//! Needs a macOS session with a window server.

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::ClassType;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSFloatingWindowLevel, NSNormalWindowLevel,
        NSPanel, NSScreen, NSWindow,
    };
    use objc2_foundation::NSObjectProtocol;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, HudSurface, PreferencesHost};
    use tessera_ui_macos::{AppKitHudSurface, AppKitRuntimeAdapter};

    /// The preferences window of the session, on screen and out of the reader's way.
    fn open_preferences(app: &NSApplication) -> Option<Retained<NSWindow>> {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        adapter.configure_preferences(
            model.clone(),
            Rc::new(move || model.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Session));
        spin();
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible() && !window.isKindOfClass(NSPanel::class()))?;
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        Some(window)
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

    /// The HUD panel of the same session, on screen and out of the reader's way.
    fn show_hud(app: &NSApplication) -> Option<Retained<NSWindow>> {
        let words = Localizer::with_locale("en");
        let hud = AppKitHudSurface::new(
            tessera_ui::preferences::HUD_TIMEOUT,
            Arc::new(Localizer::with_locale("en")),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        let notice = HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &words);
        hud.place_within(main_screen_area());
        hud.show(&Hud::tree(&notice));
        spin();
        let panel = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible() && window.isKindOfClass(NSPanel::class()))?;
        panel.setAlphaValue(0.0);
        Some(panel)
    }

    /// The preferences window is at the normal window level and the HUD above it.
    fn the_preferences_window_is_normal_and_the_hud_is_above(app: &NSApplication) -> Vec<String> {
        let mut broken = Vec::new();
        let Some(window) = open_preferences(app) else {
            return vec!["the preferences window is not on screen".to_owned()];
        };
        let level = window.level();
        if level != NSNormalWindowLevel {
            broken.push(format!(
                "the preferences window is at level {level}, not the normal one"
            ));
        }
        let Some(panel) = show_hud(app) else {
            return vec!["the HUD panel is not on screen".to_owned()];
        };
        let hud_level = panel.level();
        if hud_level != NSFloatingWindowLevel {
            broken.push(format!(
                "the HUD panel is at level {hud_level}, not the floating one"
            ));
        }
        if hud_level <= level {
            broken.push(format!(
                "the HUD panel at level {hud_level} is not above the window at {level}"
            ));
        }
        panel.close();
        window.close();
        spin();
        broken
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let broken = the_preferences_window_is_normal_and_the_hud_is_above(&app);
        if broken.is_empty() {
            println!("test the_preferences_window_is_normal_and_the_hud_is_above ... ok");
        } else {
            println!("test the_preferences_window_is_normal_and_the_hud_is_above ... FAILED");
        }
        let open: Vec<String> = app
            .windows()
            .iter()
            .filter(|window| window.isVisible())
            .map(|window| {
                format!(
                    "{:?} {} level {} frame {:?}",
                    window.title(),
                    window.class().name().to_string_lossy(),
                    window.level(),
                    window.frame()
                )
            })
            .collect();
        assert!(
            open.is_empty(),
            "every window is closed at the end: {open:?}"
        );
        assert!(broken.is_empty(), "{}", broken.join("\n"));
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
