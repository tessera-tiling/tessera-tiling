// SPDX-License-Identifier: GPL-3.0-or-later
use objc2::rc::Retained;
use objc2_app_kit::NSImage;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::pages::previews::{
    layout_preview, picture_plan_settled, spacing_preview,
};
use tessera_ui::preview::{PaletteRole, PicturePlan, ScreenPlan};
use tessera_ui::toolkit::component::{PreviewFrame, PreviewSpacing};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};

use super::thumbnail_image;
use crate::thumbnail::is_dark;

/// The drawn values the pictures are drawn with.
const DRAWN: DrawnValues = DrawnValues::DEFAULT;
fn resolved(frame: PreviewFrame) -> std::rc::Rc<tessera_ui::toolkit::factory::ResolvedNode> {
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::layout::container_hints;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("preview"),
        NodeKind::Preview,
    )
    .with_preview(frame);
    std::rc::Rc::new(ResolvedNode::of(
        &node,
        None,
        0,
        Position::Container(container_hints(&node, false, &DRAWN)),
        &tessera_i18n::Localizer::with_locale("en"),
        std::rc::Rc::new(DRAWN),
    ))
}
/// The frame the Layouts page declares for the picture of `layout`.
fn layout_frame(layout: LayoutId) -> PreviewFrame {
    layout_preview(&NodeId::root(Surface::Preferences), "test", layout, &DRAWN)
        .preview
        .expect("a layout picture has a frame")
}

/// The settled plan of the picture of `layout` in `size`, as `show_preview` draws it first.
fn layout_plan(layout: LayoutId, size: (f64, f64)) -> PicturePlan {
    picture_plan_settled(&layout_frame(layout), &DRAWN, size.0, size.1).expect("a plan")
}

/// The settled picture of `layout` as an image, as `show_preview` draws it first.
fn layout_thumbnail(layout: LayoutId, size: (f64, f64)) -> Retained<NSImage> {
    thumbnail_image(Some(layout_plan(layout, size)), size, DRAWN)
}

/// The plan of the spacing picture in `size`, with or without the panel strip, from the
/// frame the Spacing page declares.
fn spacing_plan_of(menu_bar: bool, size: (f64, f64)) -> Option<PicturePlan> {
    let spacing = PreviewSpacing {
        menu_bar,
        ..Default::default()
    };
    let frame = spacing_preview(&NodeId::root(Surface::Preferences), spacing, &DRAWN)
        .preview
        .expect("the spacing picture has a frame");
    picture_plan_settled(&frame, &DRAWN, size.0, size.1)
}

/// The frame the core plans for a 200 x 120 spacing picture, with or without the panel strip.
fn screen_of(menu_bar: bool) -> ScreenPlan {
    spacing_plan_of(menu_bar, (200.0, 120.0))
        .and_then(|plan| plan.screen)
        .expect("the spacing picture has a frame")
}

/// `screen` alone, drawn in an image of `size` pixels in the scheme `dark` names.
fn screen_image(screen: ScreenPlan, dark: bool, size: (usize, usize)) -> Retained<NSImage> {
    crate::thumbnail::drawn((size.0 as f64, size.1 as f64), false, move |_| {
        super::draw_screen(&screen, dark, &DRAWN);
    })
}

/// `.lv-more`: windows stacked on one frame (Maximized) show once, and a pill
/// "+N" in the plan's colour sits at the bottom right of the thumbnail, over the main pane.
/// A layout that shows every window has no pill.
#[test]
fn a_thumbnail_counts_the_windows_hidden_behind_others_in_a_pill() {
    let at = |layout: LayoutId| {
        let image = layout_thumbnail(layout, (130.0, 81.0));
        // The padding on the right of the pill: 3 pt in from its edge, at its middle.
        tessera_ui_test_support::macos::thumbnail::pixels(&image)[71 * 130 + 122]
    };
    // The pill is filled with the colour the plan names, the canvas'. The test does not
    // choose the appearance it runs in.
    let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let pill = super::palette_of(dark, &DRAWN).color(PaletteRole::Canvas);
    let pill = [pill.0, pill.1, pill.2];
    let near = |pixel: [u8; 4]| {
        pixel[..3]
            .iter()
            .zip(pill)
            .all(|(channel, pill)| channel.abs_diff(pill) <= 3)
    };
    assert!(
        near(at(LayoutId::Maximized)),
        "maximized: {:?}, pill {pill:?}",
        at(LayoutId::Maximized)
    );
    assert!(!near(at(LayoutId::Tall)), "tall: {:?}", at(LayoutId::Tall));
}

