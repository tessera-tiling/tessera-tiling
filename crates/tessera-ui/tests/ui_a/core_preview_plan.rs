// SPDX-License-Identifier: GPL-3.0-or-later
//! What the core declares for the pictures of a layout, so a library only paints: the clock of
//! the animation, the opacity of the canvas, the size of the scene, the kind of a miniature
//! cell, the chrome of the screen around the spacing, the dots of a title bar and the
//! thumbnails of the notice card and of the tray menu.

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preferences::Margins;
use tessera_ui::preferences::pages::previews::{
    picture_plan, picture_plan_settled, sample_preview,
};
use tessera_ui::preview::tiles::{card_thumbnail_plan, hud_thumbnail_plan, menu_thumbnail_plan};
use tessera_ui::preview::{
    CellKind, LayoutSpacing, PaletteRole, PictureClock, PreviewRect, build_scene, extent,
    miniature_cells, scene_plan, scene_plan_settled, screen_frame_height, spacing_plan,
    thumb_percent, thumbnail_plan,
};
use tessera_ui::toolkit::component::{Miniature, MiniaturePiece, PreviewFrame, PreviewSpacing};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};

const DRAWN: DrawnValues = DrawnValues::DEFAULT;

fn area_size() -> (f64, f64) {
    let area = DRAWN.preview.area;
    (f64::from(area.width()), f64::from(area.height()))
}

#[test]
fn preview_native_thresholds_apply_to_the_picture_not_the_view() {
    use tessera_ui::preview::{
        effective_preview_cap, fluid_preview_size, preview_width_changed, scaled_title_line,
    };
    let mut preview = PreviewFrame {
        layout: Some(LayoutId::Tall),
        aspect: 0.625,
        cap_width: None,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    assert_eq!(fluid_preview_size(&preview, 0.99), None);
    assert_eq!(fluid_preview_size(&preview, 1.0), Some((1.0, 1.0)));
    preview.cap_width = Some(50.0);
    assert_eq!(fluid_preview_size(&preview, 120.0), None);
    assert_eq!(effective_preview_cap(&preview, true), Some(50.0));
    assert!(!preview_width_changed(30.0, 30.49));
    assert!(preview_width_changed(30.0, 30.5));
    assert_eq!(scaled_title_line(1.5, 0.5), 1.0);
    assert_eq!(
        PictureClock {
            loop_ms: 50,
            settled_ms: 20,
            frame_ms: 0
        }
        .frame_interval()
        .as_millis(),
        1
    );
}

#[test]
fn miniature_keeps_tiled_pieces_before_the_dashed_overlay() {
    use tessera_ui::preview::{
        TileDashing, hud_miniature_badge, hud_tile_letter_size, miniature_paint_order,
    };
    let piece = |letter: &str| MiniaturePiece {
        window: None,
        rect: PreviewRect {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 30.0,
        },
        letter: letter.to_owned(),
        main: false,
    };
    let mini = Miniature {
        layout: LayoutId::Floating,
        tiled: vec![piece("T")],
        floating: vec![piece("F")],
        hidden: 2,
        picture_aspect: None,
    };
    let order = |dashing| {
        miniature_paint_order(&mini, dashing)
            .map(|(piece, dashed)| (piece.letter.as_str(), dashed))
            .collect::<Vec<_>>()
    };
    assert_eq!(order(TileDashing::Explicit), [("T", false), ("F", true)]);
    assert_eq!(order(TileDashing::Layout), [("T", true), ("F", true)]);
    let badge = hud_miniature_badge(mini.hidden, 40.0, 30.0).unwrap();
    assert_eq!(
        (badge.text.as_str(), badge.x, badge.y, badge.text_size),
        ("+2", 36.0, 26.0, 10.0)
    );
    assert!(hud_miniature_badge(0, 40.0, 30.0).is_none());
    assert_eq!(hud_tile_letter_size(80.0, 30.0), 15.0);
    assert_eq!(hud_tile_letter_size(90.0, 40.0), 18.0);
    assert_eq!(hud_tile_letter_size(12.0, 40.0), 8.0);
}

fn close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-9, "{left} != {right}");
}

