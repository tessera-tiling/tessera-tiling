// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests verify preview and diagram values declared by `DrawnValues`; libraries convert units.
//! They cover colour roles, contrast, SVG output, and consistency of the preview area.

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preferences::diagram::{self, DiagramFit};
use tessera_ui::preview::{
    PreviewColor, PreviewPalette, PreviewRect, SpacedWindow, SpacingStyle, WindowColors,
    arrangement_frames, build_scene, render_spacing_windows_svg_with, render_svg_with,
    spacing_windows, tiles::hud_tiles,
};
use tessera_ui::toolkit::drawn::{DrawnValues, PictureColors, SchemeValues};
use tessera_ui::wcag::{contrast_ratio, relative_luminance};

/// WCAG 1.4.11: a graphic that carries meaning needs 3:1 against what is next to it.
const GRAPHIC_CONTRAST: f64 = 3.0;

fn rgb(color: PreviewColor) -> [f64; 3] {
    [color.0, color.1, color.2].map(f64::from)
}

fn contrast(first: PreviewColor, second: PreviewColor) -> f64 {
    contrast_ratio(rgb(first), rgb(second))
}

fn luminance(color: PreviewColor) -> f64 {
    relative_luminance(rgb(color))
}

fn schemes() -> [(&'static str, bool, SchemeValues); 2] {
    let values = DrawnValues::DEFAULT;
    [("dark", true, values.dark), ("light", false, values.light)]
}

#[test]
fn every_accent_main_tile_is_visible_and_readable_in_both_schemes() {
    let accents = [
        [10, 132, 255],
        [255, 149, 0],
        [52, 199, 89],
        [255, 236, 0],
        [255; 3],
        [40, 0, 60],
        [0; 3],
        [53, 132, 228],
    ];
    for (name, _, scheme) in schemes() {
        for [r, g, b] in accents {
            let palette = scheme.preview.with_accent(PreviewColor(r, g, b));
            let fill = palette.accent.fill;
            assert!(
                contrast(fill, palette.canvas) >= 3.0,
                "{name} {r},{g},{b}: fill on canvas"
            );
            assert!(
                contrast(fill, palette.window.fill) >= 3.0,
                "{name} {r},{g},{b}: fill on window"
            );
            assert!(
                contrast(fill, palette.accent.dots) >= 4.5,
                "{name} {r},{g},{b}: dots on fill"
            );
        }
    }
}
/// Every colour a scheme declares, by its semantic name. The destructuring has no `..`: a
/// colour added to the declaration stops this file compiling until the test lists it, and the
/// libraries' follow-up list grows with it.
fn named_colours(scheme: &SchemeValues) -> Vec<(&'static str, PreviewColor)> {
    // The colours of the theme are roles (`drawn_blocks_hold_roles_not_hex`); only the swatches
    // the core still draws itself are listed here.
    let SchemeValues {
        accent_soft: _,
        accent_soft_ink: _,
        danger: _,
        failure: _,
        toast: _,
        preview,
        picture,
        page: _,
        inset_fill: _,
        field: _,
        button_face: _,
        checkbox_face: _,
    } = *scheme;
    let PreviewPalette {
        canvas,
        ink: _,
        canvas_stroke,
        window,
        accent,
    } = preview;
    let WindowColors {
        fill: window_fill,
        stroke: window_stroke,
        dots: window_dots,
    } = window;
    let WindowColors {
        fill: accent_fill,
        stroke: accent_stroke,
        dots: accent_dots,
    } = accent;
    let PictureColors {
        face,
        bar,
        backdrop_top,
        backdrop_bottom,
        outline,
    } = picture;

    let mut colours = vec![
        ("preview.canvas", canvas),
        ("preview.canvas_stroke", canvas_stroke),
        ("preview.window.fill", window_fill),
        ("preview.window.stroke", window_stroke),
        ("preview.window.dots", window_dots),
        ("preview.accent.fill", accent_fill),
        ("preview.accent.stroke", accent_stroke),
        ("preview.accent.dots", accent_dots),
        ("picture.bar", bar),
        ("picture.backdrop_top", backdrop_top),
        ("picture.backdrop_bottom", backdrop_bottom),
        ("picture.outline", outline),
    ];
    colours.extend(face.map(|face| ("picture.face", face)));
    colours
}

#[test]
fn only_the_neutral_menu_bar_and_the_toast_ink_are_the_same_in_both_schemes() {
    // A colour declared once for both schemes is a value copied across: it reads wrong in one
    // of them. The toast pill with its ink is the only concrete colour meant to stay the
    // same; every swatch the core draws follows a theme role per scheme.
    let [(_, _, dark), (_, _, light)] = schemes();
    let (dark_toast, light_toast) = (dark.toast, light.toast);
    let light = named_colours(&light);
    let same: Vec<_> = named_colours(&dark)
        .into_iter()
        .filter(|(name, colour)| {
            light
                .iter()
                .any(|(light_name, light_colour)| light_name == name && light_colour == colour)
        })
        .map(|(name, _)| name)
        .collect();
    assert!(same.is_empty(), "no concrete swatch is shared: {same:?}");
    // The toast is a layer of the overlay role in both schemes.
    assert_eq!(dark_toast, light_toast);
}

#[test]
fn the_title_dots_and_the_text_on_a_window_read_on_its_fill() {
    for (name, _, scheme) in schemes() {
        for (kind, colors) in [
            ("window", scheme.preview.window),
            ("accent", scheme.preview.accent),
        ] {
            let ratio = contrast(colors.dots, colors.fill);
            assert!(ratio >= GRAPHIC_CONTRAST, "{name} {kind} dots: {ratio:.2}");
        }
        let brand = tessera_ui::brand::brand(name == "dark");
        let ink = contrast(brand.ink, brand.brand);
        assert!(ink >= 4.5, "{name} brand ink on brand: {ink:.2}");
    }
}

#[test]
fn the_dark_scheme_is_dark_and_the_light_scheme_is_light_on_every_surface() {
    // Contrast against white equals contrast against black at this luminance, so a surface
    // below it reads as dark and one above it as light.
    const MIDDLE: f64 = 0.179;
    let [(_, _, dark), (_, _, light)] = schemes();
    let surfaces = |scheme: &SchemeValues| {
        [
            ("canvas", scheme.preview.canvas),
            ("window fill", scheme.preview.window.fill),
            ("backdrop top", scheme.picture.backdrop_top),
            ("backdrop bottom", scheme.picture.backdrop_bottom),
        ]
    };
    for ((what, dark_surface), (_, light_surface)) in
        surfaces(&dark).into_iter().zip(surfaces(&light))
    {
        assert!(
            luminance(dark_surface) < MIDDLE,
            "dark {what}: {}",
            luminance(dark_surface)
        );
        assert!(
            luminance(light_surface) > MIDDLE,
            "light {what}: {}",
            luminance(light_surface)
        );
    }
}

#[test]
fn the_accent_stroke_stands_out_from_every_surface_a_picture_is_drawn_on() {
    for (name, _, scheme) in schemes() {
        let stroke = scheme.preview.window.stroke;
        let mut surfaces = vec![
            ("canvas", scheme.preview.canvas),
            ("backdrop top", scheme.picture.backdrop_top),
            ("backdrop bottom", scheme.picture.backdrop_bottom),
        ];
        surfaces.extend(scheme.picture.face.map(|face| ("face", face)));
        for (what, surface) in surfaces {
            let ratio = contrast(stroke, surface);
            assert!(
                ratio >= GRAPHIC_CONTRAST,
                "{name} stroke on {what}: {ratio:.2}"
            );
        }
    }
}

#[test]
fn the_main_window_is_told_apart_from_the_others_in_both_schemes() {
    for (name, _, scheme) in schemes() {
        let ratio = contrast(scheme.preview.accent.fill, scheme.preview.window.fill);
        assert!(ratio >= GRAPHIC_CONTRAST, "{name}: {ratio:.2}");
    }
}

#[test]
fn the_diagram_stroke_is_the_accent_of_the_scheme() {
    for (name, dark, _) in schemes() {
        let stroke = diagram::stroke_color(&DrawnValues::DEFAULT, dark);
        let [red, green, blue] = tessera_ui::toolkit::names::Color::Accent.srgb(dark);
        assert_eq!(stroke, PreviewColor(red, green, blue), "{name}");
    }
}

#[test]
fn the_screen_is_the_ink_of_the_theme_at_seven_percent() {
    let drawn = DrawnValues::DEFAULT;
    assert_eq!(drawn.picture.canvas_ink, 0.07);
    assert_eq!(drawn.light.preview.ink, PreviewColor(0x1f, 0x1f, 0x1f));
    assert_eq!(drawn.dark.preview.ink, PreviewColor(0xff, 0xff, 0xff));
    // Over the macOS card (#f5f5f5) 7% of the ink #1d1d1f is the 230 the prototype renders.
    let over = |card: f64, ink: f64| (card + 0.07 * (ink - card)).round();
    assert_eq!(over(245.0, 29.0), 230.0);
}

#[test]
fn the_picture_spacing_is_one_percent_plus_a_fifth_per_pixel() {
    use tessera_ui::preview::thumb_percent;
    assert_eq!(thumb_percent(0), 1.0);
    assert_eq!(thumb_percent(10), 3.0);
    assert_eq!(thumb_percent(30), 7.0);
    assert_eq!(thumb_percent(99), 7.0); // `Math.min(px, 30) / 5 + 1`
}

fn first_scene_svg(values: &DrawnValues, dark: bool) -> String {
    let scene = build_scene(LayoutId::Grid, &LayoutOptions::default()).expect("a scene");
    render_svg_with(&scene, values, dark)
}

fn spacing_svg(values: &DrawnValues, dark: bool, panel_bar: bool) -> String {
    let windows: [SpacedWindow; 3] = spacing_windows(
        LayoutId::Grid,
        3,
        &LayoutOptions::default(),
        SpacingStyle::uniform(Some(8), 8),
    )
    .expect("grid spacing windows")
    .try_into()
    .expect("three spacing windows");
    render_spacing_windows_svg_with(&windows, panel_bar, values, dark)
}

#[test]
fn spacing_svg_uses_core_declared_accent_roles() {
    let windows: [SpacedWindow; 3] = spacing_windows(
        LayoutId::Grid,
        3,
        &LayoutOptions::default(),
        SpacingStyle::uniform(Some(8), 8),
    )
    .expect("grid spacing windows")
    .try_into()
    .expect("three spacing windows");
    let svg = render_spacing_windows_svg_with(&windows, false, &DrawnValues::DEFAULT, true);

    assert_eq!(
        svg.matches(r#"<g class="accent">"#).count(),
        windows.iter().filter(|window| window.accent).count()
    );
    assert_eq!(
        svg.matches(r#"<g class="window">"#).count(),
        windows.iter().filter(|window| !window.accent).count()
    );
}

#[test]
fn floating_scene_renders_every_window_even_when_layout_caps_window_count() {
    let scene = build_scene(LayoutId::Floating, &LayoutOptions::default()).expect("a scene");
    let svg = render_svg_with(&scene, &DrawnValues::DEFAULT, true);

    assert_eq!(svg.matches(r#"  <g class="#).count(), scene.windows.len());
}
#[test]
fn a_changed_palette_value_changes_the_drawing_in_its_scheme_only() {
    let default = DrawnValues::DEFAULT;
    let mut changed = default;
    changed.dark.preview.canvas = PreviewColor(0x01, 0x02, 0x03);
    changed.dark.preview.ink = PreviewColor(0x0a, 0x0b, 0x0c);
    changed.dark.preview.accent.fill = PreviewColor(0x04, 0x05, 0x06);
    changed.dark.preview.window.stroke = PreviewColor(0x07, 0x08, 0x09);

    // The layout picture's screen is the ink of the theme; the spacing bar's is the canvas.
    for (svg, screen) in [
        (first_scene_svg(&changed, true), "#0a0b0c"),
        (spacing_svg(&changed, true, true), "#010203"),
    ] {
        for hex in [screen, "#040506", "#070809"] {
            assert!(svg.contains(hex), "the dark drawing lacks {hex}");
        }
        assert!(!svg.contains(&default.dark.preview.canvas.hex()));
    }
    assert_eq!(
        first_scene_svg(&changed, false),
        first_scene_svg(&default, false),
        "the light drawing does not read the dark palette"
    );
    assert_eq!(
        spacing_svg(&changed, false, true),
        spacing_svg(&default, false, true),
    );
}

#[test]
fn the_spacing_bar_wears_a_palette_colour() {
    let mut changed = DrawnValues::DEFAULT;
    changed.light.preview.canvas_stroke = PreviewColor(0x0a, 0x0b, 0x0c);
    let with_bar = spacing_svg(&changed, false, true);
    let without = spacing_svg(&changed, false, false);
    assert!(with_bar.contains(".bar{fill:#0a0b0c}"), "{with_bar}");
    assert!(!without.contains(r#"class="bar""#));
}

#[test]
fn a_changed_measure_changes_the_drawing() {
    let default = DrawnValues::DEFAULT;
    let mut changed = default;
    changed.preview.window_radius = 3.25;
    changed.preview.canvas_radius = 6.5;
    changed.preview.window_stroke = 1.25;

    for (default_svg, changed_svg) in [
        (
            first_scene_svg(&default, true),
            first_scene_svg(&changed, true),
        ),
        (
            spacing_svg(&default, true, true),
            spacing_svg(&changed, true, true),
        ),
    ] {
        assert_ne!(default_svg, changed_svg);
        assert!(changed_svg.contains(r#"rx="3.25""#), "window radius");
        assert!(changed_svg.contains(r#"rx="6.5""#), "canvas radius");
        assert!(changed_svg.contains(r#"stroke-width="1.25""#), "stroke");
        assert!(!changed_svg.contains(&format!(r#"rx="{}""#, default.preview.window_radius)));
        assert!(!changed_svg.contains(&format!(
            r#"stroke-width="{}""#,
            default.preview.window_stroke
        )));
    }

    let mut taller = default;
    taller.screen.bar_logical = 12.0;
    assert!(
        spacing_svg(&taller, true, true).contains("M0.375 12V"),
        "the panel bar follows the screen value"
    );
}

#[test]
fn a_changed_title_bar_changes_every_window_of_the_scene() {
    let default = DrawnValues::DEFAULT;
    let mut changed = default;
    changed.preview.title_bar.line_y = 6.5;
    changed.preview.title_bar.line_height = 0.75;
    changed.preview.title_bar.line_opacity = 0.3;

    let svg = first_scene_svg(&changed, false);
    let changed_y = format!(r#"y="{}""#, changed.preview.title_bar.line_y);
    let changed_height = format!(r#"height="{}""#, changed.preview.title_bar.line_height);
    let changed_opacity = format!(r#"opacity="{}""#, changed.preview.title_bar.line_opacity);
    for attribute in [
        changed_y.as_str(),
        changed_height.as_str(),
        changed_opacity.as_str(),
    ] {
        assert!(svg.contains(attribute), "the title bar lacks {attribute}");
    }
    let before = first_scene_svg(&default, false);
    let default_y = format!(r#"y="{}""#, default.preview.title_bar.line_y);
    let default_opacity = format!(r#"opacity="{}""#, default.preview.title_bar.line_opacity);
    for attribute in [default_y.as_str(), default_opacity.as_str()] {
        assert!(before.contains(attribute), "the default lacks {attribute}");
        assert!(!svg.contains(attribute), "the change keeps {attribute}");
    }
    assert!(
        !before.contains("<circle"),
        "a window has no title bar dots"
    );
}

#[test]
fn a_window_shows_its_title_bar_where_the_declared_clearance_allows() {
    let default = DrawnValues::DEFAULT;
    let bar = default.preview.title_bar;
    let room = bar.line_y + default.picture.title_clearance;
    let rect = |width: f64, height: f64| PreviewRect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    let wide = default.picture.title_min_width;
    assert!(rect(wide, room).fits_title_bar(&default));
    assert!(!rect(wide - 0.5, room).fits_title_bar(&default));
    assert!(!rect(wide, room - 0.5).fits_title_bar(&default));

    let mut lower = default;
    lower.preview.title_bar.line_y = bar.line_y + 2.0;
    assert!(
        !rect(wide, room).fits_title_bar(&lower),
        "the line moved down, the window needs more room"
    );
    let mut wider = default;
    wider.picture.title_min_width = wide + 5.0;
    assert!(!rect(wide, room).fits_title_bar(&wider));
}

#[test]
fn a_scene_window_too_small_for_the_title_bar_draws_none() {
    let mut roomy = DrawnValues::DEFAULT;
    roomy.picture.title_min_width = 1000.0;
    let svg = first_scene_svg(&roomy, false);
    assert!(!svg.contains(r#"class="line""#));
    assert!(!svg.contains("<circle"));
    assert!(first_scene_svg(&DrawnValues::DEFAULT, false).contains(r#"class="line""#));
}

#[test]
fn title_line_matches_the_inset_window_frame() {
    let drawn = DrawnValues::DEFAULT;
    let svg = first_scene_svg(&drawn, false);
    let stroke = drawn.preview.window_stroke;
    let body = svg
        .split(r#"<rect width=""#)
        .nth(1)
        .expect("window body")
        .split('"')
        .next()
        .expect("body width")
        .parse::<f64>()
        .expect("numeric body width");
    let line = svg
        .split(r#"<rect class="line" "#)
        .nth(1)
        .expect("title line")
        .split('>')
        .next()
        .expect("line attributes");
    assert!(line.contains(&format!(r#"x="{stroke:.2}""#)));
    assert!(line.contains(&format!(r#"width="{:.2}""#, body - 2.0 * stroke)));
}

#[test]
fn the_diagram_fit_maps_the_declared_grid_onto_its_rectangle() {
    let grid = DrawnValues::DEFAULT.diagram;
    let (width, height) = (f64::from(grid.width), f64::from(grid.height));
    let fit = DiagramFit::of(3.0 * width, 3.0 * height);
    assert_eq!(fit.scale, 3.0);
    assert_eq!(fit.point(0, 0), (0.0, 0.0));
    assert_eq!(
        fit.point(grid.width, grid.height),
        (3.0 * width, 3.0 * height)
    );

    // A wider rectangle centres the grid and keeps its aspect.
    let wide = DiagramFit::of(5.0 * width, 2.0 * height);
    assert_eq!(wide.scale, 2.0);
    assert_eq!(wide.left, 1.5 * width);
    assert_eq!(wide.top, 0.0);
}

fn inside(area: Rect, rect: PreviewRect) -> bool {
    const EPSILON: f64 = 1e-6;
    let (x, y) = (f64::from(area.x()), f64::from(area.y()));
    let (width, height) = (f64::from(area.width()), f64::from(area.height()));
    rect.x >= x - EPSILON
        && rect.y >= y - EPSILON
        && rect.x + rect.width <= x + width + EPSILON
        && rect.y + rect.height <= y + height + EPSILON
}

#[test]
fn the_preview_area_is_the_screen_every_picture_is_laid_out_in() {
    let options = LayoutOptions::default();
    let area = DrawnValues::DEFAULT.preview.area;
    for layout in LayoutId::ALL {
        let scene = build_scene(layout, &options).expect("a scene");
        assert_eq!(scene.area, area, "{layout:?}");
        let pictures = [
            ("arrangement", arrangement_frames(layout, 4, &options)),
            (
                "spacing",
                spacing_windows(layout, 4, &options, SpacingStyle::uniform(Some(40), 40))
                    .map(|windows| windows.into_iter().map(|window| window.rect).collect()),
            ),
            (
                "hud tiles",
                Some(
                    hud_tiles(layout)
                        .into_iter()
                        .map(|(rect, _)| rect)
                        .collect(),
                ),
            ),
        ];
        for (what, rects) in pictures {
            for rect in rects.expect("the layout engine accepts the layout") {
                assert!(inside(area, rect), "{layout:?} {what}: {rect:?}");
            }
        }
    }
}

#[test]
fn the_spacing_picture_and_the_screen_frame_follow_the_declared_area() {
    let mut wide = DrawnValues::DEFAULT;
    wide.preview.area = Rect::new(0, 0, 200, 100).expect("a rectangle");

    let svg = spacing_svg(&wide, false, false);
    assert!(svg.contains(r#"viewBox="0 0 200 100""#), "{svg}");
    assert!(svg.contains(r#"width="400" height="200""#), "{svg}");

    let screen = wide.screen;
    let inner = f64::from(screen.width) - 2.0 * screen.padding;
    let inner_height = f64::from(screen.height) - 2.0 * screen.padding;
    let (_, _, scale) = tessera_ui::preview::screen_picture(
        f64::from(screen.width),
        f64::from(screen.height),
        false,
        &wide,
    )
    .expect("room for the picture");
    assert_eq!(scale, (inner / 200.0).min(inner_height / 100.0));
    let (_, _, default_scale) = tessera_ui::preview::screen_picture(
        f64::from(screen.width),
        f64::from(screen.height),
        false,
        &DrawnValues::DEFAULT,
    )
    .expect("room for the picture");
    assert_ne!(scale, default_scale, "the declared area is what is read");
}

#[test]
fn inset_fill_is_distinct_from_the_macos_page_in_both_schemes() {
    use tessera_ui::provider::Design;
    let drawn = DrawnValues::for_design(Design::MacOs);
    for scheme in [drawn.light, drawn.dark] {
        let page = scheme.page.expect("macOS declares its page");
        assert_ne!(scheme.inset_fill, page);
    }
}

#[test]
fn preview_palette_follows_theme_roles() {
    use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};
    use tessera_ui::wcag::role_contrast;

    // The fixed palettes resolve the theme roles, never literals.
    for (scheme, dark) in [(ColorScheme::Dark, true), (ColorScheme::Light, false)] {
        let role = |color: Color| {
            let resolved = DefaultThemePalette.color(color, scheme);
            (resolved.red, resolved.green, resolved.blue)
        };
        let palette = if dark {
            DrawnValues::DEFAULT.dark.preview
        } else {
            DrawnValues::DEFAULT.light.preview
        };
        let (red, green, blue) = role(Color::Accent);
        assert_eq!(palette.accent.fill, PreviewColor(red, green, blue));
        // The Areas and Layouts text reads on its fill at 4.5:1 or more in both schemes.
        let ratio = role_contrast(
            &DefaultThemePalette,
            scheme,
            Color::Text,
            Color::WindowBackground,
        );
        assert!(ratio >= 4.5, "{scheme:?} text on fill: {ratio:.2}");
    }

    // A synthetic non-teal accent propagates to the preview windows and the dots stay
    // readable on it.
    let orange = PreviewColor(0xc2, 0x41, 0x0f);
    for dark in [true, false] {
        let palette = if dark {
            DrawnValues::DEFAULT.dark.preview
        } else {
            DrawnValues::DEFAULT.light.preview
        }
        .with_accent(orange);
        assert_eq!(palette.accent.fill, orange);
        assert_eq!(palette.accent.stroke, palette.window.stroke);
        assert!(contrast(palette.accent.stroke, palette.canvas) >= GRAPHIC_CONTRAST);
        assert_ne!(palette.window.fill, orange);
        let readable = contrast(palette.accent.dots, palette.accent.fill) >= 3.0;
        assert!(readable, "dots on the accent window");
    }
}

#[test]
fn a_mid_blue_tile_moves_when_neither_canvas_nor_ink_reads() {
    let blue = PreviewColor(53, 132, 228);
    let mut palette = DrawnValues::DEFAULT.light.preview;
    palette.canvas = PreviewColor(250, 250, 250);
    palette.ink = PreviewColor(48, 48, 48);
    for ink in [palette.canvas, palette.ink] {
        assert!(contrast(blue, ink) < 4.5);
    }
    let tile = palette.with_accent(blue).accent;
    assert_ne!(tile.fill, blue);
    assert!(contrast(tile.fill, tile.dots) >= 4.5);
    assert_ne!(tile.fill, tile.stroke);
}

#[test]
fn every_layout_replaces_the_old_tile_and_keeps_its_edge() {
    use tessera_ui::accent::{accent_fill, accent_in_force, report_system_accent};
    use tessera_ui::plugin::notify_accent;

    report_system_accent([53, 132, 228]);
    let blue = DrawnValues::DEFAULT.with_accent_in_force();
    for choice in [Some([255, 128, 0]), Some([1, 2, 3]), Some([255; 3]), None] {
        notify_accent(choice);
        let drawn = blue.with_accent_in_force();
        for (dark, scheme) in [(false, drawn.light), (true, drawn.dark)] {
            let palette = scheme.preview;
            let (fill, ink) = accent_fill(accent_in_force(dark).unwrap());
            assert_eq!(rgb(palette.accent.fill), fill.map(f64::from));
            assert_eq!(rgb(palette.accent.dots), ink.map(f64::from));
            assert!(contrast(palette.accent.fill, palette.accent.dots) >= 4.5);
            let canvas = rgb(palette.canvas);
            let ink = rgb(palette.ink);
            let wash = std::array::from_fn(|i| {
                (canvas[i] + (ink[i] - canvas[i]) * drawn.picture.canvas_ink).round()
            });
            for window in [palette.accent, palette.window] {
                assert!(contrast_ratio(rgb(window.stroke), wash) >= GRAPHIC_CONTRAST);
                assert!(contrast(window.stroke, palette.canvas) >= GRAPHIC_CONTRAST);
            }
            for layout in LayoutId::ALL {
                let scene = build_scene(layout, &LayoutOptions::default()).unwrap();
                let image = render_svg_with(&scene, &drawn, dark);
                assert!(
                    image.contains(&format!(
                        ".accent>rect{{fill:{};stroke:{}}}",
                        palette.accent.fill.hex(),
                        palette.accent.stroke.hex()
                    )),
                    "{layout:?}"
                );
                let original = render_svg_with(&scene, &blue, dark);
                if choice.is_some() {
                    assert_ne!(image, original, "{layout:?}");
                } else {
                    assert_eq!(image, original, "{layout:?}");
                }
            }
        }
    }
}

#[test]
fn a_notice_uses_the_current_gallery_pair_after_an_accent_change() {
    use tessera_ui::toolkit::appearance::EnvironmentAppearance;
    use tessera_ui::toolkit::names::ColorScheme;
    struct Dark;
    impl EnvironmentAppearance for Dark {
        fn color_scheme(&self) -> ColorScheme {
            ColorScheme::Dark
        }
    }

    let mut notice = DrawnValues::DEFAULT;
    for accent in [[53, 132, 228], [255, 128, 0]] {
        tessera_ui::plugin::notify_accent(Some(accent));
        notice = notice.for_notice(&Dark);
        let gallery = DrawnValues::DEFAULT.with_accent_in_force().dark.preview;
        assert_eq!(notice.dark.preview, gallery);
        let fill = notice.hud.main_tile.resolve(true);
        assert_eq!(
            PreviewColor(fill.red, fill.green, fill.blue),
            gallery.accent.fill
        );
        assert!(notice.hud.tile_border_width > 0.0);
    }
    tessera_ui::plugin::notify_accent(None);
}

#[test]
fn dropping_the_supplied_palette_repaints_the_card_in_the_current_accent() {
    use tessera_ui::plugin::notify_accent;
    notify_accent(Some([53, 132, 228]));
    let supplied = DrawnValues::DEFAULT.with_accent_in_force();
    notify_accent(Some([255, 128, 0]));
    let gallery = DrawnValues::DEFAULT.with_accent_in_force();
    for source in [Some(&supplied), None] {
        let card = DrawnValues::for_pictures(source);
        assert_eq!(card.light.preview, gallery.light.preview);
        assert_eq!(card.dark.preview, gallery.dark.preview);
        assert_ne!(
            card.light.preview.accent.fill,
            supplied.light.preview.accent.fill
        );
    }
    notify_accent(None);
}
