// SPDX-License-Identifier: GPL-3.0-or-later
//! The previews and diagrams of the Preferences window, declared once: a layout
//! drawing, a Mouse option diagram, the spacing preview. Each is a
//! node with a stable id and a catalog name; the geometry is `DrawnValues`, never the tree.

use std::fmt::Write as _;

use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::diagram::{DiagramFit, RowDiagram, stroke_color};
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::pages::previews::{
    self, layout_preview, row_diagram, spacing_preview,
};
use tessera_ui::preferences::{Margins, PreferencesModel};
use tessera_ui::preview::{
    CellKind, PaletteRole, PictureFit, PicturePlan, PreviewColor, PreviewRect, ThumbnailCell,
    build_scene, scene_plan, spacing_plan, thumbnail_plan,
};
use tessera_ui::toolkit::component::{NodeKind, PreviewSpacing, TextArg, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::LayoutSpec;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, FlatTable, RecordingFactory};

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or_else(String::new, |text| {
        let args: String = text
            .args
            .iter()
            .map(|(name, value)| match value {
                TextArg::Count(count) => format!(" {name}={count}"),
                TextArg::Text(inner) => format!(" {name}=<{}>", inner.id),
                TextArg::Data(data) => format!(" {name}={data:?}"),
                TextArg::Shortcut(data) => format!(" {name}={data:?}"),
                TextArg::Lines(lines) => format!(
                    " {name}=<{}>",
                    lines
                        .iter()
                        .map(|line| line.id.clone())
                        .collect::<Vec<_>>()
                        .join("|")
                ),
            })
            .collect();
        format!(" {}{args}", text.id)
    });
    writeln!(
        out,
        "{}{} {:?} {:?}{text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
    )
    .unwrap();
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn outlined(nodes: &[TreeNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        outline(node, 0, &mut out);
    }
    out
}

fn page_of(nodes: impl IntoIterator<Item = TreeNode>) -> Tree {
    let root = TreeNode::new(content(), NodeKind::Page).with_children(nodes);
    Tree::new(root).expect("the ids are unique and nested")
}

fn mouse_diagrams() -> [(ControlId, RowDiagram); 4] {
    [
        (ControlId::PointerWarp, RowDiagram::PointerFollowsFocus),
        (
            ControlId::FocusFollowsMouse,
            RowDiagram::FocusFollowsPointer,
        ),
        (ControlId::MouseSwapsWindows, RowDiagram::SwapOnDrag),
        (ControlId::MouseResizesWindows, RowDiagram::ResizeOnDrag),
    ]
}

/// Every builder once, in every state the page can show.
fn every_preview() -> Vec<TreeNode> {
    let parent = content();
    let mut nodes = vec![
        layout_preview(
            &parent,
            LayoutId::Tall.key(),
            LayoutId::Tall,
            &DrawnValues::DEFAULT,
        ),
        layout_preview(
            &parent,
            LayoutId::Bsp.key(),
            LayoutId::Bsp,
            &DrawnValues::DEFAULT,
        ),
        spacing_preview(&parent, PreviewSpacing::default(), &DrawnValues::DEFAULT),
    ];
    nodes.extend(
        mouse_diagrams()
            .into_iter()
            .map(|(control, diagram)| row_diagram(&parent, control.id(), diagram)),
    );
    nodes
}

/// The outline of every builder, each in every state the page can show.
#[test]
fn the_previews_golden_covers_every_builder_and_every_state() {
    let parent = content();
    let mut out = String::new();
    let mut section = |title: &str, nodes: &[TreeNode]| {
        writeln!(out, "# {title}").unwrap();
        out.push_str(&outlined(nodes));
    };
    section(
        "layout previews",
        &[
            layout_preview(
                &parent,
                LayoutId::Tall.key(),
                LayoutId::Tall,
                &DrawnValues::DEFAULT,
            ),
            layout_preview(
                &parent,
                LayoutId::Bsp.key(),
                LayoutId::Bsp,
                &DrawnValues::DEFAULT,
            ),
        ],
    );
    let diagrams: Vec<TreeNode> = mouse_diagrams()
        .into_iter()
        .map(|(control, diagram)| row_diagram(&parent, control.id(), diagram))
        .collect();
    section("row diagrams", &diagrams);
    section(
        "spacing preview",
        &[spacing_preview(
            &parent,
            PreviewSpacing::default(),
            &DrawnValues::DEFAULT,
        )],
    );
    insta::assert_snapshot!("previews", out);
}