#[test]
fn a_layout_preview_declares_its_clock_and_the_frame_it_shows_without_animation() {
    let (width, height) = area_size();
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let plan = scene_plan(&scene, &DRAWN, width, height, 0).expect("a plan");
    let clock = plan.clock.expect("a layout picture has a clock");
    assert_eq!(
        clock,
        PictureClock {
            loop_ms: scene.loop_ms(),
            settled_ms: scene.settled_ms(),
            frame_ms: clock.frame_ms,
        }
    );
    assert!(clock.frame_ms > 0, "an animated picture ticks");
    assert!(clock.animates(false));
    assert!(!clock.animates(true), "reduced motion stops the clock");
    assert!(
        !PictureClock {
            loop_ms: 0,
            settled_ms: 0,
            frame_ms: clock.frame_ms,
        }
        .animates(false)
    );
    assert_eq!(clock.time_ms(false, 777), 777);
    assert_eq!(clock.time_ms(true, 777), scene.settled_ms());
    // The time since the picture started wraps at the end of the loop.
    assert_eq!(clock.time_ms(false, u64::from(clock.loop_ms) + 5), 5);

    // The settled plan is the picture after every window has arrived; at time 0 one has.
    let settled = scene_plan_settled(&scene, &DRAWN, width, height).expect("a plan");
    assert_eq!(
        settled,
        scene_plan(&scene, &DRAWN, width, height, scene.settled_ms()).expect("a plan")
    );
    assert_eq!(settled.windows.len(), scene.windows.len());
    assert!(plan.windows.len() < settled.windows.len());

    // A node reaches the same plans, and a spacing or a thumbnail never moves.
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "k",
        LayoutId::Tall,
        &DRAWN,
        None,
        4,
        None,
    );
    let frame = node.preview.expect("a frame");
    assert_eq!(
        picture_plan(&frame, &DRAWN, width, height, 0)
            .expect("a plan")
            .clock,
        Some(clock)
    );
    assert_eq!(
        picture_plan_settled(&frame, &DRAWN, width, height),
        Some(settled)
    );
    let flush = PreviewSpacing::default();
    assert_eq!(
        spacing_plan(&flush, &DRAWN, width, height)
            .expect("a plan")
            .clock,
        None
    );
    assert_eq!(
        thumbnail_plan(&[], 0, &DRAWN, width, height, None)
            .expect("a plan")
            .clock,
        None
    );
}

#[test]
fn the_preview_canvas_carries_the_opacity_the_core_declares() {
    let (width, height) = area_size();
    let mut drawn = DRAWN;
    drawn.picture.canvas_ink = 0.31;
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let plan = scene_plan_settled(&scene, &drawn, width, height).expect("a plan");
    assert_eq!(plan.canvas.expect("a canvas").opacity, 0.31);
    let thumbnail = thumbnail_plan(&[], 0, &drawn, width, height, None).expect("a plan");
    assert_eq!(thumbnail.canvas.expect("a canvas").opacity, 0.31);
}

#[test]
fn every_preview_plan_names_the_size_of_its_scene() {
    let mut drawn = DRAWN;
    drawn.preview.area = Rect::new(0, 0, 200, 120).expect("a rectangle");
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let layout = scene_plan_settled(&scene, &drawn, 100.0, 60.0).expect("a plan");
    assert_eq!(layout.scene_size, (200.0, 120.0));
    let thumbnail = thumbnail_plan(&[], 0, &drawn, 100.0, 60.0, None).expect("a plan");
    assert_eq!(thumbnail.scene_size, (200.0, 120.0));
    let (width, height) = area_size();
    let spacing = spacing_plan(&PreviewSpacing::default(), &DRAWN, width, height).expect("a plan");
    assert_eq!(spacing.scene_size, (width, height));
}

#[test]
fn portrait_thumbnail_fills_its_frame() {
    let plan = thumbnail_plan(&[], 0, &DRAWN, 100.0, 140.0, None).expect("a plan");
    let canvas = plan.canvas.expect("a canvas").shape.rect;
    close(canvas.width * plan.fit.scale, 100.0);
    close(canvas.height * plan.fit.scale, 140.0);
    close(plan.fit.left, 0.0);
    close(plan.fit.top, 0.0);
}

