// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preview::{self, CellKind, ThumbnailCell};
use crate::toolkit::component::PreviewSpacing;
use crate::wcag::contrast_ratio;
use tessera_ui_test_support::{assert_eq, assert_ne};

fn pixel(image: &Thumbnail, x: usize, y: usize) -> [u8; 4] {
    image.rgba.as_chunks::<4>().0[y * image.width + x]
}

#[test]
fn prepared_swap_converts_frames_once_and_keeps_timing() {
    let drawn = DrawnValues::DEFAULT;
    let before = preview::tiles::thumbnail_miniature(LayoutId::Tall, 4);
    let after = preview::tiles::thumbnail_miniature(LayoutId::Grid, 4);
    let frames = PreparedSwap::for_hud(&before, &after, &drawn, (30, 19), false, false).unwrap();
    let expected = [
        frames.at(0)[0].pixels.rgba.clone(),
        frames.at(4900)[1].pixels.rgba.clone(),
    ];
    let mut converted = 0;
    let native = frames
        .map(|frame| {
            converted += 1;
            Some(frame.pixels.rgba)
        })
        .unwrap();
    let count = converted;
    assert!(count > 2);
    assert_eq!(native.at(0)[0], expected[0]);
    assert_eq!(native.at(4900)[1], expected[1]);
    assert_eq!(native.at(4900), native.at(8000));
    assert_eq!(converted, count);
}

#[test]
fn artwork_preparation_rejects_oversize_before_raster_and_replaces_scale() {
    let d = &DrawnValues::DEFAULT;
    let plan = |id| {
        preview::scene_plan_settled(
            &preview::build_scene(id, &LayoutOptions::default()).unwrap(),
            d,
            160.,
            100.,
        )
        .unwrap()
    };
    let before = plan(LayoutId::Tall);
    let after = plan(LayoutId::Grid);
    assert!(
        PreparedSwap::new(
            &before,
            &after,
            &d.light.preview,
            (u32::MAX, u32::MAX),
            false
        )
        .is_none()
    );
    assert!(PreparedSwap::new(&before, &after, &d.light.preview, (4096, 4096), false).is_none());
    let first = PreparedSwap::new(&before, &after, &d.light.preview, (30, 19), false).unwrap();
    let replacement =
        PreparedSwap::new(&before, &after, &d.light.preview, (60, 38), false).unwrap();
    assert_eq!(
        (first.at(0)[0].pixels.width, first.at(0)[0].pixels.height),
        (30, 19)
    );
    assert_eq!(
        (
            replacement.at(0)[0].pixels.width,
            replacement.at(0)[0].pixels.height
        ),
        (60, 38)
    );
    let mut calls = 0;
    let anim = PreparedAnimation::new(u32::MAX, u32::MAX, |mode| {
        calls += 1;
        Artwork::Diagram(Diagram::Swap).frame(false, None, None, mode)
    });
    assert!(anim.is_none());
    assert_eq!(calls, 1);
}

#[test]
fn artwork_node_swap_animates_miniature_cells_and_rejects_reordered_identities() {
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let locale = tessera_i18n::Localizer::with_locale("en");
    let mut before = preview::tiles::thumbnail_miniature(LayoutId::Tall, 4);
    for (index, piece) in before.tiled.iter_mut().enumerate() {
        piece.letter = "same".into();
        piece.window = Some(tessera_core::layout::WindowId::new(index as u64 + 1));
    }
    let mut after = before.clone();
    after.tiled.swap(0, 1);
    let first = after.tiled[0].rect;
    after.tiled[0].rect = after.tiled[1].rect;
    after.tiled[1].rect = first;
    let resolve = |mini| {
        let tree =
            TreeNode::new(NodeId::root(Surface::Hud), NodeKind::Preview).with_miniature(mini);
        ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 160,
                height: 100,
            }),
            &locale,
            DrawnValues::DEFAULT.into(),
        )
    };
    let context = PictureContext {
        dark: false,
        high_contrast: false,
        size: (160., 100.),
        playback: Playback::At(0),
    };
    let left = resolve(before.clone());
    assert!(
        left.prepared_swap(&resolve(after.clone()), context, (160, 100), false)
            .is_none()
    );
    after.tiled.swap(0, 1);
    let swap = left
        .prepared_swap(&resolve(after), context, (160, 100), false)
        .unwrap();
    assert_ne!(swap.at(0)[0].pixels, swap.at(600)[0].pixels);
}

