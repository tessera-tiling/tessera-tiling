// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge of each card: where the core puts it, whole, in a see-through panel that takes no
//! click. No window of this case is seen or takes the pointer or the keyboard.

#[cfg(target_os = "macos")]
mod native {
    use objc2::MainThreadMarker;
    use objc2::runtime::Bool;
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSBezierPath, NSBitmapImageFileType, NSBitmapImageRep,
        NSColor, NSGraphicsContext, NSImage, NSImageView, NSPanel, NSScrollView, NSTextField,
        NSView, NSVisualEffectView, NSWindow,
    };
    use objc2_core_graphics::CGContext;
    use objc2_foundation::{NSDictionary, NSRect, NSSize};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::{Localizer, TextDirection};
    use tessera_ui::hud::{BADGE, HUD_CARD, Hud, HudMessage, HudNotice};
    use tessera_ui::panel::PanelSurface;
    use tessera_ui_macos::panel_for_test;
    use tessera_ui_test_support::assert_eq;
    use tessera_ui_test_support::conformance::guide::fixture;
    use tessera_ui_test_support::conformance::{RealizedHud, assert_hud_conforms};
    use tessera_ui_test_support::macos::quiet;

    use crate::common;
    use crate::mac_hud::{MacHud, badge_of, downwards};

    /// The panel is see-through, has no shadow of a window and takes no click.
    fn assert_clear(badge: &NSWindow) {
        assert!(badge.ignoresMouseEvents(), "the badge takes a click");
        assert!(!badge.isOpaque() && !badge.hasShadow());
        assert_eq!(badge.backgroundColor().alphaComponent(), 0.0);
        assert!(!badge.isAccessibilityElement() && !badge.canBecomeKeyWindow());
    }

    /// Before a card is shown, so the values are the ones of the library.
    fn the_room_takes_no_click(mtm: MainThreadMarker) {
        let _hud = MacHud::new(mtm);
        let badges: Vec<_> = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|window| window.downcast_ref::<NSPanel>().is_some())
            .filter(|window| {
                let content = window.contentView().expect("content");
                common::first_of::<NSVisualEffectView>(&content).is_none()
            })
            .collect();
        assert_eq!(badges.len(), 1);
        assert_clear(&badges[0]);
    }

    fn a_card_has_its_badge_on_the_edge(mtm: MainThreadMarker) {
        let mut hud = MacHud::new(mtm);
        assert_hud_conforms(&mut hud, &Localizer::with_locale("en"));
        let card = hud.card();
        let badge = badge_of(&card);
        assert!(card.hasShadow() && badge.isVisible());
        assert_eq!(badge.level(), card.level());
        assert_eq!(badge.collectionBehavior(), card.collectionBehavior());
        let drawn = hud.drawn_badge();
        assert_eq!(
            (drawn.window.x(), drawn.window.width()),
            (drawn.card.x(), drawn.card.width())
        );
        assert_eq!(
            drawn.card.y() - drawn.window.y(),
            HUD_CARD.badge_room() as i32
        );

        let image = badge
            .contentView()
            .and_then(|view| view.subviews().firstObject());
        assert!(!image.expect("the image").isAccessibilityElement());
        let en = Localizer::with_locale("en");
        let layout = HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &en);
        hud.show(&Hud::tree(&layout));
        let content = card.contentView().expect("the card");
        let drawing = common::first_of::<NSImageView>(&content).expect("the drawing");
        let title = common::first_of::<NSTextField>(&content).expect("the title");
        let left = |view: &NSView| view.convertRect_toView(view.bounds(), None).min().x;
        assert!(left(&drawing) < left(&title), "the drawing leads the text");
        picture("layout", &[&card, &badge]);
        let warning = HudMessage::IgnoredSettings(2);
        hud.show(&Hud::tree(&HudNotice::new(warning, &en)));
        picture("notice", &[&card, &badge]);

        // The next card has another width: the same badge moves with it.
        hud.show(&Hud::tree(&HudNotice::from("A".to_owned())));
        assert_eq!(badge_of(&hud.card()), badge);
        let drawn = hud.drawn_badge();
        assert_eq!(
            Some(drawn.badge),
            HUD_CARD.badge(drawn.card, TextDirection::Ltr)
        );
        tessera_ui::HudSurface::destroy(&hud.surface);
        assert!(!badge.isVisible() && !card.isVisible());
    }

    fn the_shortcuts_panel_has_the_same_badge() {
        for area in [(0, 25, 2000, 1500), (0, 25, 700, 260)] {
            let (mut guide, window, badge) = panel_for_test(None);
            let area = Rect::new(area.0, area.1, area.2, area.3).expect("an area");
            guide.place_within(area);
            guide.show(&fixture("dark"));
            assert_clear(&badge);
            let card = downwards(window.frame());
            let room = downwards(badge.frame());
            assert_eq!(card.y() - room.y(), HUD_CARD.badge_room() as i32);
            let root = badge.contentView().expect("content");
            let image = root.subviews().firstObject().expect("the image");
            assert!(!image.isAccessibilityElement(), "the badge is decoration");
            let place = downwards(badge.convertRectToScreen(image.frame()));
            assert_eq!(Some(place), HUD_CARD.badge(card, TextDirection::Ltr));
            assert_eq!(place.width(), BADGE.image);
            // Unseen, and only so that AppKit draws its layer.
            badge.orderFrontRegardless();
            common::spin();
            picture(&format!("shortcuts-{}", card.height()), &[&window, &badge]);
            guide.close();
        }
    }

    /// With `TESSERA_HUD_CAPTURE_DIR` set, draws `windows` over each other on a light ground as
    /// `macos-<name>.png`, without the screen: the system's blur and window shadow are not in it.
    fn picture(name: &str, windows: &[&NSWindow]) {
        let Some(dir) = std::env::var_os("TESSERA_HUD_CAPTURE_DIR") else {
            return;
        };
        let margin = f64::from(BADGE.image);
        let all = windows.last().expect("a window").frame();
        let size = NSSize::new(
            all.size.width + 2.0 * margin,
            all.size.height + 2.0 * margin,
        );
        let parts: Vec<_> = windows
            .iter()
            .map(|window| {
                let view = window.contentView().expect("content");
                view.layoutSubtreeIfNeeded();
                view.displayIfNeeded();
                // A scroll view draws itself the right way up, its layer does not.
                let scrolls = view.downcast_ref::<NSScrollView>().is_some();
                (view.layer().filter(|_| !scrolls), view)
            })
            .collect();
        let image = NSImage::imageWithSize_flipped_drawingHandler(
            size,
            false,
            &block2::RcBlock::new(move |ground| {
                NSColor::lightGrayColor().setFill();
                NSBezierPath::fillRect(ground);
                let context = NSGraphicsContext::currentContext()
                    .expect("a context")
                    .CGContext();
                CGContext::translate_ctm(Some(&context), margin, margin);
                for (layer, view) in &parts {
                    match layer {
                        Some(layer) => layer.renderInContext(&context),
                        None => view.displayRectIgnoringOpacity_inContext(
                            view.bounds(),
                            &NSGraphicsContext::currentContext().expect("a context"),
                        ),
                    }
                }
                Bool::YES
            }),
        );
        let tiff = image.TIFFRepresentation().expect("pixels");
        let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).expect("a bitmap");
        // SAFETY: no property is given.
        let png = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }
        .expect("a PNG");
        let path = std::path::Path::new(&dir).join(format!("macos-{name}.png"));
        std::fs::write(path, png.to_vec()).expect("the picture is written");
    }

    /// Every word of a title with a sign is on the card: the cell needs no more height at the
    /// label's width than the label has.
    fn a_title_beside_its_sign_is_whole(mtm: MainThreadMarker) {
        let mut hud = MacHud::new(mtm);
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            for message in [
                HudMessage::IgnoredSettings(2),
                HudMessage::SizesUnsaved,
                HudMessage::WriteRefused,
                HudMessage::PermissionRevoked,
                HudMessage::FirstArrangementFailed,
            ] {
                let notice = HudNotice::new(message, &localizer);
                hud.show(&Hud::tree(&notice));
                let content = hud.card().contentView().expect("the card");
                content.layoutSubtreeIfNeeded();
                let mut labels = Vec::new();
                common::collect::<NSTextField>(&content, &mut labels);
                for label in labels {
                    let bounds = label.bounds();
                    let unbounded = NSRect::new(bounds.origin, NSSize::new(bounds.size.width, 1e4));
                    let needed = label.cell().expect("a cell").cellSizeForBounds(unbounded);
                    assert!(
                        needed.height <= bounds.size.height + 0.5,
                        "{locale}: {:?} needs {needed:?} in {bounds:?}",
                        label.stringValue()
                    );
                }
            }
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("the main thread");
        quiet::begin();
        the_room_takes_no_click(mtm);
        println!("test the_room_takes_no_click ... ok");
        a_card_has_its_badge_on_the_edge(mtm);
        println!("test a_card_has_its_badge_on_the_edge ... ok");
        a_title_beside_its_sign_is_whole(mtm);
        println!("test a_title_beside_its_sign_is_whole ... ok");
        the_shortcuts_panel_has_the_same_badge();
        println!("test the_shortcuts_panel_has_the_same_badge ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