#[test]
fn a_preview_id_is_the_key_it_was_given_and_does_not_move_with_the_state() {
    let parent = content();
    let tall = layout_preview(
        &parent,
        LayoutId::Tall.key(),
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    );
    let again = layout_preview(
        &parent,
        LayoutId::Tall.key(),
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    );
    let other = layout_preview(
        &parent,
        LayoutId::Wide.key(),
        LayoutId::Wide,
        &DrawnValues::DEFAULT,
    );
    assert_eq!(tall, again);
    assert_eq!(tall.id, parent.keyed("preview", "tall"));
    assert_ne!(tall.id, other.id);

    let diagram = row_diagram(&parent, "mouse.swaps-windows", RowDiagram::SwapOnDrag);
    assert_eq!(diagram.id, parent.keyed("diagram", "mouse.swaps-windows"));
}

#[test]
fn a_diagram_and_a_preview_take_their_kind_and_structure_from_the_kind_alone() {
    let nodes = page_of(every_preview());
    let mut seen = 0;
    for node in nodes.nodes() {
        if matches!(node.kind, NodeKind::Preview | NodeKind::Diagram) {
            seen += 1;
            // The picture of the spacing is narrower than its column and stands in the middle.
            let centered = node.preview.is_some_and(|frame| frame.spacing.is_some());
            assert_eq!(
                node.layout,
                LayoutSpec {
                    centered,
                    ..LayoutSpec::of(node.kind)
                },
                "{} sets its own size or space: the geometry is DrawnValues",
                node.id
            );
        }
    }
    assert!(seen >= 7, "every builder was reached, saw {seen}");
}

/// The picture of the spacing declares the layout in use and the main pane the Layouts page
/// sets: the core reads the session and hands the picture everything it needs to draw it.
#[test]
fn the_spacing_picture_declares_the_layout_in_use_and_the_main_pane_of_the_session() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.selected_layout = LayoutId::Wide;
    model.main_pane_count = 2;
    model.main_pane_ratio_percent = 70;
    let spacing = previews::spacing_of(&model);
    assert_eq!(spacing.layout, LayoutId::Wide);
    assert_eq!(spacing.main_pane_count, 2);
    assert_eq!(spacing.main_pane_ratio_percent, 70);
    let options = spacing.layout_options();
    assert_eq!(
        (options.main_pane_count, options.main_pane_ratio),
        (2, 0.7),
        "the picture arranges the windows with the main pane the user set"
    );
}

/// The picture of the spacing carries the gap and the edges as the user set them, in the unit
/// the picture is drawn in.
#[test]
fn the_spacing_picture_carries_the_gap_and_the_edges_it_is_drawn_with() {
    let spacing = PreviewSpacing {
        gap: Some(12),
        margins: Margins {
            top: 8,
            right: 4,
            bottom: 4,
            left: 8,
        },
        menu_bar: true,
        ..PreviewSpacing::default()
    };
    let style = spacing.style();
    assert_eq!(style.gap_px, Some(12));
    assert_eq!(
        (style.top, style.right, style.bottom, style.left),
        (8, 4, 4, 8)
    );
}

/// The picture of the spacing keeps the frame of the picture of one layout: the layout it
/// shows is the one the spacing names.
#[test]
fn the_spacing_picture_names_its_layout_in_the_spacing_and_nowhere_else() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.selected_layout = LayoutId::Bsp;
    let node = previews::spacing_preview(
        &content(),
        previews::spacing_of(&model),
        &DrawnValues::DEFAULT,
    );
    let frame = node.preview.expect("the picture of the spacing");
    assert_eq!(frame.layout, None, "the layout is the spacing's own");
    assert_eq!(
        frame.spacing.expect("the spacing").layout,
        LayoutId::Bsp,
        "the picture draws the layout in use"
    );
}