#[test]
fn artwork_live_miniature_retains_actual_panes_on_every_surface() {
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let locale = tessera_i18n::Localizer::with_locale("en");
    let mut mini = preview::tiles::thumbnail_miniature(LayoutId::Tall, 4);
    mini.tiled[0].rect.width *= 0.55;
    mini.tiled[0].letter = "A".into();
    let expected = mini
        .artwork(&DrawnValues::DEFAULT, false, 160., 100.)
        .unwrap()
        .paint(160, 100)
        .unwrap();
    for surface in [Surface::Hud, Surface::Tray, Surface::Notification] {
        let node = TreeNode::new(NodeId::root(surface).child("preview"), NodeKind::Preview)
            .with_miniature(mini.clone());
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 160,
                height: 100,
            }),
            &locale,
            DrawnValues::DEFAULT.into(),
        );
        let context = ArtworkContext {
            design: crate::Design::MacOs,
            dark: false,
            high_contrast: false,
            rtl: false,
            foreground: PreviewColor(46, 52, 54),
            size: (160., 100.),
            playback: Playback::Still,
        };
        let actual = resolved.artwork(context).unwrap().paint(160, 100).unwrap();
        assert_eq!(actual.pixels, expected.pixels, "{surface:?}");
    }
}

#[test]
fn artwork_real_welcome_pro_and_spacing_nodes_select_their_approved_pictures() {
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let locale = tessera_i18n::Localizer::with_locale("en");
    let mut model = crate::preferences::PreferencesModel::new(&locale);
    model.welcome = Some(crate::preferences::Welcome {
        can_arrange: true,
        start_at_login: Some(true),
        needs_permission: false,
    });
    let tree = crate::preferences::pages::welcome::tree(&model).unwrap();
    let id = crate::preferences::pages::welcome::id()
        .child("picture")
        .child("after")
        .child("preview");
    fn find<'a>(node: &'a TreeNode, id: &NodeId) -> Option<&'a TreeNode> {
        if &node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, id))
    }
    let resolve = |node: &TreeNode, compact: bool| {
        let mut resolved = ResolvedNode::of(
            node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 160,
                height: 100,
            }),
            &locale,
            DrawnValues::DEFAULT.into(),
        );
        resolved.compact = compact;
        resolved
    };
    let context = ArtworkContext {
        design: crate::Design::MacOs,
        dark: false,
        high_contrast: false,
        rtl: false,
        foreground: PreviewColor(46, 52, 54),
        size: (160., 100.),
        playback: Playback::Still,
    };
    let expected = |diagram| {
        Artwork::Diagram(diagram)
            .frame(
                false,
                Some(&DrawnValues::DEFAULT.light.preview),
                Some(context.foreground),
                Playback::Still,
            )
            .unwrap()
            .raster(160, 100)
            .unwrap()
    };
    let welcome = resolve(find(&tree, &id).unwrap(), false);
    assert_eq!(
        welcome.artwork(context).unwrap().raster(160, 100).unwrap(),
        expected(Diagram::Welcome)
    );
    let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram)
        .with_diagram(crate::preferences::diagram::pro_tiles());
    assert_eq!(
        resolve(&node, true)
            .artwork(context)
            .unwrap()
            .raster(160, 100)
            .unwrap(),
        expected(Diagram::ProApp)
    );
    assert_eq!(
        resolve(&node, false)
            .artwork(context)
            .unwrap()
            .raster(160, 100)
            .unwrap(),
        expected(Diagram::Pro)
    );
    let frame = crate::toolkit::component::PreviewFrame {
        spacing: Some(PreviewSpacing::default()),
        ..crate::toolkit::component::PreviewFrame::monitor_topology(0.625)
    };
    let node =
        TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Preview).with_preview(frame);
    assert_eq!(
        resolve(&node, false)
            .artwork(context)
            .unwrap()
            .raster(160, 100)
            .unwrap(),
        expected(Diagram::SpacingSmall)
    );
}