#[test]
fn the_preview_miniature_declares_the_kind_of_each_cell() {
    let piece = |letter: &str, main: bool, x: f64| MiniaturePiece {
        window: None,
        rect: PreviewRect {
            x,
            y: 2.0,
            width: 30.0,
            height: 20.0,
        },
        letter: letter.to_owned(),
        main,
    };
    let miniature = Miniature {
        layout: LayoutId::Tall,
        tiled: vec![piece("A", true, 1.0), piece("B", false, 40.0)],
        // `main` has no meaning for a floating piece: it floats whatever it says.
        floating: vec![piece("C", true, 80.0)],
        hidden: 0,
        picture_aspect: None,
    };
    let cells = miniature_cells(&miniature);
    let kinds: Vec<CellKind> = cells.iter().map(|cell| cell.kind).collect();
    assert_eq!(kinds, [CellKind::Main, CellKind::Tiled, CellKind::Floating]);
    let letters: Vec<&str> = cells.iter().map(|cell| cell.letter.as_str()).collect();
    assert_eq!(letters, ["A", "B", "C"]);
    assert_eq!(cells[1].rect, miniature.tiled[1].rect);
}

fn frame_of(spacing: &PreviewSpacing) -> (f64, f64) {
    let width = DRAWN.screen.width;
    let height = screen_frame_height(width, spacing.menu_bar, &DRAWN);
    (f64::from(width), f64::from(height))
}

#[test]
fn the_spacing_preview_declares_the_chrome_of_the_screen() {
    let screen = DRAWN.screen;
    let barred = PreviewSpacing {
        menu_bar: true,
        ..PreviewSpacing::default()
    };
    let (width, height) = frame_of(&barred);
    let plan = spacing_plan(&barred, &DRAWN, width, height).expect("a plan");
    let chrome = plan.screen.expect("the spacing picture has a screen");

    // The ring is a stroke that lies half inside the frame.
    let half = screen.ring_stroke / 2.0;
    close(chrome.frame.rect.x, half);
    close(chrome.frame.rect.y, half);
    close(chrome.frame.rect.width, width - screen.ring_stroke);
    close(chrome.frame.rect.height, height - screen.ring_stroke);
    close(chrome.frame.radius, screen.radius);
    close(chrome.ring_width, screen.ring_stroke);
    close(chrome.ring_opacity, screen.ring_ink);
    close(chrome.gradient.start_opacity, screen.gradient_start);
    close(chrome.gradient.end_opacity, screen.gradient_end);
    assert_eq!(chrome.gradient.end, PaletteRole::AccentFill);

    let strip = chrome.strip.expect("the menu bar keeps its strip");
    close(strip.shape.rect.x, screen.padding);
    close(strip.shape.rect.y, screen.padding);
    close(strip.shape.rect.width, width - 2.0 * screen.padding);
    close(strip.shape.rect.height, screen.bar);
    close(strip.shape.radius, screen.bar_radius);
    close(strip.opacity, screen.bar_ink);

    let bare = PreviewSpacing::default();
    let (width, height) = frame_of(&bare);
    let plan = spacing_plan(&bare, &DRAWN, width, height).expect("a plan");
    assert_eq!(plan.screen.expect("a screen").strip, None);

    // A picture of a layout is no screen.
    let (width, height) = area_size();
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let layout = scene_plan_settled(&scene, &DRAWN, width, height).expect("a plan");
    assert_eq!(layout.screen, None);
}

#[test]
fn the_spacing_preview_puts_the_tall_main_pane_left_and_stacks_the_rest_right() {
    let spacing = PreviewSpacing::default();
    let (width, height) = frame_of(&spacing);
    let plan = spacing_plan(&spacing, &DRAWN, width, height).expect("a plan");
    let rects: Vec<_> = plan.windows.iter().map(|window| window.body.rect).collect();
    assert_eq!(rects.len(), 3);
    assert!(
        rects[0].x < rects[1].x,
        "the main pane is left of the stack"
    );
    close(rects[1].x, rects[2].x);
    assert!(rects[1].y < rects[2].y, "the stack runs top to bottom");
    assert!(
        rects[0].height > rects[1].height,
        "the main pane is the tall one"
    );
}

