// SPDX-License-Identifier: GPL-3.0-or-later
//! The on-screen notice is a card on the system's
//! dark HUD material: as wide as its content, the title over a smaller detail line in their
//! own fonts, the thumbnail beside them, placed where the core puts it,
//! rounded by its mask, with the window's shadow. A notice without a layout is the same
//! card without the thumbnail.
//!
//! `harness = false`: the panel only exists on the process main thread, which libtest never
//! gives a test. The panel is made transparent before the run loop can draw it and hidden at
//! the end. Needs a macOS session with a window server; what it looks like needs an eye.

#[cfg(target_os = "macos")]
mod native {
    include!("hud_card_native_support.rs");

    fn same_colour(
        actual: &NSColor,
        expected: &NSColor,
        appearance: &objc2_app_kit::NSAppearance,
    ) -> bool {
        let equal = std::cell::Cell::new(false);
        appearance.performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
            let space = objc2_app_kit::NSColorSpace::sRGBColorSpace();
            let components = |colour: &NSColor| {
                let colour = colour.colorUsingColorSpace(&space).expect("an sRGB colour");
                let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
                // SAFETY: the four out-pointers refer to live f64 values.
                unsafe { colour.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
                [r, g, b, a]
            };
            equal.set(
                components(actual)
                    .into_iter()
                    .zip(components(expected))
                    .all(|(a, b)| (a - b).abs() < 0.001),
            );
        }));
        equal.get()
    }

    fn the_card_is_a_hud_card(app: &NSApplication) {
        let hud = surface();
        let en = Localizer::with_locale("en");
        let (panel, card) = shown(
            app,
            &hud,
            &HudNotice::layout_card(LayoutId::Tall, Some("Primary (DP-2)"), Some(6), &en),
        );
        let material = material(&card);
        assert_eq!(material.material(), NSVisualEffectMaterial::HUDWindow);
        assert_eq!(
            material.blendingMode(),
            NSVisualEffectBlendingMode::BehindWindow
        );
        assert_eq!(material.state(), NSVisualEffectState::Active);
        let appearance = material.appearance().expect("the card's own appearance");
        // SAFETY: an AppKit name constant, never mutated.
        assert_eq!(&*appearance.name(), unsafe { NSAppearanceNameVibrantDark });
        let mask = material.maskImage().expect("a rounded mask");
        let insets = mask.capInsets();
        let radius = f64::from(DRAWN.hud.radius);
        assert_eq!(
            (insets.top, insets.left, insets.bottom, insets.right),
            (radius, radius, radius, radius),
            "corners of the card's radius"
        );
        assert!(!panel.isOpaque(), "the panel is see-through");
        assert!(panel.hasShadow(), "the window casts the shadow");
        assert_eq!(
            panel.level(),
            NSFloatingWindowLevel,
            "the HUD stacks above other windows"
        );
        let texts = visible::<NSTextField>(&card);
        assert_eq!(texts.len(), 2, "title and detail are two lines");
        let colours: Vec<_> = texts
            .iter()
            .map(|text| text.textColor().expect("a text colour"))
            .collect();
        let resolved = material.effectiveAppearance();
        for spec in [DRAWN.hud.text, DRAWN.hud.detail] {
            let expected = tessera_ui_macos::peers::spec_color(spec);
            assert!(
                colours
                    .iter()
                    .any(|actual| same_colour(actual, &expected, &resolved)),
                "the card text colours follow the core's HUD values: {colours:?}"
            );
        }
        let sizes: Vec<f64> = texts
            .iter()
            .map(|text| text.font().expect("a font").pointSize())
            .collect();
        assert!(
            sizes.contains(&f64::from(DRAWN.hud.title_font_size)),
            "{sizes:?}"
        );
        assert!(
            sizes.contains(&f64::from(DRAWN.hud.detail_font_size)),
            "{sizes:?}"
        );
        let pictures = visible::<NSImageView>(&card);
        assert_eq!(pictures.len(), 1, "the layout thumbnail");
        assert_eq!(
            pictures[0].frame().size.width,
            f64::from(DRAWN.hud.thumbnail_width)
        );

        let frame = card.frame();
        let widest = texts
            .iter()
            .map(|text| text.alignmentRectForFrame(text.frame()).size.width)
            .fold(0.0, f64::max);
        let content_width = f64::from(DRAWN.hud.padding_left)
            + f64::from(DRAWN.hud.thumbnail_width)
            + f64::from(DRAWN.hud.spacing)
            + widest
            + f64::from(DRAWN.hud.padding_right);
        assert_eq!(
            frame.size.width,
            content_width.ceil(),
            "as wide as its content"
        );
        hud.destroy();

        let (_, card) = shown(
            app,
            &hud,
            &HudNotice::new(HudMessage::PermissionGranted, &en),
        );
        assert_eq!(visible::<NSTextField>(&card).len(), 1, "only the title");
        assert_eq!(visible::<NSImageView>(&card).len(), 0, "no thumbnail");
        hud.destroy();
    }

    /// The title of the next notice is the same label, its text replaced: the card is
    /// realized through the factory, which updates a peer instead of building another.
    /// The HUD card is one dark card in both schemes: the app's light or dark appearance reaches
    /// neither the card's realized appearance (which picks the material's tint) nor its text.
    fn the_card_is_dark_in_both_schemes(app: &NSApplication) {
        use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
        let en = Localizer::with_locale("en");
        for (scheme, name) in [
            // SAFETY: AppKit name constants, never mutated.
            ("light", unsafe { NSAppearanceNameAqua }),
            // SAFETY: as above.
            ("dark", unsafe { NSAppearanceNameDarkAqua }),
        ] {
            app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
            let hud = surface();
            let (_, card) = shown(
                app,
                &hud,
                &HudNotice::layout_card(LayoutId::Tall, Some("Primary (DP-2)"), Some(6), &en),
            );
            let realized = material(&card).effectiveAppearance();
            // SAFETY: an AppKit name constant, never mutated.
            let vibrant_dark = unsafe { NSAppearanceNameVibrantDark };
            assert_eq!(
                &*realized.name(),
                vibrant_dark,
                "the card's realized appearance in the {scheme} scheme"
            );
            let titles: Vec<_> = visible::<NSTextField>(&card)
                .iter()
                .filter_map(|text| text.textColor())
                .collect();
            let expected = tessera_ui_macos::peers::spec_color(DRAWN.hud.text);
            assert!(
                titles
                    .iter()
                    .any(|title| same_colour(title, &expected, &realized)),
                "the title is the HUD text colour in the {scheme} scheme: {titles:?}"
            );
            let background = card
                .subviews()
                .iter()
                .nth(1)
                .expect("the card's background");
            let background = background
                .downcast::<objc2_app_kit::NSBox>()
                .expect("the background is a box");
            let fill = background
                .fillColor()
                .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
                .expect("an sRGB colour");
            let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
            // SAFETY: four valid out-pointers.
            unsafe { fill.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
            assert!(
                (r - f64::from(0x1c_u8) / 255.0).abs() < 0.01
                    && (g - f64::from(0x1c_u8) / 255.0).abs() < 0.01
                    && (b - f64::from(0x1f_u8) / 255.0).abs() < 0.01
                    && (a - f64::from(tessera_ui::hud::HUD_CARD_MATERIAL_FILL.alpha) / 100.0).abs()
                        < 0.01,
                "the card's background is #1c1c1f at the material alpha in the {scheme} scheme: {r} {g} {b} {a}"
            );
            hud.destroy();
        }
        app.setAppearance(None);
    }

    /// The stronger card covers the material and draws the outline of the core. The setting is the
    /// person's, so the values are handed over as the card takes them with it on.
    fn the_stronger_card_is_solid_with_an_outline(app: &NSApplication) {
        let en = Localizer::with_locale("en");
        let notice = HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &en);
        let mut drawn = DRAWN;
        drawn.hud = drawn.hud.with_more_contrast();
        let look = |drawn: DrawnValues| {
            let hud = AppKitHudSurface::new(
                HUD_TIMEOUT,
                std::sync::Arc::new(Localizer::with_locale("en")),
                drawn,
            );
            let (_, card) = shown(app, &hud, &notice);
            let background = card
                .subviews()
                .iter()
                .nth(1)
                .expect("the card's background")
                .downcast::<NSBox>()
                .expect("the background is a box");
            let seen = (
                background.fillColor().alphaComponent(),
                background.borderWidth(),
                background.borderColor().alphaComponent(),
                card.frame().size.width,
            );
            hud.destroy();
            seen
        };
        let strong = look(drawn);
        assert_eq!((strong.0, strong.1, strong.2), (1.0, 1.0, 1.0));
        if !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast() {
            let normal = look(DRAWN);
            assert!(normal.0 < 1.0 && normal.2 < 1.0, "{normal:?}");
            assert_eq!(normal.1, 0.5, "the hairline of the design");
            assert_eq!(normal.3, strong.3, "the size does not change");
        }
    }

    fn the_next_notice_updates_the_card_it_has(app: &NSApplication) {
        let hud = surface();
        let en = Localizer::with_locale("en");
        let (_, card) = shown(
            app,
            &hud,
            &HudNotice::new(HudMessage::PermissionGranted, &en),
        );
        let first = visible::<NSTextField>(&card);
        let before = first[0].stringValue();
        hud.destroy();
        let (_, card) = shown(
            app,
            &hud,
            &HudNotice::new(HudMessage::PermissionRevoked, &en),
        );
        let second = visible::<NSTextField>(&card);
        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        assert_eq!(first[0], second[0], "the same label");
        assert_ne!(before, second[0].stringValue());
        hud.destroy();
    }

    /// "Reduce motion" on: the card appears at once, with no layer animation; off: the fade
    /// and the growth are on the layer.
    fn the_card_appears_without_animation_under_reduce_motion(app: &NSApplication) {
        let hud = surface();
        let notice = HudNotice::new(HudMessage::PermissionGranted, &Localizer::with_locale("en"));
        set_reduce_motion_for_test(Some(true));
        let (_, card) = shown(app, &hud, &notice);
        assert_eq!(
            animations(&card),
            0,
            "the card animates under Reduce motion"
        );
        hud.destroy();

        set_reduce_motion_for_test(Some(false));
        let (_, card) = shown(app, &hud, &notice);
        assert!(animations(&card) > 0, "the card does not animate its entry");
        let fade = card
            .layer()
            // SAFETY: a read-only lookup by key.
            .and_then(|l| unsafe {
                l.animationForKey(&objc2_foundation::NSString::from_str("fade"))
            })
            .expect("a fade animation");
        let fade = fade
            .downcast::<objc2_quartz_core::CABasicAnimation>()
            .expect("a basic animation");
        let ease = fade.timingFunction().expect("a timing function");
        let want = DRAWN.hud.fade_in_points();
        // SAFETY: `ease` is a cubic-bezier function with control points 1 and 2 (0 is the origin).
        for (i, pair) in [(1usize, [want[0], want[1]]), (2, [want[2], want[3]])] {
            let mut got = [0f32; 2];
            // SAFETY: `got` holds the two floats the method writes.
            unsafe {
                let _: () = objc2::msg_send![&*ease, getControlPointAtIndex: i, values: Out(got.as_mut_ptr())];
            };
            assert_eq!(
                [f64::from(got[0]), f64::from(got[1])].map(|v| (v * 1e4).round()),
                pair.map(|v| (v * 1e4).round())
            );
        }
        hud.destroy();
        set_reduce_motion_for_test(None);
    }

    /// The panel draws one card, and that card is the core HUD model: its title, its detail
    /// line when the model has one and its thumbnail when the model names a layout, nothing
    /// else, however many notices came before.
    fn the_panel_draws_the_one_card_of_the_model(app: &NSApplication) {
        let hud = surface();
        let en = Localizer::with_locale("en");
        for notice in [
            HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &en),
            HudNotice::new(HudMessage::PermissionGranted, &en),
            HudNotice::new(HudMessage::IgnoredSettings(2), &en),
            HudNotice::new(HudMessage::SizesUnsaved, &en),
            HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &en),
        ] {
            let tree = Hud::tree(&notice);
            let parts = HudParts::of(&tree).expect("the notice builds a HUD tree");
            let (panel, card) = shown(app, &hud, &notice);
            assert!(
                panel.ignoresMouseEvents(),
                "a card without an action takes the pointer"
            );
            let panels = crate::common::shown_cards(app.mtm()).len();
            assert_eq!(panels, 1, "one HUD panel, not one per notice");
            assert_eq!(
                card.subviews().len(),
                3,
                "the card holds the material, the background and the one HUD node's stack"
            );
            assert_eq!(
                panel.contentView().expect("content").subviews().len(),
                3,
                "no second card in the panel"
            );
            let mut shown_lines: Vec<String> = visible::<NSTextField>(&card)
                .iter()
                .map(|text| text.stringValue().to_string())
                .collect();
            let mut model_lines: Vec<String> = [Some(parts.title), parts.detail]
                .into_iter()
                .flatten()
                .map(|node| {
                    node.text
                        .as_ref()
                        .map(|text| text.resolve(&en))
                        .unwrap_or_default()
                })
                .collect();
            shown_lines.sort();
            model_lines.sort();
            assert_eq!(shown_lines, model_lines, "the lines are the model's");
            assert_eq!(
                visible::<NSImageView>(&card).len(),
                usize::from(parts.thumbnail.is_some()) + usize::from(parts.sign().is_some()),
                "the thumbnail and the sign the model has"
            );
            hud.destroy();
        }
    }

    /// The library picks no screen: a notice nobody placed on an area draws nothing.
    fn the_hud_draws_nothing_without_an_area(app: &NSApplication) {
        let hud = surface();
        let notice = HudNotice::new(HudMessage::PermissionGranted, &Localizer::with_locale("en"));
        hud.show(&Hud::tree(&notice));
        spin();
        assert!(
            app.windows().into_iter().all(|window| !window.isVisible()),
            "the HUD chose a screen of its own"
        );
        hud.destroy();
    }

    /// The panel sits where the core's `fit_card` puts the card measured from the text, flipped
    /// to AppKit's bottom-left origin: the library does not place the card itself.
    fn the_card_sits_where_the_core_puts_it(app: &NSApplication, mtm: MainThreadMarker) {
        let (work, primary_height) = main_work(mtm);
        let hud = surface();
        let en = Localizer::with_locale("en");
        let (panel, card) = shown(
            app,
            &hud,
            &HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &en),
        );
        let texts = visible::<NSTextField>(&card);
        // The lines as the stack lays them out, by their alignment rects, in the card's space.
        let lines: Vec<_> = texts
            .iter()
            .map(|text| {
                text.convertRect_toView(text.alignmentRectForFrame(text.bounds()), Some(&card))
            })
            .collect();
        let widest = lines.iter().map(|line| line.size.width).fold(0.0, f64::max);
        // The text block: from the top of the first line to the bottom of the last.
        let low = lines
            .iter()
            .map(|line| line.origin.y)
            .fold(f64::MAX, f64::min);
        let high = lines
            .iter()
            .map(|line| line.origin.y + line.size.height)
            .fold(f64::MIN, f64::max);
        let core = fit_card(
            &DRAWN.hud,
            work,
            true,
            Some((widest.ceil() as u32, (high - low).ceil() as u32)),
        )
        .card
        .expect("the card fits the screen");
        let frame = panel.frame();
        let flipped_y = primary_height - f64::from(core.y()) - f64::from(core.height());
        assert!(
            (frame.origin.x - f64::from(core.x())).abs() <= 0.5,
            "{frame:?} {core:?}"
        );
        assert!(
            (frame.origin.y - flipped_y).abs() <= 0.5,
            "{frame:?} {core:?}"
        );
        assert!(
            (frame.size.width - f64::from(core.width())).abs() <= 0.5,
            "{frame:?} {core:?}"
        );
        assert!(
            (frame.size.height - f64::from(core.height())).abs() <= 0.5,
            "{frame:?} {core:?}"
        );
        hud.destroy();
    }
    /// When the core picks a secondary output above and left of the main screen, the panel frame
    /// lands inside that secondary work area rather than clamping to the main screen.
    fn the_card_sits_inside_a_secondary_area_above_and_left_of_main(
        app: &NSApplication,
        mtm: MainThreadMarker,
    ) {
        let (_, primary_height) = main_work(mtm);
        let secondary = Area::new(-1280, -400, 1280, 800).expect("valid secondary area");
        let hud = surface();
        let en = Localizer::with_locale("en");
        let notice = HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &en);
        hud.place_within(secondary);
        hud.show(&Hud::tree(&notice));
        let panel = crate::common::shown_cards(app.mtm())
            .into_iter()
            .next()
            .expect("the HUD panel is on screen");
        crate::common::make_invisible(&panel);
        spin();
        let frame = panel.frame();
        let top_left_y = primary_height - frame.origin.y - frame.size.height;
        assert!(
            frame.origin.x >= f64::from(secondary.x()) - 0.5
                && frame.origin.x + frame.size.width
                    <= f64::from(secondary.x()) + f64::from(secondary.width()) + 0.5,
            "horizontal bounds outside secondary: {frame:?} {secondary:?}"
        );
        assert!(
            top_left_y >= f64::from(secondary.y()) - 0.5
                && top_left_y + frame.size.height
                    <= f64::from(secondary.y()) + f64::from(secondary.height()) + 0.5,
            "vertical bounds outside secondary: {frame:?} top_left_y={top_left_y} {secondary:?}"
        );
        hud.destroy();
    }

    /// A line wraps at the room `fit_card` leaves the text, with the thumbnail beside it or
    /// not: the library does not subtract the card's padding itself.
    fn the_text_wraps_at_the_core_text_room(app: &NSApplication, mtm: MainThreadMarker) {
        let (work, _) = main_work(mtm);
        let hud = surface();
        let en = Localizer::with_locale("en");
        let long = "wide ".repeat(600);
        for (notice, thumbnail) in [
            (
                HudNotice::told(tessera_ui::toolkit::component::Level::Info, long.clone()),
                false,
            ),
            (
                HudNotice::layout_card(LayoutId::Tall, Some(&long), Some(6), &en),
                true,
            ),
        ] {
            let (panel, card) = shown(app, &hud, &notice);
            let room = f64::from(fit_card(&DRAWN.hud, work, thumbnail, None).text_room);
            let texts = visible::<NSTextField>(&card);
            assert!(!texts.is_empty());
            for text in &texts {
                assert_eq!(
                    text.preferredMaxLayoutWidth(),
                    room,
                    "thumbnail {thumbnail}"
                );
            }
            assert!(
                panel.frame().size.width <= f64::from(work.width()),
                "the wrapped card fits the screen"
            );
            hud.destroy();
        }
    }

    /// With `TESSERA_HUD_CAPTURE_DIR` set, shows each card per theme and has the window server
    /// capture it as `macos-hud-<state>-<theme>.png`: `count` (layout, place and window count),
    /// `nocount` (layout and place), `compact` (title only), each as its own window
    /// (`screencapture -l`, no Accessibility) over a busy [`wallpaper`], plus `full-count` and
    /// `full-nocount`, the main display (`screencapture -m`) with the card on it. The cards
    /// speak `TESSERA_LANG` (default `en`). The test has no Screen Recording grant of its own:
    /// it writes the `screencapture` arguments of a shot to `<shot>.req` and keeps the card up
    /// until the script that launched it (`scripts/capture/macos-ui-peer.sh`) has taken the
    /// shot and removed the file.
    fn capture(app: &NSApplication, mtm: MainThreadMarker) {
        use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
        let Some(dir) = std::env::var_os("TESSERA_HUD_CAPTURE_DIR") else {
            return;
        };
        let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "en".to_owned());
        // "Reduce transparency" makes AppKit draw the material solid: say so, the shots show it.
        println!(
            "reduce transparency: {}",
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
        );
        let speaker = Localizer::with_locale(&lang);
        let place = if lang.starts_with("pt") {
            "Principal (DP-2)"
        } else {
            "Primary (DP-2)"
        };
        let count = HudNotice::layout_card(LayoutId::Tall, Some(place), Some(6), &speaker);
        let nocount = HudNotice::layout_card(LayoutId::Tall, Some(place), None, &speaker);
        let compact = HudNotice::new(HudMessage::PermissionGranted, &speaker);
        let shot = |out: &std::path::Path, args: &[&str]| {
            let request = out.with_extension("req");
            let pending = out.with_extension("tmp");
            std::fs::write(&pending, args.join(" ")).expect("the request is written");
            std::fs::rename(&pending, &request).expect("the request is published");
            for _ in 0..600 {
                if !request.exists() {
                    break;
                }
                spin();
            }
            assert!(!request.exists() && out.exists(), "capture of {out:?}");
        };
        for (theme, dark) in [("light", false), ("dark", true)] {
            // SAFETY: AppKit name constants, never mutated.
            let appearance = unsafe {
                if dark {
                    NSAppearanceNameDarkAqua
                } else {
                    NSAppearanceNameAqua
                }
            };
            app.setAppearance(NSAppearance::appearanceNamed(appearance).as_deref());
            for (state, notice, full) in [
                ("count", &count, true),
                ("nocount", &nocount, true),
                ("compact", &compact, false),
            ] {
                // The shots wait on the script that takes them: the card must outlive the default hold.
                let hud = AppKitHudSurface::new(
                    std::time::Duration::from_secs(120),
                    std::sync::Arc::new(Localizer::with_locale(&lang)),
                    DRAWN,
                );
                // Provenance for the 44% claim, per panel: `work` is the same value the
                // panel below is placed in — never a second lookup — with the primary
                // height that flips AppKit space and this screen's scale and orientation.
                let (work, primary_height) = main_work(mtm);
                let main = NSScreen::mainScreen(mtm).expect("a screen");
                let size = main.frame().size;
                println!(
                    "visible work area: x={} y={} w={} h={} primary_height={} scale={} orientation={}",
                    work.x(),
                    work.y(),
                    work.width(),
                    work.height(),
                    primary_height,
                    main.backingScaleFactor(),
                    if size.width >= size.height {
                        "landscape"
                    } else {
                        "portrait"
                    }
                );
                let (panel, _) = shown_in(app, &hud, notice, work);
                let backdrop = wallpaper(mtm, panel.frame());
                let over = badge(&panel).expect("the badge");
                for window in [&panel, &over] {
                    window.setLevel(WALLPAPER_LEVEL + 1);
                    window.setAlphaValue(1.0);
                }
                for _ in 0..40 {
                    spin();
                }
                let card =
                    std::path::Path::new(&dir).join(format!("macos-hud-{state}-{theme}.png"));
                // A region of the screen, not the window: a window shot has nothing behind the
                // material to blur and draws it washed out.
                let frame = over.frame();
                let screen_top = NSScreen::mainScreen(mtm)
                    .expect("a screen")
                    .frame()
                    .size
                    .height;
                let region = format!(
                    "{},{},{},{}",
                    frame.origin.x,
                    screen_top - frame.origin.y - frame.size.height,
                    frame.size.width,
                    frame.size.height
                );
                shot(&card, &["-R", &region]);
                if full {
                    let screen = std::path::Path::new(&dir)
                        .join(format!("macos-hud-full-{state}-{theme}.png"));
                    shot(&screen, &["-m"]);
                }
                backdrop.orderOut(None);
                hud.destroy();
            }
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        the_hud_draws_nothing_without_an_area(&app);
        println!("test the_hud_draws_nothing_without_an_area ... ok");
        the_card_is_a_hud_card(&app);
        println!("test the_card_is_a_hud_card ... ok");
        the_card_is_dark_in_both_schemes(&app);
        println!("test the_card_is_dark_in_both_schemes ... ok");
        the_stronger_card_is_solid_with_an_outline(&app);
        println!("test the_stronger_card_is_solid_with_an_outline ... ok");
        the_next_notice_updates_the_card_it_has(&app);
        println!("test the_next_notice_updates_the_card_it_has ... ok");
        the_card_appears_without_animation_under_reduce_motion(&app);
        println!("test the_card_appears_without_animation_under_reduce_motion ... ok");
        the_panel_draws_the_one_card_of_the_model(&app);
        println!("test the_panel_draws_the_one_card_of_the_model ... ok");
        the_card_sits_where_the_core_puts_it(&app, mtm);
        println!("test the_card_sits_where_the_core_puts_it ... ok");
        the_card_sits_inside_a_secondary_area_above_and_left_of_main(&app, mtm);
        println!("test the_card_sits_inside_a_secondary_area_above_and_left_of_main ... ok");
        the_text_wraps_at_the_core_text_room(&app, mtm);
        println!("test the_text_wraps_at_the_core_text_room ... ok");
        capture(&app, mtm);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