/// The cycle row and the "Add layout" item draw the layout without a window.
#[test]
fn every_layout_thumbnail_paints_outside_any_window() {
    for layout in LayoutId::ALL {
        let image = layout_thumbnail(layout, (56.0, 36.0));
        assert!(
            tessera_ui_test_support::macos::thumbnail::painted(&image) > 56 * 36 / 4,
            "{layout:?}: the thumbnail is blank"
        );
    }
}
#[test]
fn the_main_window_has_the_approved_gradient() {
    let size = (160.0, 100.0);
    let plan = layout_plan(LayoutId::Tall, size);
    let window = plan
        .windows
        .iter()
        .find(|window| window.fill == PaletteRole::AccentFill)
        .unwrap();
    let pixels =
        tessera_ui_test_support::macos::thumbnail::pixels(&layout_thumbnail(LayoutId::Tall, size));
    let sample = |fraction: f64| {
        let rect = window.body.rect;
        let x = (plan.fit.left + (rect.x + rect.width * 0.5) * plan.fit.scale) as usize;
        let y = (plan.fit.top + (rect.y + rect.height * fraction) * plan.fit.scale) as usize;
        pixels[y * 160 + x]
    };
    assert_ne!(
        sample(0.3),
        sample(0.7),
        "the main pane must have a gradient"
    );
}
#[test]
fn default_layout_preview_matches_the_approved_optical_plate() {
    use tessera_ui::preview::artwork::Playback;
    let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let frame = layout_frame(LayoutId::Tall);
    let expected = frame
        .artwork(&DRAWN, dark, false, 160.0, 100.0, Playback::Still)
        .unwrap()
        .raster(160, 100)
        .unwrap();
    let image = super::preview_image(resolved(frame), (160.0, 100.0), Playback::Still);
    let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let mut compared = 0;
    let mut matched = 0;
    for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
        if expected[3] == 255 {
            compared += 1;
            if pixel
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(*b) <= 12)
            {
                matched += 1;
            }
        }
    }
    assert!(
        compared > 0 && matched * 100 >= compared * 99,
        "{matched}/{compared} matching pixels"
    );
}
#[test]
fn animated_preview_matches_sampled_neutral_frames() {
    use tessera_ui::preview::artwork::Playback;
    let frame = tessera_ui::preferences::pages::previews::sample_preview(
        &NodeId::root(Surface::Preferences),
        "animated",
        LayoutId::Tall,
        &DRAWN,
        None,
        4,
        None,
    )
    .preview
    .unwrap();
    let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let mut previous = None;
    for playback in [Playback::At(0), Playback::Still] {
        let expected = frame
            .artwork(&DRAWN, dark, false, 160.0, 100.0, playback)
            .unwrap()
            .raster(160, 100)
            .unwrap();
        let image = super::preview_image(resolved(frame), (160.0, 100.0), playback);
        let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
        let mut compared = 0;
        let mut matched = 0;
        for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
            if expected[3] > 8 {
                compared += 1;
                let alpha = u16::from(expected[3]);
                let premultiplied = [
                    (u16::from(expected[0]) * alpha / 255) as u8,
                    (u16::from(expected[1]) * alpha / 255) as u8,
                    (u16::from(expected[2]) * alpha / 255) as u8,
                    expected[3],
                ];
                if pixel
                    .iter()
                    .zip(premultiplied)
                    .all(|(a, b)| a.abs_diff(b) <= 16)
                {
                    matched += 1;
                }
            }
        }
        assert!(
            compared > 0 && matched * 10 >= compared * 8,
            "{playback:?}: {matched}/{compared}"
        );
        if let Some(previous) = previous {
            assert_ne!(actual, previous, "the animation must change the picture");
        }
        previous = Some(actual);
    }
}

