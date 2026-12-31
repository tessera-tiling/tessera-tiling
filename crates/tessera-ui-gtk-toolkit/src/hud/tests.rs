// SPDX-License-Identifier: GPL-3.0-or-later
use super::paint::{device_px, paint_thumbnail};
use super::*;
use crate::preferences::{display_available, pump_until};
use tessera_ui::preview::PreviewRect;

#[test]
fn device_px_multiplies_by_scale_and_clamps() {
    assert_eq!(device_px(200, 2), 400);
    assert_eq!(device_px(200, 1), 200);
    assert_eq!(device_px(-5, 2), 0);
    assert_eq!(device_px(200, 0), 200);
}

#[test]
fn hud_stylesheet_without_compositor_has_no_shadow_and_no_alpha() {
    let css = hud_stylesheet(HUD_CARD, false);
    let card_section = css.split(".tessera-hud-title").next().unwrap_or(&css);
    assert!(
        !card_section.contains("rgba("),
        "without a compositor the card alpha cannot be composed: {css}"
    );
    assert!(
        !css.contains("box-shadow: 0"),
        "an uncomposited shadow paints an opaque halo around the card: {css}"
    );
}

#[test]
fn hud_stylesheet_with_compositor_has_transparent_window_margin() {
    let css = hud_stylesheet(HUD_CARD, true);
    assert!(
        css.contains("background-color: transparent"),
        "the window stays transparent so the rounded corners show: {css}"
    );
    assert!(
        css.contains("margin:"),
        "the shadow sits in a transparent margin the window holds: {css}"
    );
}

/// The outline is an inner shadow: a CSS border would make the card larger.
#[test]
fn hud_stylesheet_draws_the_outline_of_the_stronger_card_inside_it() {
    let strong = HUD_CARD.with_more_contrast();
    let line = "inset 0 0 0 1px #ffffff";
    for composited in [true, false] {
        let css = hud_stylesheet(strong, composited);
        assert!(css.contains(line), "composited {composited}: {css}");
        assert!(css.contains("background-color: #1c1c1f;"), "solid: {css}");
        assert!(css.contains("border: none;"), "no room is taken: {css}");
        assert!(!hud_stylesheet(HUD_CARD, composited).contains("inset"));
    }
}

struct HudStyleGuard {
    display: gtk4::gdk::Display,
    provider: gtk4::CssProvider,
}

impl HudStyleGuard {
    fn install(card: HudCard, composited: bool) -> Self {
        let display = gtk4::gdk::Display::default().expect("a display");
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&hud_stylesheet(card, composited));
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        Self { display, provider }
    }
}

impl Drop for HudStyleGuard {
    fn drop(&mut self) {
        gtk4::style_context_remove_provider_for_display(&self.display, &self.provider);
    }
}

struct HudHarness {
    window: gtk4::Window,
    card: gtk4::Box,
    title: gtk4::Label,
    detail: gtk4::Label,
    _style: HudStyleGuard,
    _theme: ThemeGuard,
}

impl HudHarness {
    fn new(card_style: HudCard, composited: bool) -> Self {
        gtk4::init().expect("GTK display required");
        let style = HudStyleGuard::install(card_style, composited);
        let theme = ThemeGuard::install(&hud_test_theme(), gtk4::STYLE_PROVIDER_PRIORITY_USER);
        let title = gtk4::Label::new(Some("Tall Layout"));
        title.add_css_class("tessera-hud-title");
        let detail = gtk4::Label::new(Some("Output HDMI-1"));
        detail.add_css_class("tessera-hud-detail");

        let text_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        text_box.append(&title);
        text_box.append(&detail);

        let card = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        card.add_css_class("tessera-hud-card");
        card.append(&text_box);

        let window = gtk4::Window::builder()
            .decorated(false)
            .resizable(false)
            .build();
        window.add_css_class("tessera-hud-window");
        window.set_child(Some(&card));
        set_hud_context(&window);

        Self {
            window,
            card,
            title,
            detail,
            _style: style,
            _theme: theme,
        }
    }

    fn present_and_settle(&self) {
        self.window.present();
        pump_until("the HUD window to map and size", || {
            self.window.is_mapped() && self.window.width() > 0
        });
        let context = gtk4::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
    }

    fn paint_window(&self) -> (Vec<u8>, usize, usize) {
        use gtk4::gdk::prelude::PaintableExt;
        let (w, h) = (self.window.width(), self.window.height());
        let paintable = gtk4::WidgetPaintable::new(Some(&self.window));
        let mut node = None;
        self.window.queue_draw();
        pump_until("the HUD window to draw a render node", || {
            let snapshot = gtk4::Snapshot::new();
            paintable.snapshot(&snapshot, f64::from(w), f64::from(h));
            node = snapshot.to_node();
            node.is_some()
        });
        let node = node.expect("HUD window drew a render node");
        let texture = self
            .window
            .native()
            .and_then(|native| native.renderer())
            .expect("a renderer")
            .render_texture(
                &node,
                Some(&gtk4::graphene::Rect::new(0.0, 0.0, w as f32, h as f32)),
            );
        let (tw, th) = (texture.width() as usize, texture.height() as usize);
        let mut bytes = vec![0u8; tw * th * 4];
        texture.download(&mut bytes, tw * 4);
        (bytes, tw, th)
    }
}