#[test]
fn a_preview_window_with_room_declares_the_line_of_its_title_bar_and_no_dots() {
    let (width, height) = area_size();
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let plan = scene_plan_settled(&scene, &DRAWN, width, height).expect("a plan");
    for (window, role) in plan.windows.iter().zip([
        PaletteRole::AccentDots,
        PaletteRole::WindowDots,
        PaletteRole::WindowDots,
    ]) {
        let line = window
            .title_line
            .expect("a window of the big look has room");
        assert_eq!(line.role, role);
        close(
            line.opacity,
            window.opacity * DRAWN.preview.title_bar.line_opacity,
        );
    }

    // No room, no line.
    let mut cramped = DRAWN;
    cramped.picture.title_min_width = 1.0e6;
    let plan = scene_plan_settled(&scene, &cramped, width, height).expect("a plan");
    assert!(
        plan.windows
            .iter()
            .all(|window| window.title_line.is_none())
    );
}

fn miniature_of(pieces: [(f64, f64, bool); 3]) -> Miniature {
    let piece = |(x, width, main): (f64, f64, bool), letter: &str| MiniaturePiece {
        window: None,
        rect: PreviewRect {
            x,
            y: 0.0,
            width,
            height: 100.0,
        },
        letter: letter.to_owned(),
        main,
    };
    Miniature {
        layout: LayoutId::Tall,
        tiled: vec![piece(pieces[0], "A"), piece(pieces[1], "B")],
        floating: vec![piece(pieces[2], "C")],
        hidden: 0,
        picture_aspect: None,
    }
}

#[test]
fn the_notice_card_preview_declares_its_thumbnail() {
    let mut drawn = DRAWN;
    drawn.hud.tile_border_width = 2.0;
    drawn.hud.tile_radius = 5;
    drawn.hud.thumbnail_radius = 7;
    let card = drawn.hud;
    // The first tile covers the whole canvas, the second its right half, the third floats.
    let miniature = miniature_of([(0.0, 160.0, true), (80.0, 80.0, false), (0.0, 80.0, false)]);
    let plan = hud_thumbnail_plan(&miniature, &drawn).expect("a plan");

    let size = (
        f64::from(card.thumbnail_width),
        f64::from(card.thumbnail_height()),
    );
    assert_eq!(plan.size, size);
    assert_eq!(
        plan.backdrop.rect,
        PreviewRect {
            x: 0.0,
            y: 0.0,
            width: size.0,
            height: size.1
        }
    );
    close(plan.backdrop.radius, 7.0);
    assert_eq!(plan.backdrop_fill, card.thumbnail_background);
    assert_eq!(plan.tiles.len(), 3);

    // The tile stands 2 px in from the edge and its border lies inside it: 3 px in.
    let first = plan.tiles[0];
    close(first.shape.rect.x, 3.0);
    close(first.shape.rect.y, 3.0);
    close(first.shape.rect.width, size.0 - 6.0);
    close(first.shape.rect.height, size.1 - 6.0);
    close(first.shape.radius, 5.0);
    close(first.stroke_width, 2.0);
    assert_eq!(
        (first.fill, first.stroke, first.dash),
        (card.main_tile, card.tile_border, None)
    );

    // The right half starts half way over the room the borders leave and ends 2 px from the
    // edge.
    let second = plan.tiles[1];
    close(second.shape.rect.x, 1.0 + (size.0 - 2.0) / 2.0 + 1.0);
    close(second.shape.rect.width, (size.0 - 2.0) / 2.0 - 3.0);
    assert_eq!((second.fill, second.dash), (card.tile_fill, None));

    let floating = plan.tiles[2];
    let dash = card.floating_tile_dash;
    assert_eq!(floating.dash, Some((f64::from(dash.0), f64::from(dash.1))));
    assert_eq!(floating.fill, card.tile_fill);

    let none = Miniature {
        tiled: Vec::new(),
        floating: Vec::new(),
        ..miniature
    };
    assert_eq!(hud_thumbnail_plan(&none, &drawn), None);
}