#[test]
fn artwork_motion_swap_reuses_the_first_pass_and_stops() {
    let d = &DrawnValues::DEFAULT;
    let plan = |id| {
        preview::scene_plan_settled(
            &preview::build_scene(id, &LayoutOptions::default()).unwrap(),
            d,
            160.,
            100.,
        )
        .unwrap()
    };
    let a = plan(LayoutId::Tall);
    let b = plan(LayoutId::Grid);
    let sequence =
        |reduced| PreparedSwap::new(&a, &b, &d.light.preview, (160, 100), reduced).unwrap();
    let moving = sequence(false);
    let still = sequence(true);
    assert!(std::ptr::eq(moving.at(600), moving.at(3050)));
    assert_ne!(moving.at(600)[0].pixels, moving.at(0)[0].pixels);
    assert_eq!(moving.at(4900)[1].pixels, still.at(0)[1].pixels);
    assert!(std::ptr::eq(still.at(0), still.at(1400)));
}

#[test]
fn artwork_swap_moves_only_sample_main_and_last_in_now_panel() {
    let before: Vec<_> = (0..4)
        .map(|i| PreviewRect {
            x: f64::from(i) * 40.,
            y: 0.,
            width: 40.,
            height: 100.,
        })
        .collect();
    let mut after = before.clone();
    after.swap(0, 3);
    let (now, suggested) = swap_frames(&before, &after, (160., 100.), Playback::At(600)).unwrap();
    assert_ne!(now[0], before[0]);
    assert_eq!(&now[1..3], &before[1..3]);
    assert_ne!(now[3], before[3]);
    assert_eq!(suggested, before);
    assert_eq!(
        swap_frames(&before, &after, (160., 100.), Playback::At(3050)).unwrap(),
        (now, suggested)
    );
    assert_eq!(
        swap_frames(&before, &after, (160., 100.), Playback::At(4900)).unwrap(),
        (before, after)
    );
}
#[test]
fn hud_comparison_keeps_card_thumbnail_geometry_while_animating() {
    use crate::preview::tiles::{HUD_SAMPLE_WINDOWS, thumbnail_miniature};
    let before = thumbnail_miniature(LayoutId::Tall, HUD_SAMPLE_WINDOWS);
    let after = thumbnail_miniature(LayoutId::Grid, HUD_SAMPLE_WINDOWS);
    let (left, right) = comparison_miniatures(&before, &after, Playback::At(600)).unwrap();
    assert_ne!(left.tiled[0].rect, before.tiled[0].rect);
    assert_eq!(left.tiled[1].rect, before.tiled[1].rect);
    assert_ne!(left.tiled[3].rect, before.tiled[3].rect);
    assert_eq!(right.tiled[0].rect, before.tiled[0].rect);
    let (left, right) = comparison_miniatures(&before, &after, Playback::At(4900)).unwrap();
    assert_eq!(left, before);
    assert_eq!(right, after);
    assert!(crate::preview::tiles::hud_thumbnail_plan(&left, &DrawnValues::DEFAULT).is_some());
}
#[test]
fn artwork_symbol_mapping_selects_the_approved_files() {
    for (symbol, name) in [
        (Symbol::Section(SectionId::About), "about"),
        (Symbol::Level(Level::Info), "information"),
        (Symbol::Level(Level::Failure), "error"),
        (Symbol::StatusGranted, "ok"),
        (Symbol::StatusDenied, "fail"),
        (Symbol::StatusRevoked, "block"),
        (Symbol::Warning, "warning"),
        (Symbol::Grip, "grip-narrow"),
    ] {
        for dark in [false, true] {
            let theme = if dark { "dark" } else { "light" };
            let source = approved_pixels::approved(&format!("{theme}/icons/{name}"));
            let actual = Artwork::symbol(symbol, true).unwrap().source(dark).unwrap();
            assert_eq!(actual, source);
        }
    }
}

