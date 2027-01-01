// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI profile names a control class for every kind of the reference trees of
//! `tessera-ui` (one node of every kind), the checkbox look picks the check box, and the
//! realized reference trees conform to `WinUiProfile`, `WinUiTranslation`, and the
//! `tessera-ui-windows` tolerance ceiling.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Direction, LayoutSpec, Rect, Size, Viewport, placed_layout, solve,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_names_follow_tree, assert_peers_conform,
    assert_tolerance_ratchet,
};
use tessera_ui_windows::{
    WinUiDialogPeer, WinUiPeer, WinUiProfile, WinUiToolkitFactory, WinUiTranslation,
};

#[cfg(windows)]
#[path = "peer_factory/languages.rs"]
mod languages;

thread_local! {
    /// The language a page is measured and realized in.
    static WORDS: RefCell<Localizer> = RefCell::new(Localizer::with_locale("en"));
}

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 800,
        height: 600,
    },
    compact: false,
};

fn kinds() -> BTreeSet<NodeKind> {
    reference_trees()
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| node.kind)
        .collect()
}

struct RecordedPeer {
    role: &'static str,
    accessible_name: String,
    parent: Option<NodeId>,
    index: usize,
    layout: LayoutSpec,
    text: Option<String>,
    rect: Rect,
    state: tessera_ui::toolkit::component::NodeState,
    selected: Option<usize>,
    enabled: bool,
}

#[derive(Default)]
struct RecordingFactory {
    inner: WinUiToolkitFactory,
    records: BTreeMap<NodeId, RecordedPeer>,
    kinds: BTreeMap<NodeId, NodeKind>,
}

impl RecordingFactory {
    fn record(&mut self, node: &ResolvedNode) {
        let parent = node
            .parent
            .as_ref()
            .and_then(|parent_id| self.kinds.get(parent_id).copied());
        let role = WinUiProfile::role_at(&RoleSite::of_resolved(node, parent));
        let rect = match node.position {
            Position::Frame(rect) => rect,
            Position::Container(_) => Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
        };
        let accessible_name = node
            .accessible_name
            .clone()
            .or_else(|| node.text.clone())
            .unwrap_or_default();
        self.kinds.insert(node.id.clone(), node.kind);
        self.records.insert(
            node.id.clone(),
            RecordedPeer {
                role,
                accessible_name,
                parent: node.parent.clone(),
                index: node.index,
                layout: node.layout,
                text: node.text.clone(),
                rect,
                state: node.state.clone(),
                selected: node.selected,
                enabled: node.enabled,
            },
        );
    }
}

macro_rules! record_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.record(node);
            self.inner.$method(node)
        })*
    };
}

impl ToolkitFactory for RecordingFactory {
    type Control = WinUiPeer;
    type Window = WinUiPeer;
    type List = WinUiPeer;
    type Card = WinUiPeer;
    type Board = WinUiPeer;
    type Dialog = WinUiDialogPeer;
    type Toast = WinUiPeer;
    type ShortcutRecorder = WinUiPeer;
    type Search = WinUiPeer;
    type Diagram = WinUiPeer;
    type Hud = WinUiPeer;
    type Tray = WinUiPeer;
    type Notifier = WinUiPeer;
    record_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

struct WinUiInventory<'a> {
    records: &'a BTreeMap<NodeId, RecordedPeer>,
    viewport: Viewport,
    drawn: &'a DrawnValues,
    measure: fn(&TreeNode, u32) -> Size,
}

fn unmeasured(_: &TreeNode, _: u32) -> Size {
    Size {
        width: 0,
        height: 0,
    }
}

impl PeerInventory for WinUiInventory<'_> {
    type Role = &'static str;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<&'static str>> {
        let record = self.records.get(id)?;
        Some(PeerFacts {
            role: record.role,
            accessible_name: record.accessible_name.clone(),
            rect: record.rect,
            state: record.state.clone(),
            selected: record.selected,
            enabled: record.enabled,
        })
    }

    fn viewport(&self) -> Viewport {
        self.viewport
    }

    fn drawn(&self) -> &DrawnValues {
        self.drawn
    }

    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        (self.measure)(node, width)
    }

    fn tolerance(&self) -> u32 {
        0
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale(WORDS.with_borrow(Localizer::locale))
    }
}

