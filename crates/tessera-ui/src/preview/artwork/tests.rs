// SPDX-License-Identifier: GPL-3.0-or-later
mod approved_pixels;
mod live_paint;

use super::*;
use crate::toolkit::drawn::DrawnValues;
use tessera_core::layout::LayoutOptions;
use tessera_ui_test_support::{assert_eq, assert_ne};
#[test]
fn artwork_live_gallery_reports_duration_and_distinct_frames() {
    use crate::preferences::pages::previews::sample_preview;
    use crate::toolkit::id::{NodeId, Surface};
    let drawn = DrawnValues::DEFAULT;
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "test",
        LayoutId::Tall,
        &drawn,
        None,
        5,
        Some(LayoutOptions::default()),
    );
    let picture = node.preview.unwrap();
    let first = picture
        .artwork(&drawn, false, false, 160.0, 100.0, Playback::At(0))
        .unwrap();
    assert!(first.duration_ms > 0);
    assert!(first.frame_ms > 0);
    let settled = picture
        .artwork(&drawn, false, false, 160.0, 100.0, Playback::Still)
        .unwrap();
    assert_ne!(first.svg(), settled.svg());
}

#[test]
fn artwork_diagram_preserves_custom_geometry_in_visible_pixels() {
    use crate::toolkit::component::{NodeKind, TreeNode};
    use crate::toolkit::factory::{Position, ResolvedNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::Rect;
    use std::rc::Rc;
    let mut geometry = RowDiagram::SwapOnDrag.geometry();
    geometry.frame_radius += 4.0;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("diagram"),
        NodeKind::Diagram,
    )
    .with_diagram(geometry.clone());
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let context = PictureContext {
        dark: false,
        high_contrast: false,
        size: (72.0, 48.0),
        playback: Playback::Still,
    };
    let custom = resolved
        .picture_artwork(context)
        .expect("custom geometry remains visible")
        .raster(144, 96)
        .unwrap();
    geometry.frame_radius += 6.0;
    let mut changed = resolved;
    changed.diagram = Some(geometry);
    let changed = changed
        .picture_artwork(context)
        .unwrap()
        .raster(144, 96)
        .unwrap();
    assert!(
        custom.rgba != changed.rgba,
        "geometry changes the visible diagram"
    );
}

#[test]
fn owned_picture_source_preserves_neutral_pixels_across_thread_boundary() {
    use crate::toolkit::component::{NodeKind, TreeNode};
    use crate::toolkit::factory::{Position, ResolvedNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::Rect;
    use std::rc::Rc;
    fn send_sync<T: Send + Sync>() {}
    send_sync::<PictureSource>();
    let mut geometry = RowDiagram::SwapOnDrag.geometry();
    geometry.frame_radius += 4.0;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("diagram"),
        NodeKind::Diagram,
    )
    .with_diagram(geometry);
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let context = PictureContext {
        dark: false,
        high_contrast: false,
        size: (72.0, 48.0),
        playback: Playback::Still,
    };
    let expected = node
        .picture_artwork(context)
        .unwrap()
        .raster(144, 96)
        .unwrap();
    let source = PictureSource::of(&node);
    let actual =
        std::thread::spawn(move || source.artwork(context).unwrap().raster(144, 96).unwrap())
            .join()
            .unwrap();
    assert!(actual.rgba == expected.rgba);
}

#[test]
fn artwork_spacing_respects_custom_screen_dimensions() {
    use crate::preferences::pages::previews::picture_plan_settled;
    use crate::toolkit::component::{PreviewFrame, PreviewSpacing};
    let mut drawn = DrawnValues::DEFAULT;
    drawn.screen.radius += 13.0;
    let frame = PreviewFrame {
        layout: None,
        aspect: 0.6,
        cap_width: Some(420.0),
        spacing: Some(PreviewSpacing::default()),
        layout_spacing: None,
        windows: None,
        options: None,
    };
    let expected = picture_plan_settled(&frame, &drawn, 420.0, 252.0)
        .unwrap()
        .artwork(crate::preview::preview_palette(&drawn, false));
    let actual = frame
        .artwork(&drawn, false, false, 420.0, 252.0, Playback::Still)
        .unwrap();
    assert!(actual.raster(420, 252) == expected.raster(420, 252));
}