#[test]
fn artwork_motion_prepared_frames_hold_the_approved_intermediate_pose() {
    let art = Artwork::Diagram(Diagram::Swap);
    let seq = PreparedAnimation::new(72, 48, |p| art.frame(false, None, None, p)).unwrap();
    assert_eq!(seq.duration_ms, 400);
    assert_eq!(seq.loop_ms, 0);
    let middle = &seq.at(198).pixels;
    assert_ne!(middle, &seq.at(0).pixels);
    assert_ne!(middle, &seq.at(400).pixels);
    assert!(std::ptr::eq(seq.at(400), seq.at(999)));
    let before = [
        PreviewRect {
            x: 0.,
            y: 0.,
            width: 80.,
            height: 100.,
        },
        PreviewRect {
            x: 80.,
            y: 0.,
            width: 80.,
            height: 100.,
        },
    ];
    let after = [before[1], before[0]];
    let (near, held) = swap_frames(&before, &after, (160., 100.), Playback::At(600)).unwrap();
    assert_eq!(
        (near[0].x, near[0].y, near[1].x, near[1].y),
        (25.6, 8., 54.4, -8.)
    );
    assert_eq!(held, before);
    let (back, moving) = swap_frames(&before, &after, (160., 100.), Playback::At(1400)).unwrap();
    assert_eq!(back, before);
    assert!(moving[0].x > 60. && moving[0].x < 80.);
}

#[test]
fn artwork_spacing_high_contrast_replaces_the_secondary_rim() {
    let drawn = &DrawnValues::DEFAULT;
    let mut frame = crate::toolkit::component::PreviewFrame::monitor_topology(0.625);
    frame.spacing = Some(PreviewSpacing {
        gap: Some(10),
        ..Default::default()
    });
    for dark in [false, true] {
        let render = |high| {
            frame
                .artwork(drawn, dark, high, 420., 270., Playback::Still)
                .unwrap()
                .raster(1680, 1080)
                .unwrap()
        };
        let normal = render(false);
        let strong = render(true);
        let p = preview::preview_palette(drawn, dark);
        let count = |img: &Thumbnail| {
            img.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|v| **v == [p.ink.0, p.ink.1, p.ink.2, 255])
                .count()
        };
        assert!(count(&strong) > count(&normal) + 100);
    }
}

#[test]
fn artwork_spacing_preserves_the_screen_and_reserved_strip() {
    let d = &DrawnValues::DEFAULT;
    let picture = |menu_bar| {
        preview::spacing_plan(
            &PreviewSpacing {
                menu_bar,
                ..Default::default()
            },
            d,
            420.,
            285.,
        )
        .unwrap()
        .artwork(&d.light.preview)
        .raster(420, 285)
        .unwrap()
    };
    let with = picture(true);
    let without = picture(false);
    for image in [&with, &without] {
        assert!(pixel(image, 210, 0)[3] > pixel(image, 210, 4)[3]);
        assert!(pixel(image, 210, 4)[3] > 0);
        assert_eq!(pixel(image, 0, 0)[3], 0);
    }
    assert!(pixel(&with, 210, 14)[3] > pixel(&without, 210, 14)[3]);
    assert_ne!(pixel(&with, 210, 4), pixel(&with, 210, 281));
}

#[test]
fn artwork_floating_has_shadow_and_broken_rim() {
    let d = &DrawnValues::DEFAULT;
    let cell = ThumbnailCell {
        window: None,
        rect: PreviewRect {
            x: 32.,
            y: 22.,
            width: 88.,
            height: 50.,
        },
        letter: String::new(),
        kind: CellKind::Floating,
    };
    let mut plan = preview::thumbnail_plan(&[cell], 0, d, 160., 100., None).unwrap();
    plan.canvas = None;
    let image = plan.artwork(&d.light.preview).raster(640, 400).unwrap();
    assert!(pixel(&image, 250, 290)[3] > 0);
    let rim: Vec<_> = (160..440).map(|x| pixel(&image, x, 89)[0] < 160).collect();
    assert!(rim.windows(2).filter(|pair| pair[0] != pair[1]).count() > 4);
}