fn assert_layout_reaches_factory(
    node: &TreeNode,
    parent: Option<&TreeNode>,
    index: usize,
    expected: &BTreeSet<NodeId>,
    records: &BTreeMap<NodeId, RecordedPeer>,
    localizer: &Localizer,
) {
    let peer = records
        .get(&node.id)
        .expect("every node reaches the WinUI factory");
    assert_eq!(
        peer.parent.as_ref(),
        parent.map(|parent| &parent.id),
        "{} parent",
        node.id
    );
    assert_eq!(peer.index, index, "{} order", node.id);
    let layout = parent.map_or(node.layout, |parent| {
        placed_layout(parent, index, VIEWPORT.compact)
    });
    assert_eq!(peer.layout.region, layout.region, "{} group", node.id);
    assert_eq!(peer.layout.axis, layout.axis, "{} axis", node.id);
    assert_eq!(peer.layout.align, layout.align, "{} alignment", node.id);
    assert_eq!(peer.layout.span, layout.span, "{} span", node.id);
    assert_eq!(peer.layout.size, layout.size, "{} size", node.id);
    assert_eq!(peer.layout.gap, layout.gap, "{} gap", node.id);
    assert_eq!(peer.layout.pad, layout.pad, "{} padding", node.id);
    assert_eq!(peer.layout.wrap, layout.wrap, "{} wrap", node.id);
    assert_eq!(
        peer.layout.max_children_per_line, layout.max_children_per_line,
        "{} maximum children per line",
        node.id
    );
    assert_eq!(peer.layout.scrolls, layout.scrolls, "{} scrolling", node.id);
    assert_eq!(
        peer.layout.lead_frame, layout.lead_frame,
        "{} framing",
        node.id
    );
    assert_eq!(
        peer.text,
        node.text.as_ref().map(|text| text.resolve(localizer)),
        "{} text",
        node.id
    );
    assert_eq!(peer.state, node.state, "{} state", node.id);

    for (index, child) in node.children.iter().enumerate() {
        if expected.contains(&child.id) {
            assert_layout_reaches_factory(child, Some(node), index, expected, records, localizer);
        }
    }
}

fn assert_tree_layout_reaches_factory(
    tree: &Tree,
    frames: &[tessera_ui::toolkit::layout::Frame],
    records: &BTreeMap<NodeId, RecordedPeer>,
    localizer: &Localizer,
) {
    let expected = frames.iter().map(|frame| frame.id.clone()).collect();
    assert_layout_reaches_factory(tree.root(), None, 0, &expected, records, localizer);
}

#[test]
fn winui_profile_respects_the_reference_kinds_and_checkbox_look() {
    let kinds = kinds();
    assert_eq!(kinds.len(), 44, "the reference trees hold every kind");
    for kind in kinds {
        assert!(
            !<WinUiProfile as Profile>::role(kind).is_empty(),
            "{kind:?}"
        );
    }
    let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Switch)
        .with_look(Look::CaptionedCheckbox);
    assert_eq!(
        <WinUiProfile as Profile>::role_at(&RoleSite::of_tree(&node, None)),
        "Microsoft.UI.Xaml.Controls.CheckBox"
    );
}