#[test]
fn the_card_thumbnail_of_an_area_without_windows_still_draws_its_backdrop() {
    let empty = Miniature {
        layout: LayoutId::Tall,
        tiled: Vec::new(),
        floating: Vec::new(),
        hidden: 0,
        picture_aspect: None,
    };
    let plan = card_thumbnail_plan(&empty, &DRAWN);
    assert_eq!(
        plan.size,
        (
            f64::from(DRAWN.hud.thumbnail_width),
            f64::from(DRAWN.hud.thumbnail_height())
        ),
        "the box keeps the size drawn.hud gives it"
    );
    assert!(plan.tiles.is_empty());
    assert_eq!(
        hud_thumbnail_plan(&empty, &DRAWN),
        None,
        "the notice shows none"
    );
}

#[test]
fn the_tray_menu_preview_declares_its_thumbnail_and_where_the_badge_sits() {
    let mut drawn = DRAWN;
    drawn.menu.tile_border_width = 2.0;
    drawn.menu.tile_radius = 4.0;
    drawn.menu.thumbnail_radius = 6.0;
    let menu = drawn.menu;

    let plan = menu_thumbnail_plan(LayoutId::Tall, &drawn).expect("a plan");
    assert_eq!(plan.size, (menu.thumbnail_width, menu.thumbnail_height()));
    assert_eq!(
        plan.backdrop.rect,
        PreviewRect {
            x: 0.0,
            y: 0.0,
            width: menu.thumbnail_width,
            height: menu.thumbnail_height()
        }
    );
    close(plan.backdrop.radius, 6.0);
    assert_eq!(plan.backdrop_color, menu.backdrop);
    close(plan.backdrop_opacity, menu.backdrop_alpha);
    close(plan.stroke_width, 2.0);
    assert_eq!(plan.tiles.len(), 3);
    assert!(plan.tiles[0].main && !plan.tiles[1].main);
    assert_eq!(plan.badge, None);
    // The tile lies in its share of the image, at least 2 px from the edge, and is inset by
    // half the border.
    let (width, height) = (menu.thumbnail_width, menu.thumbnail_height());
    let (_, first) = tessera_ui::preview::tiles::menu_tiles_for(LayoutId::Tall)
        .expect("tiles")
        .0
        .into_iter()
        .map(|(rect, main)| (main, rect))
        .next()
        .expect("a tile");
    let (area_width, area_height) = area_size();
    let top = (first.y / area_height * height).max(2.0);
    let bottom = ((first.y + first.height) / area_height * height).min(height - 2.0);
    close(
        plan.tiles[0].shape.rect.x,
        (first.x / area_width * width).max(2.0) + 1.0,
    );
    close(plan.tiles[0].shape.rect.height, bottom - top - 2.0);
    close(plan.tiles[0].shape.radius, 4.0);

    // Maximized stacks every window on one frame: one tile, the others a "+N" over it.
    let stacked = menu_thumbnail_plan(LayoutId::Maximized, &drawn).expect("a plan");
    assert_eq!(stacked.tiles.len(), 1);
    let badge = stacked.badge.expect("two windows hide");
    assert_eq!(badge.label, "+2");
    close(badge.text_size, menu.badge_text_size);
    assert_eq!(badge.weight, menu.badge_text_weight);
    let tile = stacked.tiles[0].shape.rect;
    close(badge.center.0, tile.x + tile.width / 2.0);
    close(badge.center.1, tile.y + tile.height / 2.0);
}