#[test]
fn font_fallback_is_independent_of_face_registration_order() {
    use std::sync::Arc;
    use usvg::fontdb::{
        Database, FaceInfo, Family, ID, Language, Query, Source, Stretch, Style, Weight,
    };

    fn selected(names: &[&str]) -> String {
        let mut db = Database::new();
        for name in names {
            db.push_face_info(FaceInfo {
                id: ID::dummy(),
                source: Source::Binary(Arc::new(Vec::<u8>::new())),
                index: 0,
                families: vec![((*name).to_owned(), Language::English_UnitedStates)],
                post_script_name: (*name).to_owned(),
                style: Style::Normal,
                weight: Weight::NORMAL,
                stretch: Stretch::Normal,
                monospaced: false,
            });
        }
        super::configure_font_fallbacks(&mut db);
        let id = db
            .query(&Query {
                families: &[Family::SansSerif],
                ..Default::default()
            })
            .unwrap();
        db.face(id).unwrap().families[0].0.clone()
    }

    assert_eq!(
        selected(&["Zulu", "Noto Sans", "DejaVu Sans"]),
        "DejaVu Sans"
    );
    assert_eq!(
        selected(&["DejaVu Sans", "Noto Sans", "Zulu"]),
        "DejaVu Sans"
    );
    assert_eq!(selected(&["Zulu", "Alpha"]), selected(&["Alpha", "Zulu"]));
}
#[test]
fn artwork_raster_paints_text_in_document_order() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50"><text x="10" y="38" font-family="sans-serif" font-size="40" fill="#000000">MMMM</text><rect x="50" y="0" width="50" height="50" fill="#ff0000"/></svg>"##;
    let frame = Frame::still(svg.into()).paint(100, 50).unwrap();
    let pixels = frame.pixels.rgba.as_chunks::<4>().0;
    assert!((0..50).any(|y| (0..50).any(|x| pixels[y * 100 + x][3] > 0)));
    assert!((0..50).all(|y| (50..100).all(|x| pixels[y * 100 + x] == [255, 0, 0, 255])));
}

#[test]
fn artwork_symbol_disabled_tray_retains_the_full_approved_mark() {
    use crate::tray::{ICON_SIZES, TrayIcon, icon_rgba};
    for state in [TrayIcon::Enabled, TrayIcon::Disabled] {
        for (size, pixels) in ICON_SIZES.into_iter().zip(icon_rgba(state)) {
            let variant = if state == TrayIcon::Enabled {
                "compact"
            } else {
                "disabled"
            };
            let approved = Frame::still(
                approved_pixels::approved(&format!("light/brand/{variant}-{size}")).into(),
            )
            .raster(size, size)
            .unwrap();
            assert!(approved.rgba == pixels, "wrong {state:?} mark at {size}px");
        }
    }
}

#[test]
fn artwork_surface_topology_uses_the_reported_connectors() {
    use crate::toolkit::component::{MonitorRect, MonitorTopology};
    let monitors = ["DP-2", "DP-0"]
        .into_iter()
        .enumerate()
        .map(|(i, id)| MonitorRect {
            id: i as u32,
            name: id.into(),
            connector: Some(id.into()),
            x: 1920 * i as i32,
            y: 0,
            width: 1920,
            height: 1080,
            active: i == 1,
            focused: i == 1,
        })
        .collect();
    let topology = MonitorTopology { monitors };
    let frame = topology
        .artwork(&DrawnValues::DEFAULT.light.preview, 320., 90.)
        .unwrap();
    let labels = frame.labels();
    assert_eq!(
        labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["DP-2", "DP-0"]
    );
    assert!(labels[0].center.0 < labels[1].center.0);
}