/// The spacing picture keeps its menu bar above the windows.
#[test]
fn the_spacing_picture_has_its_bar_on_top_and_its_windows_under_it() {
    let size = (420.0, 262.0);
    let plan = spacing_plan_of(true, size);
    let image = super::thumbnail_image(plan, size, DRAWN);
    let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let width = size.0 as usize;
    let alpha = |x: usize, y: usize| pixels[y * width + x][3];
    let bar_row = DRAWN.screen.padding as usize + DRAWN.screen.bar as usize / 2;
    assert!(alpha(width / 2, bar_row) > 60, "the bar is on top");
    assert!(
        tessera_ui_test_support::macos::thumbnail::painted(&image) > 420 * 262 / 2,
        "the windows and the screen fill the picture"
    );
}

#[test]
fn windows_match_the_neutral_artwork() {
    let plan = layout_plan(LayoutId::ALL[0], (160.0, 100.0));
    let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&layout_thumbnail(
        LayoutId::ALL[0],
        (160.0, 100.0),
    ));
    let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let expected = plan
        .artwork(&super::palette_of(dark, &DRAWN))
        .raster(160, 100)
        .unwrap();
    for window in &plan.windows {
        let rect = window.body.rect;
        let x = (plan.fit.left + (rect.x + rect.width / 2.0) * plan.fit.scale) as usize;
        let y = (plan.fit.top + (rect.y + rect.height / 2.0) * plan.fit.scale) as usize;
        let offset = (y * 160 + x) * 4;
        let actual = pixels[y * 160 + x];
        assert!(
            actual
                .iter()
                .zip(&expected.rgba[offset..offset + 4])
                .all(|(a, b)| a.abs_diff(*b) <= 8),
            "{:?}: {actual:?} != {:?}",
            window.fill,
            &expected.rgba[offset..offset + 4]
        );
    }
}

/// The screen the picture stands on is a rounded gradient with a darker bar
/// for the menu bar along its top, and nothing outside the corners.
#[test]
fn the_screen_is_a_rounded_gradient_with_a_bar_on_top() {
    let (width, height) = (200usize, 120usize);
    let image = screen_image(screen_of(true), false, (width, height));
    let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let alpha = |x: usize, y: usize| pixels[y * width + x][3];
    assert_eq!(alpha(0, 0), 0, "the corner is rounded off");
    let bar_row = DRAWN.screen.padding as usize + DRAWN.screen.bar as usize / 2;
    let gap_row = (DRAWN.screen.padding + DRAWN.screen.bar) as usize + 2;
    assert!(
        alpha(width / 2, gap_row) > 20,
        "the gradient tints the screen"
    );
    assert!(
        alpha(width / 2, bar_row) > alpha(width / 2, gap_row) + 40,
        "the bar is darker than the screen under it"
    );
}

/// The bar stands on the screen only when the core says the menu bar keeps its strip.
#[test]
fn the_screen_has_no_bar_when_the_menu_bar_keeps_no_strip() {
    let (width, height) = (200usize, 120usize);
    let image = screen_image(screen_of(false), false, (width, height));
    let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let alpha = |x: usize, y: usize| pixels[y * width + x][3];
    let bar_row = DRAWN.screen.padding as usize + DRAWN.screen.bar as usize / 2;
    let gap_row = (DRAWN.screen.padding + DRAWN.screen.bar) as usize + 2;
    assert!(
        alpha(width / 2, bar_row).abs_diff(alpha(width / 2, gap_row)) < 10,
        "the screen is one gradient from top to bottom"
    );
}