#[test]
fn every_preview_is_named_in_every_shipped_catalog() {
    let tree = page_of(every_preview());
    let declared: Vec<(NodeId, String)> = tree
        .nodes()
        .filter_map(|node| Some((node.id.clone(), node.text.as_ref()?.id.clone())))
        .collect();
    assert!(declared.len() >= 6, "every builder names its drawing");

    for locale in shipped_locales() {
        let mut realizer = Realizer::new(RecordingFactory::default());
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale(locale),
                Placement::Containers,
            )
            .expect("the previews realize with container placement");
        let shown: Vec<(NodeId, String)> = realizer
            .factory()
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Create {
                    id,
                    text: Some(text),
                    ..
                } => Some((id, text)),
                _ => None,
            })
            .collect();

        assert_eq!(shown.len(), declared.len(), "{locale}");
        for ((id, catalog_id), (shown_id, text)) in declared.iter().zip(&shown) {
            assert_eq!(id, shown_id);
            assert!(
                !text.is_empty() && text != catalog_id,
                "{locale} lacks {catalog_id} of {id}: {text:?}"
            );
        }
    }
}

/// The ratio the libraries draw with is the fraction, declared once.
#[test]
fn the_spacing_hands_the_main_pane_ratio_as_a_fraction() {
    let spacing = PreviewSpacing {
        main_pane_ratio_percent: 70,
        ..PreviewSpacing::default()
    };
    assert!((spacing.main_pane_ratio() - 0.7).abs() < f64::EPSILON);
    assert!((spacing.layout_options().main_pane_ratio - 0.7).abs() < f64::EPSILON);
}

const DRAWN: DrawnValues = DrawnValues::DEFAULT;

fn area_size() -> (f64, f64) {
    let area = DRAWN.preview.area;
    (f64::from(area.width()), f64::from(area.height()))
}

#[test]
fn a_scene_plan_declares_the_canvas_the_windows_their_roles_and_their_lengths() {
    let (width, height) = area_size();
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let plan = scene_plan(&scene, &DRAWN, width, height, scene.settled_ms()).expect("a plan");

    assert_eq!(
        plan.fit,
        PictureFit {
            left: 0.0,
            top: 0.0,
            scale: 1.0
        }
    );
    let canvas = plan.canvas.expect("a layout picture has a canvas");
    assert_eq!(canvas.shape.rect.width, width);
    assert!((canvas.shape.radius - DRAWN.picture.canvas_radius).abs() < f64::EPSILON);
    assert_eq!(canvas.fill, PaletteRole::Ink);
    assert!((canvas.opacity - DRAWN.picture.canvas_ink).abs() < f64::EPSILON);
    assert_eq!(plan.windows.len(), scene.windows.len());
    assert_eq!(plan.badge, None);

    // The picture is as wide as the area, so it is the big look: the first window takes the
    // accent roles, the border lies inside the box and the title line shows.
    let first = &plan.windows[0];
    assert_eq!(first.fill, PaletteRole::AccentFill);
    assert_eq!(first.stroke, PaletteRole::AccentStroke);
    let big = DRAWN.picture.big;
    assert!((first.body.radius - big.radius).abs() < f64::EPSILON);
    assert!((first.outline_width - big.border).abs() < f64::EPSILON);
    assert!((first.outline.rect.x - (first.body.rect.x + big.border / 2.0)).abs() < 1e-9);
    assert!((first.outline.radius - (big.radius - big.border / 2.0)).abs() < 1e-9);
    let line = first.title_line.expect("the big look has a title line");
    assert_eq!(line.role, PaletteRole::AccentDots);
    assert!((line.opacity - DRAWN.preview.title_bar.line_opacity).abs() < 1e-9);
    let second = &plan.windows[1];
    assert_eq!(
        (second.fill, second.stroke),
        (PaletteRole::WindowFill, PaletteRole::WindowStroke)
    );
}

#[test]
fn a_picture_narrower_than_the_big_width_takes_the_small_look_in_logical_lengths() {
    let (width, height) = area_size();
    let narrow = DRAWN.picture.big_from / 2.0;
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let plan = scene_plan(
        &scene,
        &DRAWN,
        narrow,
        narrow * height / width,
        scene.settled_ms(),
    )
    .expect("a plan");

    // E5: a pixel is `1 / scale` logical units, so every length the core declares in pixels
    // reaches the library already in the unit it draws in.
    let scale = narrow / width;
    assert!((plan.fit.scale - scale).abs() < 1e-9);
    let small = DRAWN.picture.small;
    let first = &plan.windows[0];
    assert!((first.body.radius - small.radius / scale).abs() < 1e-9);
    assert!((first.outline_width - small.border / scale).abs() < 1e-9);
    assert_eq!(first.title_line, None);
}