#[test]
fn artwork_surface_custom_portrait_preserves_real_labels_and_empty_workspaces() {
    use crate::toolkit::component::{Miniature, MiniaturePiece};
    let mut miniature = Miniature {
        layout: LayoutId::Grid,
        tiled: vec![],
        floating: vec![],
        hidden: 0,
        picture_aspect: Some(1.5),
    };
    let frame = |m: &Miniature| m.artwork(&DrawnValues::DEFAULT, false, 100., 150.).unwrap();
    assert!(frame(&miniature).labels().is_empty());
    miniature.tiled.push(MiniaturePiece {
        window: None,
        letter: "A&B".into(),
        rect: PreviewRect {
            x: 4.,
            y: 3.,
            width: 72.,
            height: 58.,
        },
        main: true,
    });
    miniature.floating.push(MiniaturePiece {
        window: None,
        letter: "F".into(),
        rect: PreviewRect {
            x: 70.,
            y: 40.,
            width: 60.,
            height: 38.,
        },
        main: false,
    });
    miniature.hidden = 2;
    let picture = frame(&miniature);
    let labels = picture.labels();
    assert_eq!(
        labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["A&B", "F", "+2"]
    );
    assert!(labels[0].center.0 < labels[1].center.0);
    assert!(labels[0].center.1 < labels[1].center.1);
}

#[test]
fn artwork_symbol_brand_mark_uses_requested_optical_size() {
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram)
        .with_symbol(Symbol::BrandMark);
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        DrawnValues::DEFAULT.into(),
    );
    for size in [16, 24, 64] {
        let actual = resolved
            .artwork(ArtworkContext {
                design: crate::Design::Gnome,
                dark: false,
                high_contrast: false,
                rtl: false,
                foreground: PreviewColor(0, 0, 0),
                size: (size as f64, size as f64),
                playback: Playback::Still,
            })
            .unwrap();
        let expected = Artwork::Brand { size, active: true }
            .frame(false, None, None, Playback::Still)
            .unwrap();
        assert_eq!(
            actual.raster(size, size).unwrap(),
            expected.raster(size, size).unwrap()
        );
    }
}
#[test]
fn artwork_symbol_profile_and_direction_are_resolved_before_paint() {
    use crate::{
        Design,
        toolkit::{
            component::{NodeKind, TreeNode},
            factory::{Position, ResolvedNode},
            id::{NodeId, Surface},
            layout::Rect,
        },
    };
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let render = |symbol, design, rtl| {
        let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram)
            .with_symbol(symbol)
            .with_decorative(true);
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 16,
                height: 16,
            }),
            &localizer,
            DrawnValues::DEFAULT.into(),
        );
        assert!(resolved.decorative);
        resolved
            .artwork(ArtworkContext {
                design,
                dark: false,
                high_contrast: false,
                rtl,
                foreground: PreviewColor(130, 0, 201),
                size: (16., 16.),
                playback: Playback::Still,
            })
            .unwrap()
            .raster(if symbol == Symbol::Grip { 12 } else { 16 }, 16)
            .unwrap()
    };
    assert_ne!(
        render(Symbol::Grip, Design::Xfce, false),
        render(Symbol::Grip, Design::Kde, false)
    );
    assert_ne!(
        render(Symbol::Disclosure, Design::Windows, false),
        render(Symbol::Disclosure, Design::Windows, true)
    );
    assert_eq!(
        render(Symbol::Level(Level::Info), Design::Gnome, false),
        render(Symbol::Level(Level::Info), Design::Gnome, true)
    );
}