#[test]
fn artwork_palette_live_roles_and_contrast() {
    let d = &DrawnValues::DEFAULT;
    let scene = preview::build_scene_with(LayoutId::Tall, &LayoutOptions::default(), 2).unwrap();
    let plan = preview::scene_plan_settled(&scene, d, 160., 100.).unwrap();
    for dark in [false, true] {
        let p = preview::preview_palette(d, dark);
        let image = plan.artwork(p).raster(640, 400).unwrap();
        let main = plan.windows[0].body.rect;
        let secondary = plan.windows[1].body.rect;
        let sample = |r: PreviewRect, off: f64| {
            pixel(
                &image,
                ((r.x + off) * 4.) as usize,
                ((r.y + r.height * 0.35) * 4.) as usize,
            )
        };
        let strength = |p: [u8; 4]| p[2].abs_diff(p[0]);
        assert!(strength(sample(main, 8.)) > strength(sample(secondary, 8.)));
        let edge = sample(main, 0.5);
        let inside = sample(main, 2.);
        assert!(edge[0].abs_diff(inside[0]) < 8, "main must have no rim");
        let paper = [p.canvas.0, p.canvas.1, p.canvas.2].map(f64::from);
        let rim = sample(secondary, 0.25);
        assert!(
            contrast_ratio(paper, [rim[0], rim[1], rim[2]].map(f64::from)) >= 3.0,
            "{dark} {rim:?}"
        );
        let label = ThumbnailCell {
            window: None,
            rect: main,
            letter: "M".into(),
            kind: CellKind::Main,
        };
        let labeled = preview::thumbnail_plan(&[label], 0, d, 160., 100., None).unwrap();
        let frame = labeled.artwork(p);
        let labels = frame.labels();
        let l = &labels[0];
        let r = labeled.cells[0].body.rect;
        assert_eq!(l.center, (r.x + r.width / 2., r.y + r.height / 2.));
        assert_eq!(l.size, labeled.cells[0].letter_size);
        assert_eq!(l.color, p.ink);
        assert!(contrast_ratio(paper, [l.color.0, l.color.1, l.color.2].map(f64::from)) >= 4.5);
    }
}

#[test]
fn artwork_scene_live_count_orientation_and_stacks() {
    let mut drawn = DrawnValues::DEFAULT;
    for (width, height) in [(160, 100), (100, 160)] {
        drawn.preview.area = tessera_core::geometry::Rect::new(0, 0, width, height).unwrap();
        for n in [1, 2] {
            let options = LayoutOptions {
                main_pane_count: n,
                ..Default::default()
            };
            let scene =
                preview::build_scene_in(LayoutId::Tall, &options, 5, drawn.preview.area).unwrap();
            let plan =
                preview::scene_plan_settled(&scene, &drawn, width.into(), height.into()).unwrap();
            let image = plan
                .artwork(&drawn.light.preview)
                .raster(width, height)
                .unwrap();
            assert_eq!(plan.windows.len(), 5);
            for (i, window) in scene.windows.iter().enumerate() {
                let r = window.frame;
                let p = pixel(
                    &image,
                    r.x() as usize + r.width() as usize / 2,
                    r.y() as usize + r.height() as usize / 2,
                );
                assert_eq!(
                    p[2].saturating_sub(p[0]) > 80,
                    i < n,
                    "{width}x{height} {i} {p:?}"
                );
            }
        }
        let stack = preview::build_scene_in(
            LayoutId::Maximized,
            &LayoutOptions::default(),
            5,
            drawn.preview.area,
        )
        .unwrap();
        let plan =
            preview::scene_plan_settled(&stack, &drawn, width.into(), height.into()).unwrap();
        assert_eq!(plan.artwork(&drawn.light.preview).labels()[0].text, "+4");
    }
}