impl Drop for HudHarness {
    fn drop(&mut self) {
        clear_hud_context();
        self.window.destroy();
        let context = gtk4::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
    }
}

fn custom_card() -> HudCard {
    let mut card = DrawnValues::DEFAULT.hud;
    card.padding_top = 19;
    card.padding_right = 27;
    card.padding_bottom = 23;
    card.padding_left = 31;
    card.title_font_size = 24;
    card.detail_font_size = 14;
    card.shadow_offset_y = 7;
    card.shadow_blur = 19;
    card.background = ColorSpec::role(tessera_ui::toolkit::names::Color::Overlay).alpha(80);
    card.text = ColorSpec::role(tessera_ui::toolkit::names::Color::OnOverlay);
    card.detail = ColorSpec::role(tessera_ui::toolkit::names::Color::OnOverlay).alpha(90);
    card
}

fn assert_rgba_near(actual: gtk4::gdk::RGBA, expected: HudColor) {
    let to_u8 = |v: f32| (v * 255.0).round() as i16;
    assert!(
        (to_u8(actual.red()) - i16::from(expected.red)).abs() <= 2
            && (to_u8(actual.green()) - i16::from(expected.green)).abs() <= 2
            && (to_u8(actual.blue()) - i16::from(expected.blue)).abs() <= 2,
        "expected ({}, {}, {}), got ({}, {}, {})",
        expected.red,
        expected.green,
        expected.blue,
        to_u8(actual.red()),
        to_u8(actual.green()),
        to_u8(actual.blue()),
    );
    let expected_alpha = f32::from(expected.alpha_percent) / 100.0;
    assert!(
        (actual.alpha() - expected_alpha).abs() <= 0.02,
        "expected alpha {expected_alpha}, got {}",
        actual.alpha()
    );
}

/// A test theme provider: the HUD reads these named roles while the test runs.
struct ThemeGuard {
    display: gtk4::gdk::Display,
    provider: gtk4::CssProvider,
}

impl ThemeGuard {
    fn install(css: &str, priority: u32) -> Self {
        let display = gtk4::gdk::Display::default().expect("a display");
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(css);
        gtk4::style_context_add_provider_for_display(&display, &provider, priority);
        Self { display, provider }
    }
}

impl Drop for ThemeGuard {
    fn drop(&mut self) {
        gtk4::style_context_remove_provider_for_display(&self.display, &self.provider);
    }
}

/// The core table as the named roles of a test theme: the HUD pixel tests then run with
/// the values the core declares, independent of the session's theme.
fn hud_test_theme() -> String {
    let hex = |role: tessera_ui::toolkit::names::Color| {
        let [red, green, blue] = role.srgb(false);
        format!("#{red:02x}{green:02x}{blue:02x}")
    };
    format!(
        "@define-color theme_bg_color {};\n\
         @define-color theme_fg_color {};\n\
         @define-color theme_selected_bg_color {};\n",
        hex(tessera_ui::toolkit::names::Color::Overlay),
        hex(tessera_ui::toolkit::names::Color::OnOverlay),
        hex(tessera_ui::toolkit::names::Color::Accent),
    )
}

fn assert_pixel_near(pixel: [u8; 4], rgb: [u8; 3], what: &str) {
    assert!(
        pixel[2].abs_diff(rgb[0]) <= 2
            && pixel[1].abs_diff(rgb[1]) <= 2
            && pixel[0].abs_diff(rgb[2]) <= 2,
        "{what}: got BGRA {pixel:?}, expected RGB {rgb:?}"
    );
}

/// Sample the edge and centre of a thumbnail whose whole canvas is one main tile.
fn thumbnail_pixels(drawn: &DrawnValues) -> ([u8; 4], [u8; 4]) {
    use gtk4::cairo::{Context, Format, ImageSurface};

    let (width, height) = (
        i32::try_from(drawn.hud.thumbnail_width).expect("thumbnail width"),
        i32::try_from(drawn.hud.thumbnail_height()).expect("thumbnail height"),
    );
    let mut surface = ImageSurface::create(Format::ARgb32, width, height).expect("a surface");
    let cr = Context::new(&surface).expect("a Cairo context");
    let canvas = drawn.preview.area;
    let whole = PreviewRect {
        x: 0.0,
        y: 0.0,
        width: f64::from(canvas.width()),
        height: f64::from(canvas.height()),
    };
    paint_thumbnail(
        &cr,
        f64::from(width),
        f64::from(height),
        drawn,
        [(whole, true, false)],
    );
    drop(cr);
    let data = surface.data().expect("the pixels").to_vec();
    let stride = surface.stride() as usize;
    let (x, y) = (width as usize / 2, height as usize / 2);
    let pixel = |x| {
        let at = y * stride + x * 4;
        [data[at], data[at + 1], data[at + 2], data[at + 3]]
    };
    (pixel(0), pixel(x))
}

#[test]
fn the_main_thumbnail_tile_draws_its_declared_outline() {
    use tessera_ui::toolkit::names::{Color, ColorSpec};

    let mut drawn = DrawnValues::DEFAULT;
    drawn.hud.tile_border = ColorSpec::role(Color::Warning);
    let (edge, centre) = thumbnail_pixels(&drawn);
    for (pixel, spec) in [(edge, drawn.hud.tile_border), (centre, drawn.hud.main_tile)] {
        let color = spec.resolve(true);
        assert_pixel_near(pixel, [color.red, color.green, color.blue], "main tile");
    }
}