#[test]
fn a_scene_plan_counts_the_windows_a_stacked_layout_hides() {
    let (width, height) = area_size();
    let scene = build_scene(LayoutId::Maximized, &LayoutOptions::default()).expect("a scene");
    let plan = scene_plan(&scene, &DRAWN, width, height, scene.settled_ms()).expect("a plan");
    let badge = plan.badge.expect("a stacked layout hides windows");
    assert_eq!(badge.label, format!("+{}", scene.hidden_windows()));
    assert_eq!(badge.fill, PaletteRole::Canvas);
    assert_eq!(badge.ink, PaletteRole::WindowStroke);
    assert!((badge.height - DRAWN.picture.badge.height).abs() < f64::EPSILON);
    assert_eq!(scene_plan(&scene, &DRAWN, 0.0, height, 0).map(|_| ()), None);
}

#[test]
fn a_picture_plan_declares_the_clock_of_its_scene_a_looping_one_and_one_with_no_loop() {
    let (width, height) = area_size();
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    assert!(scene.loop_ms() > 0, "the fixture scene has a loop");
    let clock = scene_plan(&scene, &DRAWN, width, height, 0)
        .and_then(|plan| plan.clock)
        .expect("a layout picture has a clock");
    assert_eq!(clock.loop_ms, scene.loop_ms());
    assert_eq!(clock.settled_ms, scene.settled_ms());

    let mut still = scene.clone();
    still.enter_ms = 0;
    still.hold_ms = 0;
    still.exit_ms = 0;
    for window in &mut still.windows {
        window.enter_delay_ms = 0;
    }
    let clock = scene_plan(&still, &DRAWN, width, height, 0)
        .and_then(|plan| plan.clock)
        .expect("a scene with no loop still declares its clock");
    assert_eq!(clock.loop_ms, 0);
    assert_eq!(clock.settled_ms, still.settled_ms());
}

#[test]
fn a_spacing_plan_has_no_canvas_and_spaces_the_windows_as_the_session_has_them() {
    let (width, height) = area_size();
    let flush = PreviewSpacing::default();
    let spaced = PreviewSpacing {
        gap: Some(20),
        margins: Margins {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        },
        ..flush
    };
    let tight = spacing_plan(&flush, &DRAWN, width, height).expect("a plan");
    let wide = spacing_plan(&spaced, &DRAWN, width, height).expect("a plan");
    assert_eq!(tight.canvas, None);
    assert!(tight.windows.iter().all(|window| window.opacity == 1.0));
    assert!(wide.windows[0].body.rect.x > tight.windows[0].body.rect.x);

    let with_bar = PreviewSpacing {
        menu_bar: true,
        ..flush
    };
    let (_, _, scale) = tessera_ui::preview::screen_picture(width, height, true, &DRAWN).unwrap();
    let barred = spacing_plan(&with_bar, &DRAWN, width, height).expect("a plan");
    assert!((barred.fit.scale - scale).abs() < f64::EPSILON);
}

#[test]
fn a_thumbnail_plan_gives_a_floating_cell_a_dashed_outline_and_a_shadow() {
    let (width, height) = area_size();
    let cell = |kind| ThumbnailCell {
        window: None,
        rect: PreviewRect {
            x: 10.0,
            y: 10.0,
            width: 40.0,
            height: 30.0,
        },
        letter: "T".to_owned(),
        kind,
    };
    let cells = [
        cell(CellKind::Main),
        cell(CellKind::Tiled),
        cell(CellKind::Floating),
    ];
    let plan = thumbnail_plan(&cells, 2, &DRAWN, width, height, None).expect("a plan");
    let [main, tiled, floating] = &plan.cells[..] else {
        panic!("one plan per cell");
    };
    assert_eq!(
        (main.fill, main.ink),
        (PaletteRole::AccentFill, PaletteRole::AccentDots)
    );
    for cell in [tiled, floating] {
        assert_eq!(
            (cell.fill, cell.ink),
            (PaletteRole::WindowFill, PaletteRole::Ink)
        );
        for palette in [DRAWN.light.preview, DRAWN.dark.preview] {
            let rgb = |PreviewColor(r, g, b)| [r, g, b].map(f64::from);
            let ratio = tessera_ui::wcag::contrast_ratio(
                rgb(palette.color(cell.ink)),
                rgb(palette.color(cell.fill)),
            );
            assert!(ratio >= 4.5, "{ratio}");
        }
    }
    assert_eq!(floating.fill, PaletteRole::WindowFill);
    assert!(main.dash.is_none() && tiled.dash.is_none());
    assert_eq!(floating.dash, Some(DRAWN.thumbnail.dash));
    assert!(main.shadow.is_empty());
    assert_eq!(
        floating.shadow.len(),
        DRAWN.thumbnail.shadow_layers as usize
    );
    assert_eq!(floating.letter, "T");
    assert_eq!(plan.badge.expect("two windows are hidden").label, "+2");
}