#[test]
fn the_winui_peers_conform_to_the_reference_trees_within_the_tolerance_ceiling() {
    let table = WinUiTranslation::default();
    let localizer = Localizer::with_locale("en");
    let mut trees = reference_trees();
    let mut root = trees[0].root().clone();
    root.layout.axis = Axis::Horizontal;
    root.layout.gap = Some(Spacing::Related);
    root.layout.pad = Some(Spacing::Page);
    root.layout.wrap = true;
    root.layout.max_children_per_line = Some(2);
    root.layout.scrolls = true;
    trees.push(Tree::new(root).expect("a reference tree remains valid with core layout values"));

    // Every tree is also realized poisoned: a library that repeats a name it knows differs.
    for tree in trees
        .into_iter()
        .flat_map(|tree| [tessera_ui_test_support::test_support::poisoned(&tree), tree])
    {
        let frames = solve(
            &tree,
            &table,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            unmeasured,
        );
        let mut realizer = Realizer::new(RecordingFactory::default());
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Frames(&frames),
            )
            .expect("a reference tree realizes with solved frames");
        assert_tree_layout_reaches_factory(&tree, &frames, &realizer.factory().records, &localizer);
        let inventory = WinUiInventory {
            records: &realizer.factory().records,
            viewport: VIEWPORT,
            drawn: &DrawnValues::DEFAULT,
            measure: unmeasured,
        };
        assert_tolerance_ratchet("tessera-ui-windows", &inventory);
        assert_peers_conform::<WinUiProfile>(&tree, &table, &inventory);
        assert_names_follow_tree("tessera-ui-windows", &tree, &inventory);
    }
}

#[test]
fn drawn_peers_keep_the_node_name_and_enabled_state() {
    use std::rc::Rc;
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::PreviewRect;
    use tessera_ui::toolkit::component::{
        Miniature, MiniaturePiece, MonitorRect, MonitorTopology, TextRef,
    };
    use tessera_ui::toolkit::peers::Peer;

    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let mut factory = WinUiToolkitFactory;
    let root_id = NodeId::root(Surface::Preferences);

    let resolve = |node: TreeNode| {
        let tree = Tree::new(node).expect("valid node tree");
        let parent = tree.root().id.clone();
        ResolvedNode::of(
            tree.root(),
            Some(parent),
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 200,
                height: 120,
            }),
            &localizer,
            Rc::clone(&drawn),
        )
    };

    let piece = MiniaturePiece {
        window: None,
        rect: PreviewRect {
            x: 0.05,
            y: 0.1,
            width: 0.4,
            height: 0.8,
        },
        letter: "T".into(),
        main: true,
    };
    let card_node = TreeNode::new(root_id.child("card"), NodeKind::Card)
        .with_accessible_name(TextRef::verbatim("Area 1"))
        .with_miniature(Miniature {
            layout: tessera_core::layout::LayoutId::Tall,
            tiled: vec![piece],
            floating: vec![],
            hidden: 0,
            picture_aspect: None,
        });
    let mut card_peer = factory.card(&resolve(card_node.clone()));
    assert_eq!(card_peer.accessible_name(), Some("Area 1"));
    assert!(card_peer.enabled());
    assert!(card_peer.drawn_svg().is_some());

    let mut updated_card = card_node;
    updated_card.accessible_name = Some(TextRef::verbatim("Area 1 updated"));
    updated_card.enabled = false;
    card_peer.update(&resolve(updated_card));
    assert_eq!(card_peer.accessible_name(), Some("Area 1 updated"));
    assert!(!card_peer.enabled());

    let board_node = TreeNode::new(root_id.child("board"), NodeKind::AreaBoard)
        .with_accessible_name(TextRef::verbatim("Monitor board"))
        .with_monitor_topology(MonitorTopology {
            monitors: vec![MonitorRect {
                id: 1,
                name: "DP-1".into(),
                connector: Some("DP-1".into()),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                active: true,
                focused: true,
            }],
        })
        .with_child(
            TreeNode::new(root_id.child("board").child("decor"), NodeKind::Note)
                .with_text(TextRef::verbatim("Decorative hint"))
                .with_decorative(true),
        );
    let mut board_peer = factory.area_board(&resolve(board_node.clone()));
    assert_eq!(board_peer.accessible_name(), Some("Monitor board"));
    assert!(board_peer.enabled());
    assert_eq!(board_peer.drawn_monitors().len(), 1);

    let mut updated_board = board_node;
    updated_board.accessible_name = Some(TextRef::verbatim("Monitor board updated"));
    updated_board.enabled = false;
    board_peer.update(&resolve(updated_board));
    assert_eq!(board_peer.accessible_name(), Some("Monitor board updated"));
    assert!(!board_peer.enabled());

    let diagram_node = TreeNode::new(root_id.child("diagram"), NodeKind::Diagram)
        .with_accessible_name(TextRef::verbatim("Swap windows diagram"))
        .with_diagram(RowDiagram::SwapOnDrag.geometry());
    let mut diagram_peer = factory.diagram(&resolve(diagram_node.clone()));
    assert_eq!(diagram_peer.accessible_name(), Some("Swap windows diagram"));
    assert!(diagram_peer.enabled());
    let first_svg = diagram_peer
        .drawn_svg()
        .expect("diagram peer paints SVG")
        .to_owned();

    let mut updated_diagram = diagram_node;
    updated_diagram.accessible_name = Some(TextRef::verbatim("Resize diagram"));
    updated_diagram.enabled = false;
    updated_diagram.diagram = Some(RowDiagram::ResizeOnDrag.geometry());
    diagram_peer.update(&resolve(updated_diagram));
    assert_eq!(diagram_peer.accessible_name(), Some("Resize diagram"));
    assert!(!diagram_peer.enabled());
    assert_ne!(
        diagram_peer.drawn_svg().expect("updated SVG"),
        first_svg,
        "changed logical content updates realized diagram"
    );
}