#[test]
fn a_preview_frame_declares_its_extent_from_its_cap_and_aspect() {
    let (width, _) = area_size();
    let frame = |cap_width, spacing| PreviewFrame {
        layout: Some(LayoutId::Tall),
        aspect: 0.5,
        cap_width,
        spacing,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    // A layout picture takes the width of its area, the cap only narrows it.
    assert_eq!(extent(&frame(None, None), &DRAWN), (width, width * 0.5));
    assert_eq!(extent(&frame(Some(40.0), None), &DRAWN), (40.0, 20.0));
    assert_eq!(
        extent(&frame(Some(width * 2.0), None), &DRAWN),
        (width, width * 0.5),
        "a cap above the area does not widen it"
    );
    // The picture of the spacing is as wide as its cap, or the screen without one.
    let spacing = Some(PreviewSpacing::default());
    assert_eq!(extent(&frame(Some(90.0), spacing), &DRAWN), (90.0, 45.0));
    let screen = f64::from(DRAWN.screen.width);
    assert_eq!(
        extent(&frame(None, spacing), &DRAWN),
        (screen, screen * 0.5)
    );
}

#[test]
fn the_badge_of_a_picture_declares_the_corner_its_pill_ends_at() {
    let (width, height) = area_size();
    let cells = [];
    let plan = thumbnail_plan(&cells, 2, &DRAWN, width * 2.0, height * 2.0, None).expect("a plan");
    let badge = plan.badge.expect("two windows hide");
    close(badge.corner.0, plan.scene_size.0 - badge.right);
    close(badge.corner.1, plan.scene_size.1 - badge.bottom);
}

#[test]
fn the_pill_of_a_badge_is_as_wide_as_its_label_and_padding_and_at_least_as_high() {
    let (width, height) = area_size();
    let cells = [];
    let plan = thumbnail_plan(&cells, 2, &DRAWN, width * 2.0, height * 2.0, None).expect("a plan");
    let badge = plan.badge.expect("two windows hide");
    // "+2" at an average glyph width plus its padding, never narrower than the pill is high.
    let wide = badge.label.chars().count() as f64 * badge.text_size * 0.6 + badge.padding * 2.0;
    close(badge.width(), wide.max(badge.height));
    assert!(badge.width() >= badge.height);
}

#[test]
fn a_layout_preview_spaces_its_windows_at_min_gap_30_over_5_plus_1() {
    let scene = |spacing| {
        build_scene(LayoutId::Maximized, &LayoutOptions::default())
            .expect("a scene")
            .with_spacing(spacing)
    };
    let (width, height) = area_size();
    let edge = Margins {
        top: 10,
        right: 10,
        bottom: 10,
        left: 10,
    };
    let spaced = scene(Some(LayoutSpacing {
        gap: Some(10),
        margins: edge,
    }));
    let rect = spaced.step_rect(0, 0).expect("a window");
    close(rect.x, width * (1.5 * thumb_percent(10) / 100.0));
    close(rect.y, height * (1.5 * thumb_percent(10) / 100.0));
    close(rect.width, width * (1.0 - 3.0 * thumb_percent(10) / 100.0));
    close(
        rect.height,
        height * (1.0 - 3.0 * thumb_percent(10) / 100.0),
    );
    let huge = Margins {
        top: 99,
        right: 99,
        bottom: 99,
        left: 99,
    };
    let capped = scene(Some(LayoutSpacing {
        gap: None,
        margins: huge,
    }));
    let rect = capped.step_rect(0, 0).expect("a window");
    close(rect.x, width * (thumb_percent(99) + 0.3) / 100.0);
    close(
        rect.width,
        width * (1.0 - 2.0 * thumb_percent(99) / 100.0 - 0.006),
    );
    assert_eq!(
        scene(None).step_rect(0, 0),
        build_scene(LayoutId::Maximized, &LayoutOptions::default())
            .expect("a scene")
            .step_rect(0, 0)
    );
    let frame = |layout_spacing| PreviewFrame {
        layout: Some(LayoutId::Maximized),
        aspect: 0.5,
        cap_width: None,
        spacing: None,
        layout_spacing,
        windows: None,
        options: None,
    };
    let plain = picture_plan_settled(&frame(None), &DRAWN, width, height).expect("a plan");
    let wide = LayoutSpacing {
        gap: Some(30),
        margins: edge,
    };
    let moved = picture_plan_settled(&frame(Some(wide)), &DRAWN, width, height).expect("a plan");
    assert_ne!(plain.windows[0].body, moved.windows[0].body);
}
