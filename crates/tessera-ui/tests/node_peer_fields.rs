// SPDX-License-Identifier: GPL-3.0-or-later
//! The fields a node carries for the libraries that realize it: the section a link
//! opens, the layout key and the cap and aspect of a preview, the grid of a Mouse diagram and
//! the symbol of a button.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::Margins;
use tessera_ui::preferences::diagram::{DiagramFit, RowDiagram};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::{mouse, previews, spacing};
use tessera_ui::toolkit::component::{
    NodeKind, PreviewFrame, PreviewSpacing, Symbol, TextRef, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, PreferencesPage, UiModel};

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn page_of(section: SectionId) -> PreferencesPage {
    let localizer = Localizer::with_locale("en");
    PreferencesDraft::from_model(UiModel::for_locale("en"))
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == section)
        .expect("the section is offered")
}

fn descendants(node: &TreeNode) -> Vec<&TreeNode> {
    let mut all = vec![node];
    for child in &node.children {
        all.extend(descendants(child));
    }
    all
}

fn appearance_page(sides: bool) -> TreeNode {
    spacing::page::<Plain>(
        &content(),
        &page_of(SectionId::Spacing),
        sides,
        PreviewSpacing::default(),
        &DrawnValues::DEFAULT,
    )
    .expect("the page builds")
}

fn mouse_page() -> TreeNode {
    mouse::page::<Plain>(
        &content(),
        &page_of(SectionId::Mouse),
        &tessera_ui::preferences::PreferencesModel::new(&Localizer::with_locale("en")),
    )
    .expect("the page builds")
}

#[test]
fn the_mouse_link_carries_the_section_it_opens() {
    let page = mouse_page();
    let linked: Vec<&TreeNode> = descendants(&page)
        .into_iter()
        .filter(|node| node.opens.is_some())
        .collect();
    assert_eq!(
        linked.len(),
        1,
        "one shortcuts link on the page: {linked:?}"
    );
    assert_eq!(linked[0].opens, Some(SectionId::Shortcuts));
}

#[test]
fn a_layout_preview_names_its_layout_and_shares_the_picture_aspect() {
    let area = DrawnValues::DEFAULT.preview.area;
    for layout in [LayoutId::Wide, LayoutId::Grid] {
        let node =
            previews::layout_preview(&content(), layout.key(), layout, &DrawnValues::DEFAULT);
        assert_eq!(
            node.preview,
            Some(PreviewFrame {
                layout: Some(layout),
                aspect: f64::from(area.height()) / f64::from(area.width()),
                cap_width: Some(f64::from(area.width())),
                spacing: None,
                layout_spacing: None,
                windows: None,
                options: None,
            })
        );
    }
}

#[test]
fn the_spacing_preview_takes_its_cap_and_aspect_from_the_screen_frame() {
    assert_eq!(previews::SPACING_PREVIEW_MAX_WIDTH, 420);
    let screen = DrawnValues::DEFAULT.screen;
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
    let node = previews::spacing_preview(&content(), spacing, &DrawnValues::DEFAULT);
    assert_eq!(
        node.preview,
        Some(PreviewFrame {
            layout: None,
            // The menu bar keeps its strip, so the frame is that much taller.
            aspect: (f64::from(screen.height) + screen.bar + screen.bar_gap)
                / f64::from(screen.width),
            cap_width: Some(f64::from(
                screen.width.min(previews::SPACING_PREVIEW_MAX_WIDTH),
            )),
            spacing: Some(spacing),
            layout_spacing: None,
            windows: None,
            options: None,
        }),
        "the picture carries the spacing the user set"
    );
    let page = appearance_page(false);
    assert_eq!(
        page.children[0].preview,
        previews::spacing_preview(&content(), PreviewSpacing::default(), &DrawnValues::DEFAULT)
            .preview,
        "the page leads with that picture"
    );
}

#[test]
fn a_diagram_node_carries_the_grid_and_the_shapes_of_its_picture() {
    let values = DrawnValues::DEFAULT.diagram;
    for diagram in [
        RowDiagram::PointerFollowsFocus,
        RowDiagram::FocusFollowsPointer,
        RowDiagram::SwapOnDrag,
        RowDiagram::ResizeOnDrag,
    ] {
        let node = previews::row_diagram(&content(), "key", diagram);
        let geometry = node.diagram.expect("the node carries the geometry");
        assert_eq!(geometry, diagram.geometry());
        assert_eq!(
            (geometry.width, geometry.height),
            (values.width, values.height)
        );
        assert!((geometry.frame_radius - values.frame_radius).abs() < f64::EPSILON);
        assert!((geometry.stroke - values.stroke).abs() < f64::EPSILON);
        assert!((geometry.dash - values.dash).abs() < f64::EPSILON);
        assert_eq!(geometry.shapes, diagram.shapes());
    }
}

#[test]
fn every_diagram_of_the_mouse_page_carries_the_geometry_of_its_control() {
    let page = mouse_page();
    let diagrams: Vec<&TreeNode> = descendants(&page)
        .into_iter()
        .filter(|node| node.kind == NodeKind::Diagram)
        .collect();
    assert_eq!(diagrams.len(), 4, "one picture per option");
    for node in diagrams {
        let control = node.id.key("row").expect("a diagram hangs from its row");
        let expected = RowDiagram::for_control(control).map(RowDiagram::geometry);
        assert!(expected.is_some(), "{control} names a diagram");
        assert_eq!(node.diagram, expected, "{control}");
    }
}

#[test]
fn the_picture_width_of_a_row_keeps_the_grid_aspect() {
    assert_eq!(DiagramFit::width_for(48), 72);
    assert_eq!(DiagramFit::width_for(24), 36);
    assert_eq!(DiagramFit::width_for(25), 38);
}

#[test]
fn a_button_carries_the_symbol_it_shows() {
    let button = TreeNode::new(content().child("button"), NodeKind::Button)
        .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_ABOUT_COPY))
        .with_symbol(Symbol::Copy);
    assert_eq!(button.symbol, Some(Symbol::Copy));
    let plain = TreeNode::new(content().child("plain"), NodeKind::Button)
        .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_ABOUT_COPY));
    assert_eq!(plain.symbol, None);
}

/// The probe values must still fit the 161 x 177 frame of the spacing picture, or a provider
/// that reads them has nothing to draw.
#[test]
fn the_probe_values_leave_the_spacing_picture_room_to_draw() {
    let probe = tessera_ui_test_support::test_support::DRAWN_PROBE;
    let node = previews::spacing_preview(
        &content(),
        PreviewSpacing {
            menu_bar: true,
            ..PreviewSpacing::default()
        },
        &probe,
    );
    let frame = node.preview.expect("a picture");
    let width = frame.cap_width.expect("a cap");
    assert!(
        tessera_ui::preferences::pages::previews::picture_plan_settled(
            &frame,
            &probe,
            width,
            width * frame.aspect,
        )
        .is_some()
    );
}