#[test]
fn card_peer_realizes_miniature_and_updates_on_change() {
    use std::rc::Rc;
    use tessera_ui::preview::PreviewRect;
    use tessera_ui::toolkit::component::{Miniature, MiniaturePiece, TextRef};
    use tessera_ui::toolkit::peers::Peer;

    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let mut factory = WinUiToolkitFactory;
    let root_id = NodeId::root(Surface::Preferences);
    let resolve = |node: TreeNode| {
        let tree = Tree::new(node).expect("valid card tree");
        ResolvedNode::of(
            tree.root(),
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 200,
                height: 120,
            }),
            &localizer,
            Rc::clone(&drawn),
        )
    };
    let piece = |x, main| MiniaturePiece {
        window: None,
        rect: PreviewRect {
            x,
            y: 0.1,
            width: 0.4,
            height: 0.8,
        },
        letter: "A".into(),
        main,
    };
    let mut node = TreeNode::new(root_id.child("card"), NodeKind::Card)
        .with_accessible_name(TextRef::verbatim("Primary card"))
        .with_miniature(Miniature {
            layout: tessera_core::layout::LayoutId::Tall,
            tiled: vec![piece(0.05, true)],
            floating: vec![],
            hidden: 0,
            picture_aspect: None,
        });
    let mut peer = factory.card(&resolve(node.clone()));
    let svg_before = peer.drawn_svg().expect("card miniature SVG").to_owned();
    node.miniature = Some(Miniature {
        layout: tessera_core::layout::LayoutId::Grid,
        tiled: vec![piece(0.05, true), piece(0.55, false)],
        floating: vec![],
        hidden: 1,
        picture_aspect: None,
    });
    peer.update(&resolve(node));
    let svg_after = peer.drawn_svg().expect("updated miniature SVG");
    assert_ne!(svg_before, svg_after);
}

