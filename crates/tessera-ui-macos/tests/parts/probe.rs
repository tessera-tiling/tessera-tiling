// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit half of the probe: a second structure and other drawn values change every peer.
//!
//! The preferences reference tree is realized with `DrawnValues::DEFAULT`; the restructured one
//! (`test_support::restructured`) is realized, by a new factory, with `tessera_ui_test_support::test_support::DRAWN_PROBE`.
//! The place and the drawn values of each peer are read back from the NATIVE views (frame in
//! the window, `NSBox` radius, border and content inset, picture size), never from the input;
//! a node that stays where it was and draws what it drew keeps a value of its own.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session
//! with a window server; no window is shown.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("probe_support.rs");
    use objc2::MainThreadOnly;

    fn the_probe_changes_every_peer(mtm: MainThreadMarker) {
        let tree = reference_trees().swap_remove(0);
        let other = restructured(&tree);
        let before = realized(mtm, &tree, &DrawnValues::DEFAULT);
        let after = realized(
            mtm,
            &other,
            &tessera_ui_test_support::test_support::DRAWN_PROBE,
        );
        println!(
            "read back {} peers before, {} after, {} drawn",
            before.len(),
            after.len(),
            after.iter().filter(|r| !r.drawn.is_empty()).count()
        );
        assert_probe_follows(&before, &after, &[]);
    }

    /// The window of every section, with its page as the core builds it, follows the probe as the
    /// shell does: another structure moves every node and the drawn values reach every card,
    /// chip, picture and board of every page.
    fn the_probe_changes_every_page(mtm: MainThreadMarker) {
        let mut kept = Vec::new();
        for section in SectionId::all().iter().copied() {
            let tree = crate::pages::window_with_page(section);
            let other = restructured(&tree);
            let before = realized(mtm, &tree, &DrawnValues::DEFAULT);
            let after = realized(
                mtm,
                &other,
                &tessera_ui_test_support::test_support::DRAWN_PROBE,
            );
            kept.extend(
                unchanged_by_probe(&before, &after, &[])
                    .into_iter()
                    .map(|r| {
                        let then = before
                            .iter()
                            .find(|b| b.id == r.id)
                            .map(|b| (b.rect, b.drawn.clone()));
                        format!(
                            "{section:?} {}: now {:?}, {:?}; before {then:?}",
                            r.id, r.rect, r.drawn
                        )
                    }),
            );
        }
        assert!(
            kept.is_empty(),
            "the probe changed neither place nor drawn values of:\n{}",
            kept.join("\n")
        );
    }

    fn the_probe_changes_every_tray_entry() {
        // Reversing an odd count leaves the middle entry where it was, and the probe could not tell
        // it moved: the Profile submenu then makes the count even.
        let menu = TrayMenuModel::new(true, LayoutId::Column, LayoutId::ALL.to_vec());
        let mut tree = tray_menu(&menu);
        if tree.root().children.len() % 2 == 1 {
            tree = tray_menu(&menu.with_profiles(Some(tessera_ui::tray::TrayProfiles {
                names: vec!["docked".to_owned()],
                manual: None,
            })));
        }
        assert_eq!(
            tree.root().children.len() % 2,
            0,
            "an even count of entries"
        );
        let other = restructured(&tree);
        let before = tray_realized(&tree, &DrawnValues::DEFAULT);
        let after = tray_realized(&other, &tessera_ui_test_support::test_support::DRAWN_PROBE);
        println!(
            "read back {} tray entries before, {} after, {} drawn",
            before.len(),
            after.len(),
            after.iter().filter(|r| !r.drawn.is_empty()).count()
        );
        assert_probe_follows(&before, &after, &[]);
        // A restructured menu moves every entry, so the pictures are held to their own values.
        for now in after.iter().filter(|r| !r.drawn.is_empty()) {
            let then = before.iter().find(|r| r.id == now.id).expect("same ids");
            assert_ne!(
                then.drawn, now.drawn,
                "{}: the picture keeps its size",
                now.id
            );
        }
    }

    fn the_notification_card_is_a_named_exception(mtm: MainThreadMarker) {
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.root().kind == NodeKind::Notification)
            .expect("a notification reference tree");
        the_system_drawn_surface_is_a_named_exception(
            mtm,
            &tree,
            NodeKind::Notification,
            false,
            "crates/tessera-ui-platform-macos/src/notification.rs",
            "UNUserNotificationCenter",
        );
    }

    fn the_secondary_window_is_a_named_exception(mtm: MainThreadMarker) {
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.root().kind == NodeKind::SecondarySurface)
            .expect("a secondary reference tree");
        the_system_drawn_surface_is_a_named_exception(
            mtm,
            &tree,
            NodeKind::SecondarySurface,
            true,
            "crates/tessera-ui-macos/src/profile.rs",
            "NSWindow",
        );
    }

    /// The HUD node is not in the peer records (its panel is the surface), so the card is read
    /// from the panel the surface opens: the mask radius, the padding and gap of the stack, the
    /// size and colour of both lines, the thumbnail's picture, the room the badge takes above
    /// the card and the fade-in time must all be the probe's, after a first notice built the
    /// card and a second one updated it.
    fn the_hud_card_draws_the_probe_values(mtm: MainThreadMarker) {
        let mut drawn = tessera_ui_test_support::test_support::DRAWN_PROBE;
        // Leave room for the card on short displays while keeping the probe distinct.
        drawn.hud.badge_outside = 71;
        let (probe, default) = (drawn.hud, DrawnValues::DEFAULT.hud);
        let app = NSApplication::sharedApplication(mtm);
        let en = Localizer::with_locale("en");
        let hud = AppKitHudSurface::new(
            tessera_ui::preferences::HUD_TIMEOUT,
            Arc::new(Localizer::with_locale("en")),
            drawn,
        );
        let primary = NSScreen::screens(mtm).iter().next().expect("a screen");
        let view = NSScreen::mainScreen(mtm)
            .expect("a main screen")
            .visibleFrame();
        let work = tessera_core::geometry::Rect::new(
            view.origin.x.round() as i32,
            (primary.frame().size.height - view.origin.y - view.size.height).round() as i32,
            view.size.width.round() as u32,
            view.size.height.round() as u32,
        )
        .expect("a screen has an area");
        set_reduce_motion_for_test(Some(false));
        hud.place_within(work);
        hud.show(&Hud::tree(&HudNotice::layout_card(
            LayoutId::Tall,
            Some("DP-2"),
            Some(6),
            &en,
        )));
        let panel = crate::common::shown_cards(app.mtm())
            .into_iter()
            .next()
            .expect("the HUD panel is on screen");
        crate::common::make_invisible(&panel);
        spin();
        // The material, the background and the content are siblings under the panel's root: the
        // labels beside the material draw as they are, not through its vibrancy.
        let root = panel.contentView().expect("the panel has a root view");
        let card = root
            .subviews()
            .iter()
            .find_map(|inner| inner.downcast::<NSVisualEffectView>().ok())
            .expect("the card is a visual effect view");

        let mask = card.maskImage().expect("a rounded mask").capInsets();
        is_probe(
            mask.top,
            f64::from(probe.radius),
            f64::from(default.radius),
            "hud radius",
        );
        let stack = root
            .subviews()
            .iter()
            .find_map(|inner| inner.downcast::<NSStackView>().ok())
            .expect("the card holds the stack of the HUD node");
        let padding = stack.edgeInsets();
        for (read, value, other, what) in [
            (
                padding.top,
                probe.padding_top,
                default.padding_top,
                "hud padding top",
            ),
            (
                padding.left,
                probe.padding_left,
                default.padding_left,
                "hud padding left",
            ),
            (
                padding.bottom,
                probe.padding_bottom,
                default.padding_bottom,
                "hud padding bottom",
            ),
            (
                padding.right,
                probe.padding_right,
                default.padding_right,
                "hud padding right",
            ),
            (
                stack.spacing(),
                probe.spacing,
                default.spacing,
                "hud spacing",
            ),
        ] {
            is_probe(read, f64::from(value), f64::from(other), what);
        }

        let texts = visible::<NSTextField>(&root);
        assert_eq!(texts.len(), 2, "title and detail are two lines");
        let sizes: Vec<f64> = texts
            .iter()
            .map(|text| text.font().expect("a font").pointSize())
            .collect();
        for (value, other, what) in [
            (
                probe.title_font_size,
                default.title_font_size,
                "hud title size",
            ),
            (
                probe.detail_font_size,
                default.detail_font_size,
                "hud detail size",
            ),
        ] {
            assert!(value != other, "{what}: the probe equals the default");
            assert!(
                sizes
                    .iter()
                    .any(|size| (size - f64::from(value)).abs() < 0.51),
                "{what}: the card reads {sizes:?}, the probe says {value} (the default says {other})"
            );
        }
        let srgb = |color: &NSColor| {
            let color = color
                .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
                .expect("an sRGB colour");
            [
                color.redComponent(),
                color.greenComponent(),
                color.blueComponent(),
                color.alphaComponent(),
            ]
            .map(|unit| (unit * 255.0).round() as u8)
        };
        let colours: Vec<_> = texts
            .iter()
            .map(|text| srgb(&text.textColor().expect("a text colour")))
            .collect();
        for (value, other, what) in [
            (probe.text, default.text, "hud title colour"),
            (probe.detail, default.detail, "hud detail colour"),
        ] {
            assert!(value != other, "{what}: the probe equals the default");
            assert!(
                colours.contains(&srgb(&tessera_ui_macos::peers::spec_color(value))),
                "{what}: the card reads {colours:?}, the probe says {value:?} (the default says {other:?})"
            );
        }

        let thumbnail = visible::<NSStackView>(&root)
            .into_iter()
            .find_map(|holder| {
                holder
                    .arrangedSubviews()
                    .iter()
                    .find_map(|view| view.downcast::<NSImageView>().ok())
            })
            .expect("the layout thumbnail is arranged in its holder");
        // The mark of Tessera is the image of the badge, the panel over the top edge of the card.
        let badge = panel
            .childWindows()
            .expect("the card has its badge")
            .firstObject()
            .expect("the badge");
        let mark = badge
            .contentView()
            .and_then(|view| view.subviews().firstObject())
            .and_then(|view| view.downcast::<NSImageView>().ok())
            .expect("the badge holds the Tessera mark");
        let mark_image = mark.image().expect("the mark has an image");
        let expected_mark = tessera_ui_macos::peers::tessera_icon_for_native_test(mtm)
            .expect("the Tessera mark is available");
        assert_eq!(
            mark_image
                .TIFFRepresentation()
                .expect("the mark rasterizes"),
            expected_mark
                .TIFFRepresentation()
                .expect("the Tessera icon rasterizes"),
            "the badge is the Tessera mark"
        );
        is_probe(
            badge.frame().size.height - panel.frame().size.height,
            f64::from(probe.badge_room()),
            f64::from(default.badge_room()),
            "hud badge room",
        );
        let picture = thumbnail
            .image()
            .expect("the thumbnail has its picture")
            .size();
        is_probe(
            picture.width,
            f64::from(probe.thumbnail_width),
            f64::from(default.thumbnail_width),
            "hud thumbnail width",
        );
        is_probe(
            picture.height,
            f64::from(probe.thumbnail_height()),
            f64::from(default.thumbnail_height()),
            "hud thumbnail height",
        );

        let fade = root
            .layer()
            // SAFETY: a read-only lookup by key.
            .and_then(|layer| unsafe { layer.animationForKey(&NSString::from_str("fade")) })
            .expect("a fade animation");
        is_probe(
            fade.duration() * 1000.0,
            f64::from(probe.fade_in_ms),
            f64::from(default.fade_in_ms),
            "hud fade-in",
        );
        hud.destroy();
        set_reduce_motion_for_test(None);
    }

    /// The AppKit table answers every name the core defines: no name falls to a missing arm.
    fn the_table_gives_a_value_for_every_name() {
        use tessera_ui::toolkit::layout::TranslationTable;
        use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
        use tessera_ui_tables::macos::AppKitTable;
        let table = AppKitTable;
        for name in Spacing::ALL {
            // A caption follows its label flush: zero is its value.
            assert!(
                table.spacing(*name) > 0 || *name == Spacing::Caption,
                "{name:?}"
            );
        }
        for name in ControlSize::ALL {
            assert!(table.control_size(*name) > 0, "{name:?}");
        }
        for name in Text::ALL {
            assert!(table.text(*name) > 0.0, "{name:?}");
        }
        for name in Measure::ALL {
            assert!(table.metric(*name) > 0, "{name:?}");
        }
    }
    /// The menu-bar mark has a named side larger than the inline icon.
    fn the_status_bar_mark_is_larger_than_the_inline_icon() {
        use tessera_ui::toolkit::layout::TranslationTable;
        use tessera_ui::toolkit::names::Measure;
        let table = tessera_ui_tables::macos::AppKitTable;
        assert!(table.metric(Measure::StatusItemSide) > table.metric(Measure::IconSide));
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let probe = run_case(mtm, "the_probe_changes_every_peer", || {
            the_probe_changes_every_peer(mtm)
        });
        let pages = run_case(mtm, "the_probe_changes_every_page", || {
            the_probe_changes_every_page(mtm)
        });
        let tray = crate::common::run_shown_case(
            mtm,
            "the_probe_changes_every_tray_entry",
            the_probe_changes_every_tray_entry,
        );
        let hud = crate::common::run_shown_case(mtm, "the_hud_card_draws_the_probe_values", || {
            the_hud_card_draws_the_probe_values(mtm)
        });
        let table = run_case(mtm, "the_table_gives_a_value_for_every_name", || {
            the_table_gives_a_value_for_every_name()
        });
        let mark = run_case(
            mtm,
            "the_status_bar_mark_is_larger_than_the_inline_icon",
            the_status_bar_mark_is_larger_than_the_inline_icon,
        );
        let notification = run_case(mtm, "the_notification_card_is_a_named_exception", || {
            the_notification_card_is_a_named_exception(mtm)
        });
        let secondary = run_case(mtm, "the_secondary_window_is_a_named_exception", || {
            the_secondary_window_is_a_named_exception(mtm)
        });
        assert!(
            probe && pages && tray && hud && table && mark && notification && secondary,
            "a probe case failed"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