#[test]
fn hud_stylesheet_keeps_the_card_values() {
    let css = hud_stylesheet(HUD_CARD, true);
    assert!(
        css.contains("background-color: rgba(28, 28, 31, 0.9)"),
        "the card is the core's overlay at the declared opacity: {css}"
    );
    assert!(
        css.contains("color: #ffffff;"),
        "the title is white in every scheme: {css}"
    );
    assert!(
        !css.contains("@theme_bg_color") && !css.contains("@theme_fg_color"),
        "the card names no theme colour (D-TOKENS): {css}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_thumbnail_follows_the_theme_accent() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    use tessera_core::layout::LayoutId;
    use tessera_ui::system_appearance::{
        follow_system_appearance, stop_following_system_appearance,
    };
    if !display_available("hud_thumbnail_follows_the_theme_accent") {
        return;
    }
    gtk4::test_synced(|| {
        let previous = tessera_ui::accent::user_accent();
        tessera_ui::plugin::notify_accent(None);
        follow_system_appearance(Rc::new(crate::platform::GtkSystemAppearance));
        let hud = hud_on("theme_accent");
        hud.place_within(Rect::new(0, 0, 1280, 720).expect("a work area"));
        let en = Localizer::with_locale("en");
        let notice = HudNotice::layout_card(LayoutId::Tall, None, None, &en);
        let tree = Hud::tree(&notice);
        let id = tree
            .nodes()
            .find(|node| node.miniature.is_some())
            .expect("the card has a thumbnail")
            .id
            .clone();
        let mut samples = Vec::new();
        for (css, expected_accent) in [
            ("@define-color accent_bg_color #00aa55;", [0, 170, 85]),
            ("@define-color accent_bg_color #aa0055;", [170, 0, 85]),
        ] {
            let theme = ThemeGuard::install(css, gtk4::STYLE_PROVIDER_PRIORITY_USER + 2);
            gtk4::Settings::default()
                .expect("GTK settings")
                .notify("gtk-theme-name");
            pump_until("the theme accent notification", || {
                tessera_ui::accent::raw_accent_in_force(false) == Some(expected_accent)
            });
            hud.show(&tree);
            let area = hud
                .realizer
                .borrow()
                .factory()
                .native(&id)
                .and_then(|widget| widget.downcast::<gtk4::DrawingArea>().ok())
                .expect("the thumbnail is a drawing area");
            pump_until("the thumbnail to map", || {
                area.is_mapped() && area.width() > 0 && area.height() > 0
            });
            let (width, height) = (area.width() as u32, area.height() as u32);
            let drawn =
                DrawnValues::DEFAULT.for_notice(&crate::preferences::GtkEnvironmentAppearance);
            let raster = notice
                .still_artwork(&drawn, tessera_ui::hud::HUD_SCHEME.is_dark())
                .and_then(|frame| frame.raster(width, height))
                .expect("the neutral thumbnail artwork");
            let offset = ((height / 2 * width + width / 4) * 4) as usize;
            let expected: [u8; 3] = raster.rgba[offset..offset + 3].try_into().unwrap();
            assert_eq!(
                raster.rgba[offset + 3],
                255,
                "the sampled artwork is opaque"
            );
            let mut sample = None;
            pump_until("the thumbnail to paint its accent", || {
                sample = comparison_pixels(hud.window.window(), &area).map(|pixels| {
                    [
                        pixels[offset],
                        pixels[offset + 1],
                        pixels[offset + 2],
                        pixels[offset + 3],
                    ]
                });
                sample.is_some_and(|p| {
                    p[3] == 255
                        && p[2].abs_diff(expected[0]) <= 2
                        && p[1].abs_diff(expected[1]) <= 2
                        && p[0].abs_diff(expected[2]) <= 2
                })
            });
            samples.push(expected);
            drop(theme);
        }
        assert_ne!(
            samples[0], samples[1],
            "the accents change the same thumbnail cell"
        );
        hud.destroy();
        stop_following_system_appearance();
        tessera_ui::plugin::notify_accent(previous);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn custom_card_padding_margin_and_font_sizes_grow_measured_widgets() {
    if !display_available("custom_card_padding_margin_and_font_sizes_grow_measured_widgets") {
        return;
    }
    gtk4::test_synced(|| {
        let mut base = custom_card();
        base.padding_top = 0;
        base.padding_right = 0;
        base.padding_bottom = 0;
        base.padding_left = 0;
        base.shadow_offset_y = 0;
        base.shadow_blur = 0;

        let (base_w, base_h, base_title_h, base_detail_h) = {
            let h = HudHarness::new(base, true);
            (
                h.card.measure(gtk4::Orientation::Horizontal, -1).1,
                h.card.measure(gtk4::Orientation::Vertical, -1).1,
                h.title.measure(gtk4::Orientation::Vertical, -1).1,
                h.detail.measure(gtk4::Orientation::Vertical, -1).1,
            )
        };

        let mut padded = custom_card();
        padded.title_font_size = base.title_font_size * 2;
        padded.detail_font_size = base.detail_font_size * 2;
        let h = HudHarness::new(padded, true);

        // The shadow margin lives in the stylesheet, not in the widget's margin
        // properties (GTK keeps those for code-set values), so the declaration
        // is asserted on the rendered stylesheet while the measured growth below
        // proves the realized widget honors margin and padding.
        let expected_margin = hud_shadow_margin(padded) as i32;
        assert!(
            hud_stylesheet(padded, true).contains(&format!("margin: {expected_margin}px")),
            "the card margin stays one symmetric rule"
        );

        let padded_w = h.card.measure(gtk4::Orientation::Horizontal, -1).1;
        let padded_h = h.card.measure(gtk4::Orientation::Vertical, -1).1;
        let pad_x =
            (padded.padding_left + padded.padding_right + 2 * hud_shadow_margin(padded)) as i32;
        let pad_y =
            (padded.padding_top + padded.padding_bottom + 2 * hud_shadow_margin(padded)) as i32;
        assert!(
            padded_w >= base_w + pad_x,
            "padded width {padded_w} should exceed base {base_w} by at least {pad_x}"
        );
        assert!(
            padded_h >= base_h + pad_y,
            "padded height {padded_h} should exceed base {base_h} by at least {pad_y}"
        );
        assert!(
            h.title.measure(gtk4::Orientation::Vertical, -1).1 > base_title_h,
            "doubled title font size must grow title height"
        );
        assert!(
            h.detail.measure(gtk4::Orientation::Vertical, -1).1 > base_detail_h,
            "doubled detail font size must grow detail height"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn opaque_hud_drops_shadow_margin_and_renders_opaque_corners() {
    if !display_available("opaque_hud_drops_shadow_margin_and_renders_opaque_corners") {
        return;
    }
    gtk4::test_synced(|| {
        let card = custom_card();
        let h = HudHarness::new(card, false);
        h.present_and_settle();

        assert!(
            hud_stylesheet(card, false).contains("margin: 0px"),
            "no compositor means no shadow margin to paint a halo with"
        );

        let (bytes, _tw, _th) = h.paint_window();
        let corner = &bytes[0..4];
        let opaque = hud_color(card.background).opaque();
        assert_eq!(corner[3], 255, "non-composited corner must stay opaque");
        assert!(
            corner[2].abs_diff(opaque.red) <= 2
                && corner[1].abs_diff(opaque.green) <= 2
                && corner[0].abs_diff(opaque.blue) <= 2,
            "corner pixel {:?} should match opaque card fill ({}, {}, {})",
            corner,
            opaque.red,
            opaque.green,
            opaque.blue,
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn composited_hud_applies_text_colors_and_meets_contrast() {
    if !display_available("composited_hud_applies_text_colors_and_meets_contrast") {
        return;
    }
    gtk4::test_synced(|| {
        for card in [DrawnValues::DEFAULT.hud, custom_card()] {
            let h = HudHarness::new(card, true);
            h.present_and_settle();

            let title_color = h.title.color();
            let detail_color = h.detail.color();
            assert_rgba_near(title_color, hud_color(card.text));
            assert_rgba_near(detail_color, hud_color(card.detail));

            let bg = hud_color(card.background).opaque();
            let title_contrast = tessera_ui::wcag::contrast_ratio(
                [
                    f64::from(title_color.red()) * 255.0,
                    f64::from(title_color.green()) * 255.0,
                    f64::from(title_color.blue()) * 255.0,
                ],
                [f64::from(bg.red), f64::from(bg.green), f64::from(bg.blue)],
            );
            assert!(
                title_contrast >= 4.5,
                "title contrast {title_contrast:.2}:1 must meet WCAG AA"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_hud_applies_custom_drawn_values_and_alternates_entrance_classes() {
    if !display_available("gtk_hud_applies_custom_drawn_values_and_alternates_entrance_classes") {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display required");
        let card = custom_card();
        let drawn = DrawnValues {
            hud: card,
            ..DrawnValues::DEFAULT
        };
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.test.hud_custom_drawn")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let hud = GtkHud::with_options(
            &app,
            drawn,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        let work = Rect::new(0, 0, 1280, 720).expect("valid work area");
        hud.place_within(work);
        let tree = Hud::tree(&HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Layout: Tall",
        ));
        hud.show(&tree);
        let context = gtk4::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }

        let entering = &hud.window.root;
        // The card's padding reaches the widget through the stylesheet: the
        // declaration carries every side from the drawn values, and the
        // measured growth in `custom_card_padding_margin_and_font_sizes`
        // proves the realized widget honors it.
        let css = hud_stylesheet(card, true);
        assert!(
            css.contains(&format!(
                "padding: {}px {}px {}px {}px;",
                card.padding_top, card.padding_right, card.padding_bottom, card.padding_left
            )),
            "the card padding comes from the drawn values: {css}"
        );

        let first_has_0 = entering.has_css_class(ENTRANCE[0]);
        let first_has_1 = entering.has_css_class(ENTRANCE[1]);
        assert_ne!(first_has_0, first_has_1);

        hud.show(&tree);
        assert_eq!(entering.has_css_class(ENTRANCE[0]), first_has_1);
        assert_eq!(entering.has_css_class(ENTRANCE[1]), first_has_0);

        hud.destroy();
    });
}
fn comparison_pixels(window: &gtk4::Window, widget: &gtk4::DrawingArea) -> Option<Vec<u8>> {
    let (width, height) = (widget.width(), widget.height());
    let snapshot = gtk4::Snapshot::new();
    gtk4::gdk::prelude::PaintableExt::snapshot(
        &gtk4::WidgetPaintable::new(Some(widget)),
        &snapshot,
        f64::from(width),
        f64::from(height),
    );
    let node = snapshot.to_node()?;
    let texture = window
        .native()
        .and_then(|native| native.renderer())
        .unwrap()
        .render_texture(
            &node,
            Some(&gtk4::graphene::Rect::new(
                0.0,
                0.0,
                width as f32,
                height as f32,
            )),
        );
    let stride = texture.width() as usize * 4;
    let mut pixels = vec![0; stride * texture.height() as usize];
    texture.download(&mut pixels, stride);
    Some(pixels)
}

/// The card is dark on every desktop, so its texts never take the ink of the desktop theme.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_texts_of_a_swap_comparison_are_readable_in_both_desktop_schemes() {
    if !display_available("the_texts_of_a_swap_comparison_are_readable_in_both_desktop_schemes") {
        return;
    }
    gtk4::test_synced(|| {
        use tessera_core::layout::LayoutId;
        use tessera_ui::hud::HudPictureSource;
        use tessera_ui::toolkit::component::Level;
        let hud = hud_on("swap_comparison_texts");
        let settings = gtk4::Settings::default().unwrap();
        let old = settings.is_gtk_application_prefer_dark_theme();
        hud.place_within(Rect::new(0, 0, 1280, 720).unwrap());
        let mut notice = HudNotice::told(Level::Info, "offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(LayoutId::Tall),
            HudPictureSource::BuiltIn(LayoutId::Grid),
        ));
        let tree = Hud::tree(&notice);
        for dark in [false, true] {
            settings.set_gtk_application_prefer_dark_theme(dark);
            hud.show(&tree);
            let context = gtk4::glib::MainContext::default();
            while context.pending() {
                context.iteration(false);
            }
            let parts = tessera_ui::toolkit::hud::HudParts::of(&tree)
                .and_then(|parts| parts.comparison)
                .unwrap();
            let card = hud.drawn.hud;
            let ground = hud_color(card.background).opaque();
            let ground = [ground.red, ground.green, ground.blue].map(f64::from);
            for (node, ink) in [
                (parts.now_caption, card.detail),
                (parts.suggested_caption, card.detail),
                (parts.arrow, card.detail),
                (parts.now_name, card.text),
                (parts.suggested_name, card.text),
            ] {
                let label = hud
                    .realizer
                    .borrow()
                    .factory()
                    .control_of(&node.id)
                    .and_downcast::<gtk4::Label>()
                    .unwrap_or_else(|| panic!("{} is a plain label", node.id));
                let color = label.color();
                let alpha = f64::from(color.alpha());
                let painted = [color.red(), color.green(), color.blue()].map(f64::from);
                let over: [f64; 3] =
                    std::array::from_fn(|i| painted[i] * 255.0 * alpha + ground[i] * (1.0 - alpha));
                let ratio = tessera_ui::wcag::contrast_ratio(over, ground);
                assert!(ratio >= 4.5, "{} dark={dark}: {ratio:.2}:1", node.id);
                assert_rgba_near(color, hud_color(ink));
                assert_eq!(
                    label.accessible_role(),
                    gtk4::AccessibleRole::Label,
                    "only the title is an alert"
                );
            }
        }
        settings.set_gtk_application_prefer_dark_theme(old);
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_swap_comparison_animates_and_replacement_cancels_it() {
    if !display_available("gtk_swap_comparison_animates_and_replacement_cancels_it") {
        return;
    }
    gtk4::test_synced(|| {
        use tessera_core::layout::LayoutId;
        use tessera_ui::toolkit::component::Level;
        let hud = hud_on("swap_comparison");
        let settings = gtk4::Settings::default().unwrap();
        let old = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(true);
        hud.place_within(Rect::new(0, 0, 430, 720).unwrap());
        let mut notice = HudNotice::told(Level::Info, "offer");
        notice.comparison = Some((
            tessera_ui::hud::HudPictureSource::BuiltIn(LayoutId::Tall),
            tessera_ui::hud::HudPictureSource::BuiltIn(LayoutId::Grid),
        ));
        let tree = Hud::tree(&notice);
        hud.show(&tree);
        assert!(hud.swap_tick.borrow().is_some());
        pump_until("comparison prepared", || hud.swap_cache.borrow().is_some());
        let (now, suggested) = hud
            .realizer
            .borrow()
            .factory()
            .comparison_targets(&tree)
            .unwrap();
        let now = now.0.upgrade().unwrap();
        let suggested = suggested.0.upgrade().unwrap();
        for picture in [&now, &suggested] {
            assert_eq!(picture.accessible_role(), gtk4::AccessibleRole::Img);
            assert!(
                gtk4::test_accessible_has_property(picture, gtk4::AccessibleProperty::Label),
                "a screen reader hears which arrangement the picture shows"
            );
        }
        let card = &hud.window.card;
        let left = now.compute_bounds(card).unwrap();
        let title_id = tessera_ui::toolkit::hud::HudParts::of(&tree)
            .unwrap()
            .title
            .id
            .clone();
        let title = hud
            .realizer
            .borrow()
            .factory()
            .control_of(&title_id)
            .unwrap();
        let title = title.compute_bounds(card).unwrap();
        assert!(
            title.y() + title.height() <= left.y(),
            "title must precede previews"
        );
        let right = suggested.compute_bounds(card).unwrap();
        assert!(card.width() <= 430, "card width {}", card.width());
        assert!(
            left.x() >= 0.0 && right.x() + right.width() <= card.width() as f32,
            "previews must fit: {left:?} {right:?}, card {}",
            card.width()
        );
        assert_eq!(now.width(), suggested.width());
        let scale = now.scale_factor() as u32;
        if let Ok(expected) = std::env::var("GDK_SCALE") {
            assert_eq!(scale, expected.parse::<u32>().unwrap());
        }
        pump_until("both pictures painted", || {
            comparison_pixels(hud.window.window(), &now).is_some()
                && comparison_pixels(hud.window.window(), &suggested).is_some()
        });
        let before_now = comparison_pixels(hud.window.window(), &now).unwrap();
        let before_suggested = comparison_pixels(hud.window.window(), &suggested).unwrap();
        assert!(
            before_now
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] != 0)
        );
        assert!(
            before_suggested
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] != 0)
        );
        assert_eq!(
            hud.swap_cache.borrow().as_ref().unwrap().0,
            (now.width() as u32 * scale, now.height() as u32 * scale)
        );
        pump_until("current picture moves", || {
            comparison_pixels(hud.window.window(), &now).is_some_and(|pixels| pixels != before_now)
        });
        pump_until("suggested picture moves", || {
            comparison_pixels(hud.window.window(), &suggested)
                .is_some_and(|pixels| pixels != before_suggested)
        });
        pump_until("comparison settles", || hud.swap_tick.borrow().is_none());
        pump_until("distinct settled pictures", || {
            comparison_pixels(hud.window.window(), &now)
                .zip(comparison_pixels(hud.window.window(), &suggested))
                .is_some_and(|(left, right)| left != right)
        });
        hud.show(&tree);
        pump_until("comparison restarted", || hud.swap_started.get().is_some());
        assert!(hud.swap_tick.borrow().is_some());
        hud.swap_failed.set(true);
        pump_until("failed comparison stops", || {
            hud.swap_tick.borrow().is_none()
        });
        hud.show(&Hud::tree(&HudNotice::told(Level::Info, "receipt")));
        assert!(hud.swap_cache.borrow().is_none());
        assert!(hud.swap_tick.borrow().is_none());
        hud.show(&tree);
        assert_eq!(hud.swap_elapsed.get(), 0);
        assert!(hud.swap_tick.borrow().is_some());
        hud.driver.hide();
        pump_until("closed comparison stops", || {
            hud.swap_tick.borrow().is_none()
        });
        hud.show(&tree);
        assert!(hud.swap_tick.borrow().is_some());
        settings.set_gtk_enable_animations(false);
        hud.show(&tree);
        assert!(hud.swap_tick.borrow().is_none());
        pump_until("reduced comparison prepared", || {
            hud.swap_cache.borrow().is_some()
        });
        let (now, _) = hud
            .realizer
            .borrow()
            .factory()
            .comparison_targets(&tree)
            .unwrap();
        let now = now.0.upgrade().unwrap();
        hud.swap_cache.borrow_mut().as_mut().unwrap().0 = (1, 1);
        now.notify("scale-factor");
        pump_until("scale invalidation", || {
            hud.swap_cache
                .borrow()
                .as_ref()
                .is_some_and(|cache| cache.0 != (1, 1))
        });
        let mut narrow = HudNotice::told(Level::Info, "Swap offer").with_actions(
            tessera_ui::hud::NoticeAction {
                label: tessera_ui::toolkit::component::TextRef::verbatim("Apply"),
                action: tessera_ui::tray::TrayAction::OpenPreferences,
            },
            None,
            &tessera_i18n::Localizer::with_locale("en"),
        );
        narrow.comparison = notice.comparison.clone();
        let narrow_tree = Hud::tree(&narrow);
        hud.place_within(Rect::new(0, 0, 140, 720).unwrap());
        hud.show(&narrow_tree);
        let id = tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Hud)
            .child("hud")
            .child("lines");
        let factory = hud.realizer.borrow();
        assert!(
            !factory
                .factory()
                .native(&id.child("comparison"))
                .unwrap()
                .is_visible()
        );
        assert!(
            factory
                .factory()
                .native(&id.child("primary"))
                .unwrap()
                .is_visible()
        );
        drop(factory);
        hud.destroy();
        settings.set_gtk_enable_animations(old);
    });
}
/// A HUD on its own application, as the composition root builds one.
fn hud_on(id: &str) -> GtkHud {
    gtk4::init().expect("GTK display required");
    let app = gtk4::Application::builder()
        .application_id(format!("app.tesseratiling.test.hud_display_style.{id}"))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &tessera_i18n::Localizer::with_locale("en"),
    )
}

/// The display and the stylesheet `hud` put on it.
fn display_style_of(hud: &GtkHud) -> (gtk4::gdk::Display, gtk4::CssProvider) {
    let style = hud.window.display_style.borrow();
    let style = style.as_ref().expect("a HUD on a live display styles it");

    (style.display.clone(), style.provider.clone())
}

/// A notice reads the request for more contrast when it opens; the next one after the request
/// ended has the card of before.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_notice_opens_with_the_contrast_that_is_asked_for() {
    if !display_available("a_notice_opens_with_the_contrast_that_is_asked_for") {
        return;
    }
    gtk4::test_synced(|| {
        use crate::preferences::set_provider_high_contrast;
        let hud = hud_on("contrast");
        hud.place_within(Rect::new(0, 0, 1280, 720).expect("a work area"));
        let outlined = |asked: bool| {
            set_provider_high_contrast(asked);
            hud.show(&Hud::tree(&HudNotice::told(
                tessera_ui::toolkit::component::Level::Info,
                "Layout: Tall",
            )));
            display_style_of(&hud).1.to_str().contains("inset")
        };
        assert!(!outlined(false), "no request, no outline");
        assert!(outlined(true), "the request draws the outline");
        assert!(!outlined(false), "the request ended");
        hud.destroy();
    });
}

/// The composition root builds a new HUD on every language switch, so what
/// the old one added to the display has to go with it: a listener left
/// behind reloads a dead stylesheet on every compositing change.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn destroy_stops_following_the_compositing_of_the_display() {
    if !display_available("destroy_stops_following_the_compositing_of_the_display") {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud_on("compositing");
        let (display, provider) = display_style_of(&hud);
        let replaced = ".replaced { color: red; }";

        // The probe works: a live HUD reloads its stylesheet.
        provider.load_from_string(replaced);
        display.notify("composited");
        assert!(
            provider.to_str().contains("tessera-hud-card"),
            "a live HUD follows the compositing of its display"
        );

        hud.destroy();
        provider.load_from_string(replaced);
        display.notify("composited");
        assert!(
            !provider.to_str().contains("tessera-hud-card"),
            "a destroyed HUD reloaded its stylesheet on a compositing change"
        );
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn destroy_takes_the_stylesheet_off_the_display() {
    if !display_available("destroy_takes_the_stylesheet_off_the_display") {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud_on("stylesheet");
        let (_, provider) = display_style_of(&hud);
        let weak = provider.downgrade();

        hud.destroy();
        drop(provider);

        assert!(
            weak.upgrade().is_none(),
            "the display still holds the stylesheet of a destroyed HUD"
        );
    })
}

/// The display's handles are released once: a second `destroy` has nothing
/// left to disconnect or remove.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn destroy_releases_the_display_style_once() {
    if !display_available("destroy_releases_the_display_style_once") {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud_on("twice");

        hud.destroy();
        assert!(
            hud.window.display_style.borrow().is_none(),
            "destroy kept what it took off the display"
        );
        hud.destroy();
    })
}

/// The core names the work area before every show; with none named, the card has no screen
/// to be fitted to, and the library puts nothing on screen.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_show_with_no_area_named_shows_nothing() {
    if !display_available("a_show_with_no_area_named_shows_nothing") {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud_on("no_area");
        let tree = tessera_ui::hud::Hud::tree(&tessera_ui::hud::HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Layout: Tall",
        ));

        hud.show(&tree);
        let context = gtk4::glib::MainContext::default();
        while context.iteration(false) {}

        assert!(
            !hud.window().is_visible(),
            "a card with no work area named was shown"
        );
        hud.destroy();
    })
}

#[test]
#[ignore = "requires a GTK display"]
fn working_set_native_buttons_dispatch_once() {
    use tessera_ui::{
        tray::TrayAction,
        working_set::{Card, CardEvent},
    };
    fn buttons(widget: &gtk4::Widget, found: &mut Vec<gtk4::Button>) {
        if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
            found.push(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(w) = child {
            buttons(&w, found);
            child = w.next_sibling();
        }
    }
    gtk4::test_synced(|| {
        let hud = hud_on("buttons");
        hud.place_within(Rect::new(0, 0, 1280, 720).unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        hud.input
            .bind(std::sync::Arc::new(move |action| tx.send(action).unwrap()));
        for (label, event) in [("Try again", CardEvent::Retry), ("Close", CardEvent::Close)] {
            hud.show(
                &Card {
                    title: "Desk".into(),
                    placed: 0,
                    total: 1,
                    lines: vec!["Mail".into()],
                    action: Some("Try again".into()),
                    close: Some("Close".into()),
                    speak: true,
                }
                .tree(),
            );
            let mut found = vec![];
            assert!(!hud.window.window.can_focus());
            buttons(hud.window.card.upcast_ref(), &mut found);
            assert_eq!(found.len(), 2);
            // The card is dark in both modes: the words never take the ink of the light one.
            let settings = gtk4::Settings::default().expect("the settings of the display");
            let words = hud_color(HUD_BUTTON.text);
            for dark in [false, true] {
                settings.set_gtk_application_prefer_dark_theme(dark);
                for button in &found {
                    let ink = button.color();
                    assert_eq!(
                        [ink.red(), ink.green(), ink.blue()].map(|c| (c * 255.0).round() as u8),
                        [words.red, words.green, words.blue],
                        "dark mode: {dark}"
                    );
                }
            }
            settings.reset_property("gtk-application-prefer-dark-theme");
            assert!(
                found.iter().all(
                    |b| b.is_focusable() && b.accessible_role() == gtk4::AccessibleRole::Button
                )
            );
            let button = found
                .iter()
                .find(|b| b.label().as_deref() == Some(label))
                .unwrap();
            button.emit_clicked();
            assert_eq!(rx.try_recv(), Ok(TrayAction::SessionCard(event)));
            for button in found {
                button.emit_clicked();
            }
            assert!(rx.try_recv().is_err());
        }
        hud.destroy();
    });
}
#[test]
#[ignore = "live session: requires a display"]
fn card_speaks_once_on_map_and_again_when_replaced() {
    if !display_available("card_speaks_once_on_map_and_again_when_replaced") {
        return;
    }
    gtk4::test_synced(|| {
        let window = gtk4::Window::new();
        let card = gtk4::Label::new(Some("Layout"));
        window.set_child(Some(&card));
        let heard = Rc::new(RefCell::new(Vec::new()));
        let show = |text: &'static str| {
            let heard = Rc::clone(&heard);
            crate::platform::when_mapped(&card, move |widget| {
                assert!(widget.is_mapped());
                heard.borrow_mut().push(text);
            });
        };
        show("Columns");
        assert!(heard.borrow().is_empty());
        window.present();
        pump_until("the card to map", || card.is_mapped());
        show("Rows");
        assert_eq!(*heard.borrow(), ["Columns", "Rows"]);
        window.set_visible(false);
        window.present();
        pump_until("the card to map", || card.is_mapped());
        assert_eq!(heard.borrow().len(), 2);
        window.destroy();
    });
}

/// The card of a failure: the sign stands before the first word of the title, and the second line of the title starts at the edge. The next card has no sign.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_failure_shows_a_sign_before_its_first_word() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    use tessera_ui::toolkit::component::Level;
    if !display_available("a_failure_shows_a_sign_before_its_first_word") {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud_on("sign");
        hud.place_within(Rect::new(0, 0, 420, 720).expect("a work area"));
        let text = "Tessera could not save the sizes of the windows of this workspace";
        let show = |level| {
            let tree = Hud::tree(&HudNotice::told(level, text.to_owned()));
            hud.show(&tree);
            pump_until("the card to have its size", || {
                hud.window.card.is_mapped() && hud.window.card.width() > 1
            });
            let id = HudParts::of(&tree).expect("a card").title.id.clone();
            let title = hud.realizer.borrow().factory().control_of(&id);
            title.and_downcast::<gtk4::Label>().expect("the title")
        };
        let card = DrawnValues::DEFAULT.hud;

        let title = show(Level::Failure);
        let sign = title.next_sibling().expect("the area of the sign");
        assert!(sign.is_visible());
        assert_eq!(sign.accessible_role(), gtk4::AccessibleRole::Presentation);
        assert_eq!(title.text().trim_start_matches('\u{2060}'), text);
        let layout = title.layout();
        assert!(layout.line_count() > 1, "the title wraps");
        let first_word = layout.index_to_pos('\u{2060}'.len_utf8() as i32);
        assert_eq!(
            first_word.x(),
            px(card.sign + card.sign_gap) * gtk4::pango::SCALE
        );
        let second = layout.line_readonly(1).expect("a second line");
        assert_eq!(layout.index_to_pos(second.start_index()).x(), 0);

        let sign_color = |level| {
            let artwork = match level {
                Level::Failure => "hud-error",
                Level::Warning => "hud-warning",
                _ => unreachable!(),
            };
            let raster = tessera_ui::preview::artwork::Artwork::Status(artwork)
                .frame(
                    tessera_ui::hud::HUD_SCHEME.is_dark(),
                    None,
                    None,
                    tessera_ui::preview::artwork::Playback::Still,
                )
                .and_then(|frame| frame.raster(card.sign, card.sign))
                .expect("approved HUD sign raster");
            let pixel = raster
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[3] == 255)
                .max_by_key(|pixel| u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2]))
                .expect("opaque HUD sign pixels");
            [pixel[0], pixel[1], pixel[2]]
        };
        let failure_color = sign_color(Level::Failure);
        let warning_color = sign_color(Level::Warning);
        let painted = |want: [u8; 3]| {
            let paintable = gtk4::WidgetPaintable::new(Some(&sign));
            let (width, height) = (sign.width(), sign.height());
            let mut node = None;
            pump_until("the sign area to draw", || {
                let snapshot = gtk4::Snapshot::new();
                paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
                node = snapshot.to_node();
                node.is_some()
            });
            let renderer = hud.window.window.renderer().expect("a renderer");
            let texture = renderer.render_texture(node.expect("a node"), None);
            let stride = texture.width() as usize * 4;
            let mut pixels = vec![0; stride * texture.height() as usize];
            texture.download(&mut pixels, stride);
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| {
                    p[2].abs_diff(want[0]) <= 3
                        && p[1].abs_diff(want[1]) <= 3
                        && p[0].abs_diff(want[2]) <= 3
                })
                .count()
        };
        // Counted on the sign area itself: the translucent card composite dilutes the exact
        // raster colour below the threshold even when the sign paints it in full.
        pump_until("the sign to show the red of the neutral raster", || {
            painted(failure_color) > 60
        });
        assert_eq!(painted(warning_color), 0);

        // The card stays dark in a light window, so more contrast must not darken its sign.
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.set_gtk_application_prefer_dark_theme(false);
        crate::preferences::set_provider_high_contrast(true);
        show(Level::Failure);
        pump_until("the sign to keep its red with more contrast", || {
            painted(failure_color) > 60
        });
        crate::preferences::set_provider_high_contrast(false);

        let title = show(Level::Info);
        assert!(!title.next_sibling().expect("the area").is_visible());
        assert_eq!(title.text(), text);
        assert_eq!(title.layout().index_to_pos(0).x(), 0);
        hud.destroy();
    });
}