#[test]
fn board_peer_realizes_monitor_topology_and_accent() {
    use std::rc::Rc;
    use tessera_ui::preview::PreviewColor;
    use tessera_ui::toolkit::component::{MonitorRect, MonitorTopology, TextRef};
    use tessera_ui::toolkit::peers::Peer;

    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let mut factory = WinUiToolkitFactory;
    let root_id = NodeId::root(Surface::Preferences);
    let resolve = |node: TreeNode| {
        let tree = Tree::new(node).expect("valid board tree");
        ResolvedNode::of(
            tree.root(),
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 400,
                height: 200,
            }),
            &localizer,
            Rc::clone(&drawn),
        )
    };
    let mut node = TreeNode::new(root_id.child("board"), NodeKind::AreaBoard)
        .with_accessible_name(TextRef::verbatim("Monitors"))
        .with_monitor_topology(MonitorTopology {
            monitors: vec![MonitorRect {
                id: 1,
                name: "DP-1".into(),
                connector: Some("DP-1".into()),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                active: true,
                focused: true,
            }],
        });
    let resolved = resolve(node.clone());
    let mut peer = factory.area_board(&resolved);
    assert_eq!(peer.drawn_monitors().len(), 1);
    peer.paint_with_accent(&resolved, PreviewColor(210, 60, 40));
    if let Some(svg) = peer.drawn_svg() {
        assert!(!svg.contains("rgb(15,118,110)") && !svg.contains("rgb(95,214,200)"));
    }
    node.monitor_topology
        .as_mut()
        .unwrap()
        .monitors
        .push(MonitorRect {
            id: 2,
            name: "HDMI-1".into(),
            connector: Some("HDMI-1".into()),
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
            active: false,
            focused: false,
        });
    peer.update(&resolve(node));
    assert_eq!(peer.drawn_monitors().len(), 2);
}

#[test]
fn diagram_peer_realizes_drawn_value_with_system_accent_not_teal() {
    use std::rc::Rc;
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::PreviewColor;
    use tessera_ui::toolkit::component::TextRef;

    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let mut factory = WinUiToolkitFactory;
    let root_id = NodeId::root(Surface::Preferences);
    let node = TreeNode::new(root_id.child("diagram"), NodeKind::Diagram)
        .with_accessible_name(TextRef::verbatim("Swap"))
        .with_diagram(RowDiagram::SwapOnDrag.geometry());
    let tree = Tree::new(node).expect("valid diagram tree");
    let resolved = ResolvedNode::of(
        tree.root(),
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &localizer,
        drawn,
    );
    let mut peer = factory.diagram(&resolved);
    peer.paint_with_accent(&resolved, PreviewColor(210, 60, 40));
    let svg = peer
        .drawn_svg()
        .expect("diagram SVG with accent")
        .to_owned();
    assert!(
        svg.contains("width=\"72\" height=\"48\""),
        "the diagram is drawn at the core size, 72 by 48: {svg}"
    );
    peer.paint_with_accent(&resolved, PreviewColor(40, 100, 210));
    assert_ne!(
        svg,
        peer.drawn_svg().expect("diagram with changed accent"),
        "the diagram follows the accent"
    );
    assert!(
        !svg.contains("rgb(15,118,110)")
            && !svg.contains("rgb(95,214,200)")
            && !svg.contains("#0f766e")
            && !svg.contains("#5fd6c8"),
        "prototype teal must not appear in SVG: {svg}"
    );
}

#[test]
fn the_sheet_keeps_its_name_enabled_state_and_open_lifecycle() {
    use std::rc::Rc;
    use tessera_ui::toolkit::component::TextRef;
    use tessera_ui::toolkit::peers::{DialogPeer, Peer};

    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let mut factory = WinUiToolkitFactory;
    let root_id = NodeId::root(Surface::Preferences);
    let resolve = |node: TreeNode| {
        let tree = Tree::new(node).expect("valid tree");
        ResolvedNode::of(
            tree.root(),
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 480,
                height: 400,
            }),
            &localizer,
            Rc::clone(&drawn),
        )
    };

    let sheet_node = TreeNode::new(root_id.keyed("sheet", "add-to-cycle"), NodeKind::Sheet)
        .with_accessible_name(TextRef::verbatim("Add to cycle"));
    let mut question_node = TreeNode::new(root_id.keyed("question", "reset"), NodeKind::Question)
        .with_accessible_name(TextRef::verbatim("Reset layouts?"));
    question_node.enabled = false;

    let mut sheet_peer = factory.sheet(&resolve(sheet_node.clone()));
    let question_peer = factory.question(&resolve(question_node));

    assert!(sheet_peer.is_sheet(), "sheet uses a distinct sheet peer");
    assert!(
        !question_peer.is_sheet(),
        "question does not use the sheet peer"
    );
    assert_eq!(sheet_peer.accessible_name(), Some("Add to cycle"));
    assert!(sheet_peer.enabled());
    assert_eq!(question_peer.accessible_name(), Some("Reset layouts?"));
    assert!(!question_peer.enabled());

    assert!(!sheet_peer.is_open());
    sheet_peer.present();
    assert!(sheet_peer.is_open());

    let mut updated = sheet_node;
    updated.accessible_name = Some(TextRef::verbatim("Shortcuts cheat sheet"));
    updated.enabled = false;
    sheet_peer.update(&resolve(updated));
    assert_eq!(sheet_peer.accessible_name(), Some("Shortcuts cheat sheet"));
    assert!(!sheet_peer.enabled());
    assert!(sheet_peer.is_open());

    sheet_peer.close();
    assert!(!sheet_peer.is_open());
    sheet_peer.present();
    sheet_peer.remove();
    assert!(!sheet_peer.is_open());
}

