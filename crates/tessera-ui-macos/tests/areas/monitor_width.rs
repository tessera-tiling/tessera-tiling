// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::layout::{Direction, Size, WindowSpec, solve};
use tessera_ui_tables::macos::AppKitTable;

pub fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.monitors = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_move_targets = model.monitors.clone();
    model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
    model
        .general
        .unavailable
        .insert("workspaces.assignments".to_owned(), "monitors".to_owned());
    model
}

pub const OPEN: u32 = 760;
pub const WIDE: u32 = 1000;

fn areas() -> Tree {
    let model = model();

    let mut root = shell(|_| true, SectionId::Session, None).root().clone();
    let page = root
        .children
        .iter_mut()
        .find(|node| node.kind == NodeKind::Page)
        .expect("content");
    let state = AreasPageState::new(
        page.id.clone(),
        Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))),
    );
    page.children = vec![state.tree().root().clone()];
    Tree::new(root).expect("Areas in its shell")
}

fn solved(tree: &Tree, width: u32) -> Vec<tessera_ui::toolkit::layout::Frame> {
    let spec = WindowSpec::PREFERENCES;
    // No label requests extra room beyond the table's sidebar minimum.
    solve(
        tree,
        &AppKitTable,
        spec.viewport(Size {
            width,
            height: spec.height(),
        }),
        Direction::Ltr,
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        |_, _| Size {
            width: 0,
            height: 20,
        },
    )
}

// Solve just the board at its actual width. Sidebar labels, the split divider
// and the scroll bar can take different amounts of room on different Macs.
pub fn check_cards(width: u32, observed: [f64; 2]) {
    let tree = areas();
    let board = tree
        .nodes()
        .find(|n| n.kind == NodeKind::AreaBoard)
        .expect("board");
    let flow = Tree::new(board.clone()).expect("board subtree");
    let frames = solved(&flow, width);
    for (card, actual) in board.children.iter().zip(observed) {
        let expected = frames
            .iter()
            .find(|f| f.id == card.id)
            .expect("card")
            .rect
            .width;
        assert!(
            (actual - f64::from(expected)).abs() <= 1.0,
            "board {width}: expected card {expected}, got {actual}"
        );
    }
}

#[test]
fn monitor_cards_grow_with_the_page() {
    fn widths(width: u32) -> (u32, u32) {
        let tree = areas();
        let frames = solved(&tree, width);
        let node = |kind| tree.nodes().find(|n| n.kind == kind).expect("shell node");
        let room = |n: &tessera_ui::toolkit::component::TreeNode| {
            frames
                .iter()
                .find(|f| f.id == n.id)
                .expect("placed")
                .rect
                .width
        };
        let board = node(NodeKind::AreaBoard);
        let card = room(&board.children[0]);
        assert_eq!(board.children.len(), 2);
        assert_eq!(card, room(&board.children[1]));
        println!(
            "window {width}, sidebar {}, page {}, board {}, card {card}",
            room(node(NodeKind::Sidebar)),
            room(node(NodeKind::Page)),
            room(board)
        );
        (room(board), card)
    }

    let opened = widths(OPEN);
    let wider = widths(WIDE);
    assert!(wider.0 > opened.0);
    assert!(wider.1 > opened.1);
    check_cards(opened.0, [f64::from(opened.1); 2]);
    check_cards(wider.0, [f64::from(wider.1); 2]);
}
