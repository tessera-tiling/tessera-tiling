// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preferences::layout_preview_slug;
use tessera_ui::preview::svg::{render_svg, render_svg_with};
use tessera_ui::preview::{PreviewColor, PreviewPalette, PreviewScene, build_scene};
use tessera_ui::toolkit::drawn::DrawnValues;

const PREVIEW_AREA: Rect = DrawnValues::DEFAULT.preview.area;
const PALETTE_DARK: PreviewPalette = DrawnValues::DEFAULT.dark.preview;
const PALETTE_LIGHT: PreviewPalette = DrawnValues::DEFAULT.light.preview;

fn default_options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    }
}

fn scenes() -> impl Iterator<Item = (LayoutId, PreviewScene)> {
    LayoutId::ALL.into_iter().map(|layout| {
        let scene = build_scene(layout, &default_options())
            .unwrap_or_else(|| panic!("failed to build scene for {layout:?}"));
        (layout, scene)
    })
}

fn attr<'a>(tag: &'a str, name: &str) -> &'a str {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle).expect("attribute present") + needle.len();
    let end = start + tag[start..].find('"').expect("closing quote");
    &tag[start..end]
}

fn numeric(tag: &str, name: &str) -> f64 {
    attr(tag, name).parse().expect("numeric attribute")
}

#[test]
fn render_is_deterministic() {
    for (layout, scene) in scenes() {
        assert_eq!(
            render_svg(&scene, &DrawnValues::DEFAULT),
            render_svg(&scene, &DrawnValues::DEFAULT),
            "render_svg should be deterministic for {layout:?}"
        );
    }
}

#[test]
fn svg_has_no_text_or_script() {
    for (layout, scene) in scenes() {
        let svg = render_svg(&scene, &DrawnValues::DEFAULT);
        assert!(!svg.contains("<text"), "{layout:?} contains <text");
        assert!(!svg.contains("<script"), "{layout:?} contains <script");
    }
}

#[test]
fn the_fixed_scheme_picture_is_the_finished_arrangement_without_animation() {
    for (layout, scene) in scenes() {
        let svg = render_svg_with(&scene, &DrawnValues::DEFAULT, true);
        assert!(!svg.contains("<animate"), "{layout:?} animates");
        assert_eq!(
            svg.matches("<g class=").count(),
            scene.windows.len(),
            "{layout:?}"
        );
    }
}