#[test]
fn compact_hides_row_diagrams_and_wide_keeps_them() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::toolkit::component::TextRef;
    use tessera_ui::toolkit::layout::{Compact, LayoutSpec};

    let localizer = Localizer::with_locale("en");
    let root_id = NodeId::root(Surface::Preferences);
    let diagram_id = root_id.child("row").child("diagram");
    let row = TreeNode::new(root_id.child("row"), NodeKind::ListRow)
        .with_text(TextRef::verbatim("Row"))
        .with_child(
            TreeNode::new(diagram_id.clone(), NodeKind::Diagram)
                .with_text(TextRef::verbatim("Row diagram"))
                .with_diagram(RowDiagram::SwapOnDrag.geometry())
                .with_layout(LayoutSpec {
                    compact: Compact::Hide,
                    ..LayoutSpec::of(NodeKind::Diagram)
                }),
        );
    for compact in [false, true] {
        let tree = Tree::new(row.clone()).expect("row tree stays valid");
        let mut realizer = Realizer::new(RecordingFactory::default());
        realizer.set_compact(compact);
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("row realizes");
        assert_eq!(
            realizer.factory().records.contains_key(&diagram_id),
            !compact,
            "row diagram has a peer only in the wide form"
        );
    }
}

/// The size WinUI gives `node` in a room `limit` wide: its text in the 14 px body face as GDI
/// measures it, wrapped on 20 px lines up to the lines its layout allows, plus the chrome of
/// its control, and for a control no less than the Fluent minimum target.
#[cfg(windows)]
fn gdi_measure(node: &TreeNode, limit: u32) -> Size {
    use tessera_ui::toolkit::layout::{TranslationTable, Weight};
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_platform_windows::render::text::text_width;
    use tessera_ui_tables::windows::Win32Translation;

    let chrome = Win32Translation.chrome(node.kind);
    let room = limit.saturating_sub(chrome.width).max(1);
    let run = node
        .text
        .as_ref()
        .filter(|_| {
            !matches!(
                node.kind,
                NodeKind::Diagram | NodeKind::Preview | NodeKind::Color | NodeKind::AreaBoard
            )
        })
        .map_or(0, |text| {
            text_width(
                &WORDS.with_borrow(|words| text.resolve(words)),
                Win32Translation::FONT_PIXELS,
                Weight::Regular.css().into(),
            )
        });
    let text = Size {
        width: run.min(room) + chrome.width,
        height: 20
            * run.div_ceil(room).clamp(
                1,
                node.layout
                    .lines
                    .map_or(u32::MAX, |lines| lines.get().into()),
            )
            + chrome.height,
    };
    let least = Win32Translation.metric(Measure::MinTarget);
    let control = matches!(
        node.kind,
        NodeKind::NavItem
            | NodeKind::Search
            | NodeKind::Chip
            | NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::MenuButton
            | NodeKind::ShortcutRecorder
            | NodeKind::Choice
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Number
            | NodeKind::Switch
            | NodeKind::Radio
            | NodeKind::Color
            | NodeKind::Link
    );
    if control {
        Size {
            width: text.width.max(least),
            height: text.height.max(least),
        }
    } else {
        text
    }
}