/// The gradient ends in the declared accent-fill role in both themes.
#[test]
fn the_screen_gradient_ends_in_the_accent_fill_in_both_themes() {
    let (width, height) = (200usize, 120usize);
    for dark in [false, true] {
        let screen = screen_of(true);
        let image = screen_image(screen, dark, (width, height));
        let [red, green, blue, alpha] = tessera_ui_test_support::macos::thumbnail::pixels(&image)
            [(height - 16) * width + width - 16];
        let theme = if dark { "dark" } else { "light" };
        assert!((40..=70).contains(&alpha), "{theme}: alpha {alpha}");
        let expected = super::palette_of(dark, &DRAWN).color(screen.gradient.end);
        let unpremul = |channel: u8| (u32::from(channel) * 255 / u32::from(alpha.max(1))) as u8;
        let got = [unpremul(red), unpremul(green), unpremul(blue)];
        assert!(
            got[0].abs_diff(expected.0) <= 16
                && got[1].abs_diff(expected.1) <= 16
                && got[2].abs_diff(expected.2) <= 16,
            "{theme}: {got:?} does not match accent fill {:?}",
            [expected.0, expected.1, expected.2]
        );
    }
}

/// The screen behind the windows is painted with the opacity the plan declares for it, not
/// as a solid fill.
#[test]
fn the_canvas_is_painted_with_the_opacity_the_plan_declares() {
    const SIZE: (usize, usize) = (640, 400);
    let (width, height) = (SIZE.0 as f64, SIZE.1 as f64);
    let mut checked = 0;
    for layout in LayoutId::ALL {
        let plan = layout_plan(layout, (width, height));
        let canvas = plan.canvas.expect("a layout picture has a screen");
        assert!(canvas.opacity < 1.0, "the canvas is a translucent ink");
        let image = layout_thumbnail(layout, (width, height));
        let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
        let (fit, rect, radius) = (plan.fit, canvas.shape.rect, canvas.shape.radius);
        let margin = 1.0 / fit.scale;
        // A pixel of the canvas that no window and no corner touches.
        let bare = (0..SIZE.1)
            .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let px = (x as f64 + 0.5 - fit.left) / fit.scale;
                let py = (y as f64 + 0.5 - fit.top) / fit.scale;
                let across = px > rect.x + margin
                    && px < rect.x + rect.width - margin
                    && py > rect.y + margin
                    && py < rect.y + rect.height - margin;
                let corner = (px < rect.x + radius || px > rect.x + rect.width - radius)
                    && (py < rect.y + radius || py > rect.y + rect.height - radius);
                across
                    && !corner
                    && plan.windows.iter().all(|window| {
                        let body = window.body.rect;
                        px < body.x - margin
                            || px > body.x + body.width + margin
                            || py < body.y - margin
                            || py > body.y + body.height + margin
                    })
            });
        let Some((x, y)) = bare else { continue };
        checked += 1;
        let [red, green, blue, alpha] = pixels[y * SIZE.0 + x];
        let want = (canvas.opacity * 255.0).round() as u8;
        assert!(
            alpha.abs_diff(want) <= 2,
            "{layout:?}: the canvas pixel has alpha {alpha}, the plan says {want}"
        );
        // The canvas is filled in `canvas.fill` from the active palette at `canvas.opacity`.
        // The pixel is premultiplied by its alpha.
        let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
        let expected = super::palette_of(dark, &DRAWN).color(canvas.fill);
        let unpremul = |channel: u8| (u32::from(channel) * 255 / u32::from(alpha.max(1))) as u8;
        let got = [unpremul(red), unpremul(green), unpremul(blue)];
        assert!(
            got[0].abs_diff(expected.0) <= 20
                && got[1].abs_diff(expected.1) <= 20
                && got[2].abs_diff(expected.2) <= 20,
            "{layout:?}: canvas color mismatch: got {got:?}, expected {:?}",
            [expected.0, expected.1, expected.2]
        );
    }
    assert!(checked > 0, "no layout leaves a bare spot of canvas");
}