#[test]
fn a_palette_resolves_a_role_to_its_own_color() {
    let palette = DRAWN.dark.preview;
    for (role, color) in [
        (PaletteRole::Canvas, palette.canvas),
        (PaletteRole::CanvasStroke, palette.canvas_stroke),
        (PaletteRole::WindowFill, palette.window.fill),
        (PaletteRole::WindowStroke, palette.window.stroke),
        (PaletteRole::WindowDots, palette.window.dots),
        (PaletteRole::AccentFill, palette.accent.fill),
        (PaletteRole::AccentStroke, palette.accent.stroke),
        (PaletteRole::AccentDots, palette.accent.dots),
    ] {
        assert_eq!(palette.color(role), color, "{role:?}");
    }
}

#[test]
fn the_node_of_a_picture_hands_the_library_one_plan() {
    let (width, height) = area_size();
    let layout = layout_preview(&content(), "k", LayoutId::Tall, &DRAWN);
    let frame = layout.preview.expect("a layout preview declares a frame");
    let plan = previews::picture_plan(&frame, &DRAWN, width, height, 0).expect("a plan");
    assert!(plan.canvas.is_some());
    assert!(!plan.windows.is_empty());

    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let spacing = spacing_preview(&content(), previews::spacing_of(&model), &DRAWN);
    let frame = spacing
        .preview
        .expect("the spacing picture declares a frame");
    let plan = previews::picture_plan(&frame, &DRAWN, width, height, 0).expect("a plan");
    assert_eq!(plan.canvas, None);
}

#[test]
fn a_diagram_plan_fits_the_grid_and_names_the_stroke_of_the_scheme() {
    let geometry = RowDiagram::SwapOnDrag.geometry();
    let dark = previews::diagram_plan(&geometry, &DRAWN, 144.0, 96.0, true);
    let light = previews::diagram_plan(&geometry, &DRAWN, 144.0, 96.0, false);
    assert_eq!(dark.fit, DiagramFit::of(144.0, 96.0));
    assert_eq!(dark.stroke, stroke_color(&DRAWN, true));
    assert_eq!(light.stroke, stroke_color(&DRAWN, false));
    // The theme accent role (blue #1d6cd2 light / #78aeed dark), not the old teal `--brand`.
    assert_eq!(light.stroke, PreviewColor(0x1d, 0x6c, 0xd2));
    assert_eq!(dark.stroke, PreviewColor(0x78, 0xae, 0xed));
    assert_eq!(dark.geometry, geometry);
}

fn plan_dump(title: &str, plan: &PicturePlan, out: &mut String) {
    writeln!(out, "# {title}").unwrap();
    writeln!(out, "canvas={}", plan.canvas.is_some()).unwrap();
    writeln!(out, "windows={}", plan.windows.len()).unwrap();
    for window in &plan.windows {
        writeln!(
            out,
            "window {:?} title={}",
            window.fill,
            window.title_line.is_some()
        )
        .unwrap();
    }
    writeln!(out, "cells={}", plan.cells.len()).unwrap();
    for cell in &plan.cells {
        writeln!(out, "cell {:?} dashed={}", cell.fill, cell.dash.is_some()).unwrap();
    }
    writeln!(out, "badge={}", plan.badge.is_some()).unwrap();
}