/// `tree` in the hands of the WinUI factory, with the frames the core solves for it.
#[cfg(windows)]
fn realized(tree: &Tree, viewport: Viewport, drawn: &DrawnValues) -> Realizer<RecordingFactory> {
    let frames = solve(
        tree,
        &WinUiTranslation::default(),
        viewport,
        Direction::Ltr,
        drawn,
        gdi_measure,
    );
    let mut realizer = Realizer::new(RecordingFactory::default());
    realizer.set_compact(viewport.compact);
    WORDS
        .with_borrow(|words| realizer.realize(tree, drawn, words, Placement::Frames(&frames)))
        .expect("a page realizes with solved frames");
    realizer
}

/// Every swept page, laid out with the Fluent table and the text GDI measures, reaches the WinUI
/// factory with frames that keep the layout invariants and the reading order the tree declares.
#[cfg(windows)]
#[test]
fn every_swept_page_keeps_the_layout_invariants() {
    use tessera_ui_test_support::conformance::{
        dump_swept_page, layout_violations, order_violations, sweep,
    };

    let table = WinUiTranslation::default();
    let drawn = DrawnValues::for_design(tessera_ui::Design::Windows);
    let mut violations = Vec::new();
    for page in sweep::<WinUiProfile>(tessera_ui::Platform::Windows) {
        let realizer = realized(&page.tree, page.viewport, &drawn);
        let inventory = WinUiInventory {
            records: &realizer.factory().records,
            viewport: page.viewport,
            drawn: &drawn,
            measure: gdi_measure,
        };
        let place = format!(
            "{:?} at {} ({:?})",
            page.section, page.viewport.size.width, page.scheme
        );
        violations.extend(
            layout_violations::<WinUiProfile>(&page.tree, &table, &inventory)
                .into_iter()
                .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
                .chain(tessera_ui_test_support::conformance::drawn_violations(
                    &page.tree, &table, &inventory,
                ))
                .chain(order_violations(&page.tree, &inventory))
                .map(|violation| format!("{place}: {violation}")),
        );
        dump_swept_page("windows", &page, &page.tree, &inventory);
    }
    assert!(
        violations.is_empty(),
        "the realized pages break the layout invariants:\n{}",
        violations.join("\n")
    );
}

/// A page `WinUiRenderer` renders through each transition holds the peers a freshly rendered
/// one holds.
#[cfg(windows)]
#[test]
fn a_page_rendered_through_each_transition_holds_what_a_fresh_one_holds() {
    use tessera_ui::preferences::pages::driver::PageRenderer;
    use tessera_ui_test_support::conformance::{assert_patched_equals_fresh, transitions};
    use tessera_ui_windows::preferences::window::WinUiRenderer;

    let localizer = Localizer::with_locale("en");
    // shortcut: the inventory borrows its records and values, so each run leaks them; fine for one test process.
    let drawn: &'static DrawnValues = Box::leak(Box::new(DrawnValues::for_design(
        tessera_ui::Design::Windows,
    )));
    assert_patched_equals_fresh(&transitions::<WinUiProfile>(), |pages| {
        let mut renderer = WinUiRenderer::default();
        for page in pages {
            renderer
                .render(&page.tree)
                .expect("the renderer takes the page");
        }
        let viewport = pages.last().expect("one page at least").viewport;
        let tree = renderer.tree().expect("a rendered tree");
        let frames = solve(
            tree,
            &WinUiTranslation::default(),
            viewport,
            Direction::Ltr,
            drawn,
            gdi_measure,
        );
        let realizer = Box::leak(Box::new(Realizer::new(RecordingFactory::default())));
        realizer.set_compact(viewport.compact);
        realizer
            .realize(tree, drawn, &localizer, Placement::Frames(&frames))
            .expect("a rendered tree realizes with solved frames");
        WinUiInventory {
            records: &realizer.factory().records,
            viewport,
            drawn,
            measure: gdi_measure,
        }
    });
}