#[test]
fn artwork_palette_only_the_fill_stretches_with_the_pane() {
    let drawn = &DrawnValues::DEFAULT;
    let scene =
        super::super::build_scene_with(LayoutId::Tall, &LayoutOptions::default(), 2).unwrap();
    let mut plan = super::super::scene_plan_settled(&scene, drawn, 160., 100.).unwrap();
    plan.canvas = None;
    plan.windows.remove(0);
    plan.fit.scale = 1.;
    for (width, height) in [(40u32, 160u32), (100, 100), (160, 40)] {
        plan.scene_size = (f64::from(width), f64::from(height));
        plan.windows[0].body.rect = PreviewRect {
            x: 0.,
            y: 0.,
            width: plan.scene_size.0,
            height: plan.scene_size.1,
        };
        let image = plan
            .artwork(&drawn.light.preview)
            .raster(width * 4, height * 4)
            .unwrap();
        let pixel = |x: usize, y: usize| image.rgba.as_chunks::<4>().0[y * image.width + x];
        let radius = (f64::from(width) * 0.07).min(16.);
        let corner = (radius * 0.6) as usize;
        assert!(
            pixel(corner, corner)[3] < 40,
            "clipped corner {width}x{height}"
        );
        for offset in [1, 3, 5] {
            let horizontal = (0..64).find(|&x| pixel(x, offset)[3] > 127).unwrap();
            let vertical = (0..64).find(|&y| pixel(offset, y)[3] > 127).unwrap();
            assert!(
                horizontal.abs_diff(vertical) <= 1,
                "{width}x{height} {horizontal}/{vertical}"
            );
        }
        for across in [true, false] {
            let edge = |i| {
                if across {
                    pixel(i, image.height / 2)
                } else {
                    pixel(image.width / 2, i)
                }
            };
            let bands = (0..14).filter(|&i| edge(i)[0] < 165).count();
            assert!(
                (2..=3).contains(&bands),
                "{width}x{height} rim width {bands}"
            );
        }
    }
}

#[test]
fn artwork_surface_every_approved_variant_survives_sampling() {
    for &(key, source) in FILES {
        for playback in [Playback::Still, Playback::At(173)] {
            let sample =
                motion::sample(source, playback).unwrap_or_else(|| panic!("{key} {playback:?}"));
            let raster = Frame::still(sample)
                .raster(64, 40)
                .unwrap_or_else(|| panic!("{key} {playback:?}"));
            assert!(
                raster.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
                "{key} {playback:?}"
            );
        }
    }
}

#[test]
fn artwork_surface_gallery_uses_a_landscape_for_live_counts() {
    use crate::preferences::PreferencesModel;
    use crate::view_model::pages::layouts::LayoutsGallery;
    use tessera_i18n::Localizer;
    let locale = Localizer::with_locale("en");
    let gallery = LayoutsGallery::new(&PreferencesModel::new(&locale), &locale);
    let frame = Frame::still(
        gallery
            .render_preview_for(LayoutId::Tall, 3, super::super::PreviewColorScheme::Light)
            .into(),
    );
    let pixels = frame.raster(160, 100).unwrap();
    let at = |x, y| pixels.rgba.as_chunks::<4>().0[y * 160usize + x];
    assert_ne!(at(30usize, 32usize), at(30usize, 72usize));
}

#[test]
fn artwork_symbol_status_pixels_keep_their_hue_and_shape() {
    for dark in [false, true] {
        let pixel = |id, ink| {
            Artwork::Icon(id)
                .frame(dark, None, Some(ink), Playback::Still)
                .unwrap()
                .raster(16, 16)
                .unwrap()
        };
        for id in [
            "error",
            "fail",
            "block",
            "warn",
            "warning",
            "ok",
            "information",
        ] {
            let image = pixel(id, PreviewColor(0, 0, 0));
            assert_eq!(image, pixel(id, PreviewColor(255, 255, 255)), "{id}");
            let colored = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| {
                    let [r, g, b, a] = [p[0], p[1], p[2], p[3]];
                    a > 180
                        && match id {
                            "information" => b > g && g > r,
                            "ok" => g > r && g > b,
                            "warn" | "warning" => r > g && g.saturating_sub(b) > 25,
                            _ => r > g && g.abs_diff(b) < 20,
                        }
                })
                .count();
            assert!(colored > 12, "{id} dark={dark} colored={colored}");
        }
        let info = pixel("information", PreviewColor(0, 0, 0));
        let about = pixel("about", PreviewColor(0, 0, 0));
        let at = 4 * (8 * 16 + 4);
        assert_eq!(info.rgba[at + 3], 255);
        assert_eq!(about.rgba[at + 3], 0);
        let grip = |name| {
            Artwork::Icon(name)
                .frame(dark, None, None, Playback::Still)
                .unwrap()
                .raster(12, 16)
                .unwrap()
        };
        let narrow = grip("grip-narrow");
        let standard = grip("grip");
        // The dedicated grip keeps the top row at full height in a 12 px slot.
        assert!(narrow.rgba.as_chunks::<4>().0[3 * 12 + 3][3] > 200);
        assert!(standard.rgba.as_chunks::<4>().0[3 * 12 + 3][3] < 100);
    }
}