#[test]
fn the_picture_plans_golden_covers_a_layout_the_small_look_the_spacing_and_a_thumbnail() {
    let (width, height) = area_size();
    let mut out = String::new();
    let tall = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("a scene");
    let settled = tall.settled_ms();
    let big = scene_plan(&tall, &DRAWN, width, height, settled).expect("a plan");
    plan_dump("layout, big look", &big, &mut out);
    let small = scene_plan(&tall, &DRAWN, width / 2.0, height / 2.0, settled).expect("a plan");
    plan_dump("layout, small look", &small, &mut out);
    let stacked = build_scene(LayoutId::Maximized, &LayoutOptions::default()).expect("a scene");
    let hidden = scene_plan(&stacked, &DRAWN, width, height, stacked.settled_ms()).expect("a plan");
    plan_dump("layout, hidden windows", &hidden, &mut out);
    let spaced = PreviewSpacing {
        gap: Some(10),
        menu_bar: true,
        ..PreviewSpacing::default()
    };
    let spacing = spacing_plan(&spaced, &DRAWN, width * 2.0, height * 2.0).expect("a plan");
    plan_dump("spacing", &spacing, &mut out);
    let cell = |kind, x| ThumbnailCell {
        window: None,
        rect: PreviewRect {
            x,
            y: 10.0,
            width: 40.0,
            height: 30.0,
        },
        letter: "T".to_owned(),
        kind,
    };
    let cells = [
        cell(CellKind::Main, 10.0),
        cell(CellKind::Tiled, 55.0),
        cell(CellKind::Floating, 100.0),
    ];
    let thumbnail = thumbnail_plan(&cells, 1, &DRAWN, width, height, None).expect("a plan");
    plan_dump("thumbnail", &thumbnail, &mut out);
    insta::assert_snapshot!("picture_plans", out);
}

struct MousePages;

impl tessera_ui::toolkit::profile::Profile for MousePages {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// The tree of the page of `section`, as the settings state builds it.
fn page_tree(section: tessera_ui::preferences::navigation::SectionId) -> Tree {
    use tessera_ui::preferences::pages::settings_state::SettingsState;
    let draft = tessera_ui::view_model::PreferencesDraft::for_locale("en");
    SettingsState::<MousePages>::new(
        content(),
        section,
        std::rc::Rc::new(Localizer::with_locale("en")),
        Box::new(move || draft.clone()),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

/// The picture of the spacing is centred in the column of the Spacing page.
#[test]
fn the_spacing_picture_is_centred_in_the_column() {
    use tessera_ui::preferences::navigation::SectionId;
    let tree = page_tree(SectionId::Spacing);
    let preview = tree
        .nodes()
        .find(|node| node.kind == NodeKind::Preview)
        .expect("the page has its picture");
    assert!(preview.layout.centered, "the resolver centres the picture");
}

/// The picture of a Mouse option stands before the text, at the start of
/// its row, which keeps its switch. `LayoutSpec::before_title` (set by `rows::row_at` on the
/// diagram) makes the solver put the picture at the start of the line; the title and the other
/// parts take what it leaves.
#[test]
fn a_mouse_diagram_is_placed_at_the_start_of_its_row() {
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::toolkit::layout::{Direction, Size, WindowSpec, solve};
    let tree = page_tree(SectionId::Mouse);
    let frames = solve(
        &tree,
        &FlatTable::new(0, 10, 0, 0),
        WindowSpec::PREFERENCES.viewport(Size {
            width: 800,
            height: 600,
        }),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 40,
            height: 20,
        },
    );
    let rect = |id: &NodeId| frames.iter().find(|frame| &frame.id == id).map(|f| f.rect);
    let mut seen = 0;
    for row in tree.nodes().filter(|node| node.kind == NodeKind::ListRow) {
        let Some(diagram) = row.children.iter().find(|c| c.kind == NodeKind::Diagram) else {
            continue;
        };
        let (row_rect, diagram_rect) = (rect(&row.id).unwrap(), rect(&diagram.id).unwrap());
        // No spacing in the table: the picture at the start of the row is at the edge of the
        // row's own padding.
        let pad = DrawnValues::DEFAULT
            .look_box(row.look)
            .map_or(0, |held| held.padding_inline);
        assert_eq!(diagram_rect.x, row_rect.x + pad, "{}", diagram.id);
        seen += 1;
    }
    assert_eq!(seen, 4);
}