#[test]
fn svg_has_a_canvas_and_one_group_per_window() {
    for (layout, scene) in scenes() {
        let svg = render_svg(&scene, &DrawnValues::DEFAULT);

        assert_eq!(svg.matches(r#"class="canvas""#).count(), 1, "{layout:?}");
        assert_eq!(
            svg.matches("<g class=").count(),
            scene.windows.len(),
            "{layout:?}"
        );

        let expected_viewbox = format!(
            "viewBox=\"{} {} {} {}\"",
            PREVIEW_AREA.x(),
            PREVIEW_AREA.y(),
            PREVIEW_AREA.width(),
            PREVIEW_AREA.height()
        );
        assert!(svg.contains(&expected_viewbox), "{layout:?}");
    }
}

#[test]
fn windows_move_and_resize_without_scaling_their_corners() {
    for (layout, scene) in scenes() {
        let svg = render_svg(&scene, &DrawnValues::DEFAULT);
        assert!(svg.contains(r#"type="translate""#), "{layout:?}");
        assert!(svg.contains(r#"attributeName="width""#), "{layout:?}");
        assert!(svg.contains(r#"attributeName="height""#), "{layout:?}");
        assert!(!svg.contains("scale"), "{layout:?}");
        assert!(!svg.contains("matrix"), "{layout:?}");
    }
}

#[test]
fn only_accent_windows_use_the_accent_class() {
    for (layout, scene) in scenes() {
        let svg = render_svg(&scene, &DrawnValues::DEFAULT);
        let expected = scene.windows.iter().filter(|window| window.accent).count();
        assert_eq!(
            svg.matches(r#"<g class="accent""#).count(),
            expected,
            "{layout:?}"
        );
    }
}

#[test]
fn colors_follow_the_color_scheme() {
    let (_, scene) = scenes().next().expect("a scene");
    let svg = render_svg(&scene, &DrawnValues::DEFAULT);
    let (light, dark) = svg
        .split_once("@media (prefers-color-scheme:dark)")
        .expect("a dark variant");

    for palette_color in [PALETTE_LIGHT.ink, PALETTE_LIGHT.accent.fill] {
        assert!(light.contains(&palette_color.hex()));
    }
    for palette_color in [PALETTE_DARK.ink, PALETTE_DARK.accent.stroke] {
        assert!(dark.contains(&palette_color.hex()));
    }
}

#[test]
fn the_screen_is_the_ink_at_the_core_opacity_with_no_outline() {
    let (_, scene) = scenes().next().expect("a scene");
    let mut drawn = DrawnValues::DEFAULT;
    drawn.picture.canvas_ink = 0.31;
    for svg in [
        render_svg(&scene, &drawn),
        render_svg_with(&scene, &drawn, false),
    ] {
        assert!(
            svg.contains(&format!(
                ".canvas{{fill:{};fill-opacity:0.31;stroke:none}}",
                PALETTE_LIGHT.ink.hex()
            )),
            "{svg}"
        );
    }
}

#[test]
fn every_animation_has_a_valid_timeline() {
    for (layout, scene) in scenes() {
        let svg = render_svg(&scene, &DrawnValues::DEFAULT);
        for line in svg.lines().filter(|line| line.contains("<animate")) {
            let times: Vec<f64> = attr(line, "keyTimes")
                .split(';')
                .map(|value| value.parse().expect("numeric key time"))
                .collect();
            let values = attr(line, "values").split(';').count();
            let splines = attr(line, "keySplines").split(';').count();

            assert_eq!(times.first(), Some(&0.0), "{layout:?}: starts at 0");
            assert_eq!(times.last(), Some(&1.0), "{layout:?}: ends at 1");
            assert!(
                times.windows(2).all(|pair| pair[0] < pair[1]),
                "{layout:?}: key times must increase: {times:?}"
            );
            assert_eq!(values, times.len(), "{layout:?}");
            assert_eq!(splines, times.len() - 1, "{layout:?}");
            assert_eq!(attr(line, "calcMode"), "spline", "{layout:?}");
        }
        for group in svg.split("<g class=").skip(1) {
            let group = group.split("</g>").next().unwrap_or(group);
            for animation in [
                r#"attributeName="opacity""#,
                r#"type="translate""#,
                r#"attributeName="width""#,
                r#"attributeName="height""#,
            ] {
                assert!(
                    group.contains(animation),
                    "{layout:?}: a window lacks {animation}"
                );
            }
        }
    }
}

/// Viewers without SMIL read only the attributes, so they have to describe the
/// finished arrangement on their own.
#[test]
fn the_attributes_alone_draw_the_finished_arrangement() {
    for (layout, scene) in scenes() {
        let svg = render_svg(&scene, &DrawnValues::DEFAULT);
        let lines: Vec<&str> = svg.lines().collect();
        let last = scene.steps.len() - 1;

        let groups: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.trim_start().starts_with("<g class="))
            .map(|(index, _)| index)
            .collect();
        assert_eq!(groups.len(), scene.windows.len(), "{layout:?}");

        for (window, line) in groups.into_iter().enumerate() {
            let expected = scene.step_rect(last, window).expect("final rect");
            let transform = attr(lines[line], "transform");
            assert_eq!(
                transform,
                format!("translate({:.2} {:.2})", expected.x, expected.y),
                "{layout:?} window {window}"
            );
            assert!(!lines[line].contains("opacity"), "{layout:?}");

            let body = lines[line + 3];
            assert!((numeric(body, "width") - expected.width).abs() < 0.01);
            assert!((numeric(body, "height") - expected.height).abs() < 0.01);
        }
    }
}

#[test]
fn accent_comes_from_theme_not_literal() {
    // A synthetic non-teal accent: chips, tray, icons, layout SVGs and animated SVGs show
    // this accent, and no teal value appears anywhere in the render.
    let orange = PreviewColor(0xc2, 0x41, 0x0f);
    let drawn = DrawnValues::DEFAULT.with_accent(orange);
    let (_, scene) = scenes().next().expect("a scene");
    for dark in [true, false] {
        let svg = render_svg_with(&scene, &drawn, dark).to_lowercase();
        assert!(
            svg.contains(&orange.hex().to_lowercase()),
            "the synthetic accent is rendered"
        );
        for teal in ["#0f766e", "#5fd6c8", "#d5f0ec", "#16403c", "#06302c"] {
            assert!(!svg.contains(teal), "no teal {teal} in the render");
        }
    }
}

#[test]
fn the_files_are_the_approved_layout_pictures() {
    use tessera_ui::preview::artwork::Artwork;
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/layouts");
    for layout in LayoutId::ALL {
        let file = folder.join(format!("{}.svg", layout_preview_slug(layout)));
        let approved = Artwork::Layout(layout, 160)
            .source(false)
            .expect("approved artwork");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            approved,
            "{} is old: run the example generate_layout_svgs",
            file.display()
        );
    }
    assert_eq!(
        std::fs::read_to_string(folder.join("fullscreen.svg")).unwrap(),
        Artwork::Fullscreen
            .source(false)
            .expect("approved fullscreen artwork")
    );
}