#[test]
fn artwork_scene_all_layouts_and_scales_have_visible_settled_pixels() {
    for layout in LayoutId::ALL {
        for width in WIDTHS {
            for dark in [false, true] {
                let image = Artwork::Layout(layout, width)
                    .frame(dark, None, None, Playback::Still)
                    .unwrap()
                    .raster(width, width * 5 / 8)
                    .unwrap();
                assert!(
                    image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 180),
                    "{layout:?} {width}"
                );
            }
        }
    }
}

#[test]
fn artwork_motion_reduced_replay_replacement_and_still_notice() {
    let image = |art: Artwork, playback| {
        art.frame(false, None, None, playback)
            .unwrap()
            .raster(160, 100)
            .unwrap()
    };
    let layout = Artwork::Layout(LayoutId::Tall, 160);
    let still = image(layout, Playback::Still);
    assert_eq!(image(layout, Playback::at(50, true, false)), still);
    let moving = image(layout, Playback::at(140, true, true));
    assert_ne!(moving, still);
    assert_ne!(moving, image(layout, Playback::At(0)));
    assert_eq!(image(layout, Playback::At(5000)), still);
    let notice = Artwork::Diagram(Diagram::SwapNotice);
    assert_eq!(
        image(notice, Playback::At(0)),
        image(notice, Playback::Still)
    );
    assert_ne!(image(notice, Playback::Still), still);
    let before =
        super::super::arrangement_frames(LayoutId::Tall, 4, &LayoutOptions::default()).unwrap();
    let after =
        super::super::arrangement_frames(LayoutId::Grid, 4, &LayoutOptions::default()).unwrap();
    let sample = |ms| swap_frames(&before, &after, (160., 100.), Playback::At(ms)).unwrap();
    assert_ne!(sample(600).0, before);
    assert_eq!(sample(1100).0, before);
    assert_eq!(sample(600), sample(3050));
    assert_eq!(sample(4900), (before, after));
}

#[test]
fn artwork_surface_diagrams_marks_and_live_panes_keep_their_roles() {
    for dark in [false, true] {
        for size in [14, 16, 18, 24, 32] {
            let mark = |active| {
                Artwork::Brand { size, active }
                    .frame(dark, None, None, Playback::Still)
                    .unwrap()
                    .raster(size, size)
                    .unwrap()
            };
            assert_ne!(mark(true), mark(false));
        }
        for diagram in [
            Diagram::Welcome,
            Diagram::Pro,
            Diagram::ProApp,
            Diagram::Spacing,
            Diagram::SpacingSmall,
            Diagram::SpacingPanel,
            Diagram::SpacingPanelSmall,
            Diagram::Warp,
            Diagram::Focus,
            Diagram::Swap,
            Diagram::Resize,
        ] {
            let img = Artwork::Diagram(diagram)
                .frame(dark, None, None, Playback::Still)
                .unwrap()
                .raster(144, 96)
                .unwrap();
            assert!(img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 180));
        }
        let palette = *super::super::preview_palette(&DrawnValues::DEFAULT, dark);
        let scene =
            super::super::build_scene_with(LayoutId::Tall, &LayoutOptions::default(), 3).unwrap();
        let plan =
            super::super::scene_plan_settled(&scene, &DrawnValues::DEFAULT, 160., 100.).unwrap();
        let image = plan.artwork(&palette).raster(160, 100).unwrap();
        assert_ne!(
            image.rgba[4 * (160 * 25 + 18)..][..4],
            image.rgba[4 * (160 * 70 + 18)..][..4]
        );
    }
}
