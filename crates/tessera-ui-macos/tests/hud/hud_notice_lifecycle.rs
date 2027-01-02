// SPDX-License-Identifier: GPL-3.0-or-later
//! The on-screen notice as a person meets it: it never takes the focus, VoiceOver hears the
//! summary once, it goes away after its timeout, and an earlier notice's timer never
//! hides a later one.
//!
//! `harness = false`: the panel only exists on the process main thread. Needs a macOS
//! session with a window server.

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{spin, spin_for};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSScreen, NSWindow};

    use tessera_core::geometry::Rect as Area;

    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::{HudHost, HudSurface};
    use tessera_ui_macos::{AppKitHudSurface, AppKitRuntimeAdapter};

    fn notice(text: &str) -> HudNotice {
        HudNotice::told(tessera_ui::toolkit::component::Level::Info, text.to_owned())
    }

    fn surface(timeout: Duration) -> AppKitHudSurface {
        AppKitHudSurface::new(
            timeout,
            Arc::new(Localizer::with_locale("en")),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
    }

    fn panels(app: &NSApplication) -> Vec<objc2::rc::Retained<NSWindow>> {
        crate::common::shown_cards(app.mtm())
    }

    /// Shows `notice` on the main screen. The core hands the area over; the library picks none.
    fn show(hud: &dyn HudSurface, notice: &HudNotice) {
        hud.place_within(main_area());
        hud.show(&Hud::tree(notice));
    }

    fn main_area() -> Area {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let primary = NSScreen::screens(mtm).iter().next().expect("a screen");
        let view = NSScreen::mainScreen(mtm)
            .expect("a main screen")
            .visibleFrame();
        // Screen-root space: origin at the top-left of the primary screen, y down.
        Area::new(
            view.origin.x.round() as i32,
            (primary.frame().size.height - view.origin.y - view.size.height).round() as i32,
            view.size.width.round() as u32,
            view.size.height.round() as u32,
        )
        .expect("a screen has an area")
    }

    /// VoiceOver reads the summary once, and the panel never becomes key, so the
    /// focus stays where it was.
    fn the_notice_is_announced_once_and_never_takes_the_focus(app: &NSApplication) {
        let hud = surface(tessera_ui::preferences::HUD_TIMEOUT);
        let _ = crate::common::take_posted();
        let announced = notice("Layout: Tall");
        show(&hud, &announced);
        spin_for(0.05);
        assert_eq!(crate::common::take_posted(), vec![announced.text]);
        let shown = panels(app);
        assert_eq!(shown.len(), 1, "one panel on screen");
        assert!(!shown[0].isKeyWindow(), "the notice took the key focus");
        assert!(
            !shown[0].canBecomeKeyWindow(),
            "the notice may take the key focus"
        );
        assert!(
            !shown[0].canBecomeMainWindow(),
            "the notice may become main"
        );
        hud.destroy();
    }

    /// The notice hides by itself at the timeout the test sets, and not before it.
    fn a_notice_hides_after_its_timeout(app: &NSApplication) {
        let timeout = Duration::from_millis(400);
        let hud = surface(timeout);
        let start = Instant::now();
        show(&hud, &notice("Short"));
        assert_eq!(panels(app).len(), 1, "shown at once");
        while !panels(app).is_empty() && start.elapsed() < timeout * 5 {
            spin_for(0.01);
        }
        let hidden = start.elapsed();
        assert!(
            hidden >= timeout,
            "hidden after {hidden:?}, before {timeout:?}"
        );
        // The run loop fires a timer a few turns late, never hundreds of ms.
        assert!(
            hidden < timeout + Duration::from_millis(300),
            "still on screen {hidden:?} after a {timeout:?} timeout"
        );
    }

    /// Showing again before the first timer fires keeps the second notice for its own
    /// whole timeout.
    fn an_earlier_timer_does_not_hide_a_later_notice(app: &NSApplication) {
        let hud = surface(Duration::from_millis(300));
        show(&hud, &notice("First"));
        spin_for(0.2);
        show(&hud, &notice("Second"));
        spin_for(0.2); // past the first timer (0.3 s), before the second (0.5 s)
        assert_eq!(
            panels(app).len(),
            1,
            "the first timer hid the second notice"
        );
        spin_for(0.5);
        assert!(panels(app).is_empty(), "the second notice never left");
    }

    /// A HUD the AppKit host creates resolves its announcement with the supplied localizer.
    fn a_factory_created_notice_uses_its_localizer(app: &NSApplication) {
        let localizer = Arc::new(Localizer::with_locale("pt-BR"));
        let hud = AppKitRuntimeAdapter::new().create_hud(
            tessera_ui::preferences::HUD_TIMEOUT,
            Arc::clone(&localizer),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        let notice =
            HudNotice::layout_card(tessera_core::layout::LayoutId::Tall, None, None, &localizer);

        let _ = crate::common::take_posted();
        show(hud.as_ref(), &notice);
        spin_for(0.05);

        assert_eq!(
            crate::common::take_posted(),
            vec!["Layout: Principal à esquerda"]
        );
        hud.destroy();
        assert!(panels(app).is_empty());
    }

    /// A pressed card runs its action, goes away and stays away, for as long as it had left. No
    /// other window becomes key.
    fn a_pressed_card_stays_away(app: &NSApplication) {
        // Without motion the driver shows the card once, and no frame brings it back.
        tessera_ui_macos::set_reduce_motion_for_test(Some(false));
        let hud = surface(Duration::from_secs(8));
        hud.place_within(main_area());
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        crate::common::assert_notice_press(mtm, &hud);
        assert!(!app.isActive(), "the press activated the application");
        assert!(app.keyWindow().is_none(), "the press took the key focus");
        hud.destroy();
        tessera_ui_macos::set_reduce_motion_for_test(None);
    }

    /// The label of the button reads at 4.5:1 on the lightest card: the fill over a white desktop.
    pub fn button_ink() {
        use objc2_app_kit::{NSButton, NSColorSpace, NSView};
        use tessera_ui::{hud::NoticeAction, toolkit::component::TextRef, tray::TrayAction};
        fn button_of(view: &NSView) -> Option<objc2::rc::Retained<NSButton>> {
            view.subviews()
                .iter()
                .find_map(|child| button_of(&child).or_else(|| child.downcast::<NSButton>().ok()))
        }
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let app = NSApplication::sharedApplication(mtm);
        let hud = surface(Duration::from_secs(8));
        let told = notice("One setting was not used\nThe reason").with_actions(
            NoticeAction {
                label: TextRef::verbatim("View issues"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &Localizer::with_locale("en"),
        );
        show(&hud, &told);
        let button =
            button_of(&panels(&app)[0].contentView().expect("the card")).expect("a button");
        assert!(
            !button.isBordered(),
            "the bezel dims its label in the material"
        );
        let srgb = |color: &objc2_app_kit::NSColor| {
            let color = color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("an sRGB colour");
            [
                color.redComponent(),
                color.greenComponent(),
                color.blueComponent(),
                color.alphaComponent(),
            ]
        };
        let card = tessera_ui::hud::HUD_CARD_MATERIAL_FILL.resolve(true);
        let alpha = f64::from(card.alpha_percent) / 100.0;
        for pressed in [false, true] {
            button.highlight(pressed);
            assert_eq!(button.isHighlighted(), pressed);
            let [r, g, b, _] = srgb(&button.contentTintColor().expect("an ink"));
            let fill = button.layer().and_then(|layer| layer.backgroundColor());
            let fill =
                srgb(&objc2_app_kit::NSColor::colorWithCGColor(&fill.expect("a fill")).unwrap());
            let mut ground = [card.red, card.green, card.blue]
                .map(|c| f64::from(c) * alpha + 255.0 * (1.0 - alpha));
            for (under, over) in ground.iter_mut().zip(fill) {
                *under = *under * (1.0 - fill[3]) + 255.0 * over * fill[3];
            }
            let ratio = tessera_ui::wcag::contrast_ratio([255.0 * r, 255.0 * g, 255.0 * b], ground);
            assert!(
                ratio >= 4.5,
                "notice caption contrast with pressed={pressed}: {ratio:.2}:1"
            );
        }
        button.highlight(false);
        hud.destroy();
    }

    /// The window server gives a click in the room over the card, on the badge too, to a window
    /// below, and a click on the card to the card.
    fn a_click_in_the_room_goes_below(app: &NSApplication) {
        use objc2_app_kit::{NSBackingStoreType, NSWindowOrderingMode, NSWindowStyleMask};
        use objc2_foundation::NSPoint;
        use tessera_ui::hud::HUD_CARD;
        use tessera_ui::{hud::NoticeAction, toolkit::component::TextRef, tray::TrayAction};
        let hud = surface(Duration::from_secs(8));
        let told = notice("One setting was not used").with_actions(
            NoticeAction {
                label: TextRef::verbatim("View issues"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &Localizer::with_locale("en"),
        );
        let (actions, received) = std::sync::mpsc::channel();
        hud.input()
            .expect("the card accepts actions")
            .bind(Arc::new(move |action| actions.send(action).unwrap()));
        tessera_ui_macos::set_reduce_motion_for_test(Some(true));
        show(&hud, &told);
        tessera_ui_macos::set_reduce_motion_for_test(None);
        spin();
        let card = panels(app).remove(0);
        let badge = card
            .childWindows()
            .and_then(|all| all.firstObject())
            .expect("the badge");
        let image = badge
            .contentView()
            .and_then(|view| view.subviews().firstObject())
            .expect("the image");
        let seen = badge.convertRectToScreen(image.frame());
        let (frame, edge) = (card.frame(), card.frame().max().y);
        let outside = f64::from(HUD_CARD.badge_outside) / 2.0;
        let mtm = MainThreadMarker::new().expect("the main thread");
        // SAFETY: the test owns this main-thread window and orders it out before dropping it.
        let receiver = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                badge.frame(),
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        receiver.setLevel(card.level());
        receiver.orderWindow_relativeTo(NSWindowOrderingMode::Below, card.windowNumber());
        spin();
        let at = |x, y| {
            NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(NSPoint::new(x, y), 0, mtm)
        };
        let routing = || {
            [&*card, &*badge, &*receiver].map(|window| {
                (
                    window.windowNumber(),
                    window.frame(),
                    window.level(),
                    window.alphaValue(),
                    window.ignoresMouseEvents(),
                )
            })
        };
        for x in [seen.mid().x, frame.mid().x] {
            assert_eq!(
                at(x, edge + outside),
                receiver.windowNumber(),
                "the room did not route below at x={x}: {:?}",
                routing()
            );
            assert_eq!(
                at(x, edge - outside),
                card.windowNumber(),
                "the card did not take the point inside its top edge at x={x}: {:?}",
                routing()
            );
        }
        let button = crate::common::titled(&card.contentView().expect("card"), "View issues")
            .expect("notice action button");
        let point = card
            .convertRectToScreen(button.convertRect_toView(button.bounds(), None))
            .mid();
        assert_eq!(
            at(point.x, point.y),
            card.windowNumber(),
            "the button's window was not hit: {:?}",
            routing()
        );
        crate::layouts_detail_click::click(&card, &button, 0.5, 0.5);
        assert_eq!(received.try_recv(), Ok(TrayAction::OpenPreferences));
        hud.destroy();
        receiver.orderOut(None);
    }

    pub fn comparison() {
        use objc2::Message;
        use objc2::rc::Retained;
        use objc2_app_kit::{NSImageView, NSView};
        use tessera_core::layout::LayoutId;
        use tessera_ui::hud::HudPictureSource;
        fn pictures(view: &NSView, out: &mut Vec<Retained<NSImageView>>) {
            for child in view.subviews().iter() {
                if let Some(image) = child.downcast_ref::<NSImageView>()
                    && image
                        .image()
                        .is_some_and(|image| image.size().width >= 50.0)
                {
                    out.push(image.retain());
                }
                pictures(&child, out);
            }
        }
        let mtm = MainThreadMarker::new().expect("main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        tessera_ui_macos::set_reduce_motion_for_test(Some(false));
        let hud = surface(Duration::from_secs(10));
        let mut offer = notice("Swap offer\nThese windows do not fit");
        offer.comparison = Some((
            HudPictureSource::BuiltIn(LayoutId::Tall),
            HudPictureSource::BuiltIn(LayoutId::Grid),
        ));
        show(&hud, &offer);
        spin_for(0.1);
        let card = panels(&app).into_iter().next().expect("own HUD panel");
        let mut images = Vec::new();
        pictures(&card.contentView().unwrap(), &mut images);
        assert_eq!(images.len(), 2, "both comparison pictures are visible");
        let before: Vec<_> = images
            .iter()
            .map(|view| tessera_ui_test_support::macos::thumbnail::pixels(&view.image().unwrap()))
            .collect();
        assert!(
            before
                .iter()
                .all(|pixels| pixels.iter().any(|pixel| pixel[3] != 0))
        );
        spin_for(0.45);
        let moved_now =
            tessera_ui_test_support::macos::thumbnail::pixels(&images[0].image().unwrap());
        assert_ne!(before[0], moved_now, "current picture animates");
        spin_for(1.1);
        let after: Vec<_> = images
            .iter()
            .map(|view| tessera_ui_test_support::macos::thumbnail::pixels(&view.image().unwrap()))
            .collect();
        assert_ne!(before[1], after[1], "suggested picture animates");
        assert_ne!(after[0], after[1], "current and suggested layouts differ");
        let drawn = |app: &NSApplication| {
            let card = panels(app).into_iter().next().expect("own HUD panel");
            let mut images = Vec::new();
            pictures(&card.contentView().unwrap(), &mut images);
            images
                .iter()
                .map(|view| {
                    tessera_ui_test_support::macos::thumbnail::pixels(&view.image().unwrap())
                })
                .collect::<Vec<_>>()
        };
        spin_for(3.5);
        let settled = drawn(&app);
        spin_for(0.3);
        assert_eq!(settled, drawn(&app), "two passes end on the stills");
        tessera_ui_macos::set_reduce_motion_for_test(Some(true));
        show(&hud, &offer);
        spin_for(0.1);
        assert_eq!(settled, drawn(&app), "Reduce Motion shows the stills");
        tessera_ui_macos::set_reduce_motion_for_test(Some(false));
        spin_for(0.6);
        assert_eq!(
            settled,
            drawn(&app),
            "Reduce Motion is read when the offer opens"
        );
        show(&hud, &offer);
        spin_for(0.45);
        assert_ne!(settled, drawn(&app), "a new offer plays from the start");
        show(&hud, &notice("Receipt"));
        spin_for(0.3);
        assert!(drawn(&app).is_empty(), "the receipt keeps no old picture");
        let mut narrow = notice("Swap offer").with_actions(
            tessera_ui::hud::NoticeAction {
                label: tessera_ui::toolkit::component::TextRef::verbatim("Apply"),
                action: tessera_ui::tray::TrayAction::OpenPreferences,
            },
            None,
            &Localizer::with_locale("en"),
        );
        narrow.comparison = Some((
            HudPictureSource::BuiltIn(LayoutId::Tall),
            HudPictureSource::BuiltIn(LayoutId::Grid),
        ));
        hud.place_within(Area::new(0, 0, 140, 900).unwrap());
        hud.show(&Hud::tree(&narrow));
        spin_for(0.1);
        let card = panels(&app)
            .into_iter()
            .next()
            .expect("offer remains visible when artwork fails");
        assert!(crate::common::titled(&card.contentView().unwrap(), "Apply").is_some());
        hud.destroy();
        tessera_ui_macos::set_reduce_motion_for_test(None);
    }

    pub fn press() {
        tessera_backend_test_support::live_session::needs_disposable_desktop("hud_notice_press");
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        a_click_in_the_room_goes_below(&app);
        println!("test a_click_in_the_room_goes_below ... ok");
        a_pressed_card_stays_away(&app);
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        the_notice_is_announced_once_and_never_takes_the_focus(&app);
        println!("test the_notice_is_announced_once_and_never_takes_the_focus ... ok");
        a_factory_created_notice_uses_its_localizer(&app);
        println!("test a_factory_created_notice_uses_its_localizer ... ok");
        a_notice_hides_after_its_timeout(&app);
        println!("test a_notice_hides_after_its_timeout ... ok");
        an_earlier_timer_does_not_hide_a_later_notice(&app);
        println!("test an_earlier_timer_does_not_hide_a_later_notice ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}

#[cfg(target_os = "macos")]
pub fn run_press() {
    native::press();
}

#[cfg(target_os = "macos")]
pub fn run_button_ink() {
    native::button_ink();
}

#[cfg(target_os = "macos")]
pub fn run_comparison() {
    native::comparison();
}