#[test]
fn monitor_topology_matches_neutral_artwork() {
    use tessera_ui::toolkit::component::{MonitorRect, MonitorTopology};
    let topology = MonitorTopology {
        monitors: vec![
            MonitorRect {
                id: 7,
                name: "Left".into(),
                connector: None,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                active: true,
                focused: true,
            },
            MonitorRect {
                id: 9,
                name: "Right".into(),
                connector: None,
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                active: false,
                focused: false,
            },
        ],
    };
    let aspect = 0.5;
    let size = tessera_ui::toolkit::design_values::DesignValues::monitor_topology_size(aspect);
    let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let palette = super::palette_of(dark, &DRAWN);
    let expected = topology
        .artwork(&palette, size.0, size.1)
        .unwrap()
        .raster(size.0 as u32, size.1 as u32)
        .unwrap();
    let mut node = resolved(layout_frame(LayoutId::Tall));
    std::rc::Rc::get_mut(&mut node).unwrap().monitor_topology = Some(topology);
    let actual =
        tessera_ui_test_support::macos::thumbnail::pixels(&super::topology_image(&node, aspect));
    let mut compared = 0;
    let mut matched = 0;
    for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
        if expected[3] == 255 {
            compared += 1;
            if pixel
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(*b) <= 12)
            {
                matched += 1;
            }
        }
    }
    assert!(
        compared > 0 && matched * 10 >= compared * 8,
        "{matched}/{compared} matching pixels"
    );
}

#[test]
fn the_stroke_follows_the_scheme_of_the_appearance() {
    use tessera_ui::preferences::{diagram::RowDiagram, pages::previews::diagram_plan};
    let geometry = RowDiagram::PointerFollowsFocus.geometry();
    for dark in [false, true] {
        let plan = diagram_plan(&geometry, &DRAWN, 72.0, 48.0, dark);
        let expected = if dark {
            DRAWN.dark.preview.accent.stroke
        } else {
            DRAWN.light.preview.accent.stroke
        };
        assert_eq!(plan.stroke, expected);
    }
}

fn compare_diagram(
    geometry: tessera_ui::preferences::diagram::DiagramGeometry,
    compact: bool,
    size: (u32, u32),
    artwork: tessera_ui::preview::artwork::Artwork,
) {
    use tessera_ui::preview::artwork::Playback;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::layout::Rect;
    let tree = TreeNode::new(
        NodeId::root(Surface::Preferences).child("diagram-test"),
        NodeKind::Diagram,
    )
    .with_diagram(geometry);
    let mut node = ResolvedNode::of(
        &tree,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        std::rc::Rc::new(DRAWN),
    );
    node.compact = compact;
    let dark = is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let palette = super::palette_of(dark, &DRAWN);
    let expected = artwork
        .frame(dark, Some(&palette), None, Playback::Still)
        .unwrap()
        .raster(size.0, size.1)
        .unwrap();
    let image = super::preview_image(
        std::rc::Rc::new(node),
        (f64::from(size.0), f64::from(size.1)),
        Playback::Still,
    );
    let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let (mut compared, mut matched) = (0, 0);
    for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
        if expected[3] == 255 {
            compared += 1;
            if pixel
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(*b) <= 12)
            {
                matched += 1;
            }
        }
    }
    assert!(
        compared > 0 && matched * 10 >= compared * 8,
        "{matched}/{compared} matching pixels"
    );
}

#[test]
fn mouse_diagram_matches_the_approved_artwork() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::artwork::{Artwork, Diagram};
    let geometry = RowDiagram::PointerFollowsFocus.geometry();
    let diagram = Diagram::for_geometry(&geometry, false).unwrap();
    compare_diagram(geometry, false, (72, 48), Artwork::Diagram(diagram));
}

#[test]
fn compact_pro_uses_the_approved_compact_artwork() {
    use tessera_ui::preview::artwork::{Artwork, Diagram};
    compare_diagram(
        tessera_ui::preferences::diagram::pro_tiles(),
        true,
        (160, 100),
        Artwork::Diagram(Diagram::ProApp),
    );
}
