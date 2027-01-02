// SPDX-License-Identifier: GPL-3.0-or-later
//! The three page layouts the WinUI painter draws: a description under each MCP tool,
//! one monitor topology with its scope line, and behavior groups that stay groups.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::SectionId;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::dialogs::window_id;
use tessera_ui::preferences::pages::layouts::{self, page_id as layouts_page};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{Look, MonitorRect, NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::WinUiProfile;
use tessera_ui_windows::preferences::paint;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn localizer() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn areas_tree(left_size: (u32, u32)) -> Tree {
    areas_tree_with(left_size, |_| {})
}

/// The Areas page of a session that cannot move windows between areas: its cards are the
/// monitors.
fn monitor_cards_tree() -> Tree {
    areas_tree_with((1920, 1080), |model| {
        model.general.unavailable.insert(
            "workspaces.assignments".to_owned(),
            "unsupported".to_owned(),
        );
    })
}

fn areas_tree_with(left_size: (u32, u32), adjust: impl FnOnce(&mut PreferencesModel)) -> Tree {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_sizes.insert(1, left_size);
    model.monitor_sizes.insert(2, (3840, 1080));
    model.focused_output = Some(1);
    adjust(&mut model);
    let snapshot = model.clone();
    AreasPageState::new(
        content(),
        Box::new(move || (snapshot.clone(), OpenWindows::Listed(Vec::new()))),
    )
    .tree()
    .clone()
}

fn layouts_tree() -> Tree {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    let draft = PreferencesDraft::from_model(ui);
    LayoutsPageState::<WinUiProfile>::new(content(), localizer(), Box::new(move || draft.clone()))
        .expect("layouts page builds")
        .tree()
        .clone()
}

fn any_fold(node: &TreeNode) -> bool {
    node.kind == NodeKind::Fold || node.children.iter().any(any_fold)
}

#[test]
fn compact_monitor_fixture_preserves_outer_width_ratio() {
    let tree = areas_tree((1920, 1080));
    let paint = tree
        .nodes()
        .find_map(paint::monitor_paint)
        .expect("monitor selector");
    let [left, right] = paint.nodes.as_slice() else {
        panic!("expected two monitors");
    };
    assert_eq!((left.width, right.width), (92.0, 184.0));
}

#[test]
fn one_monitor_selector_has_scope_and_no_second_tab_row() {
    let tree = areas_tree((200, 2000));
    let selectors: Vec<_> = tree
        .nodes()
        .filter(|node| node.monitor_topology.is_some())
        .collect();
    assert_eq!(selectors.len(), 1, "one topology selector");
    let selector = selectors[0];
    let paint = paint::monitor_paint(selector).expect("selector paints");
    let card = tree
        .nodes()
        .find(|node| node.look == Look::MonitorScope)
        .expect("the monitors' card");
    let foot = card
        .children
        .iter()
        .find(|node| node.look == Look::MonitorScopeHead)
        .expect("the scope footer");
    let localizer = Localizer::with_locale("en");
    let shown: Vec<_> = foot
        .children
        .iter()
        .filter_map(|node| node.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect();
    assert_eq!(shown.len(), 2, "scope on the left, resolution on the right");
    assert!(shown[1].contains('×'), "the footer names the resolution");
    assert_eq!(
        paint.column_width,
        f64::from(Win32Translation.metric(Measure::PageColumnMaxWidth))
    );
    assert_eq!(paint.nodes.len(), selector.children.len());
    assert_eq!(paint.nodes.len(), 2);
    let monitors = &selector
        .monitor_topology
        .as_ref()
        .expect("topology")
        .monitors;
    for (node, monitor) in paint.nodes.iter().zip(monitors) {
        assert_eq!((node.width, node.height), monitor.node_size());
        assert!(node.width >= MonitorRect::MIN_NODE_WIDTH_PX);
        assert!(node.height >= MonitorRect::MIN_NODE_HEIGHT_PX);
    }
    let tab_rows = tree.nodes().filter(|node| {
        node.monitor_topology.is_none()
            && node
                .children
                .iter()
                .any(|child| child.id.key("monitor").is_some())
    });
    assert_eq!(tab_rows.count(), 0, "no second monitor tab row");
}

#[test]
fn behavior_groups_are_groups_not_folds() {
    let tree = layouts_tree();
    let page = layouts_page(&content());
    let card = tree
        .get(&layouts::behavior_card(&page))
        .expect("behavior card");
    assert!(!card.children.is_empty());
    for group in &card.children {
        assert_eq!(group.kind, NodeKind::Group);
        assert_eq!(
            WinUiProfile::control(group.kind),
            "Microsoft.UI.Xaml.Controls.StackPanel"
        );
        assert_ne!(
            WinUiProfile::control(NodeKind::Fold),
            WinUiProfile::control(group.kind)
        );
    }
    let heading = tree.get(&page.child("behavior")).expect("behavior heading");
    assert!(!any_fold(heading), "behavior groups are not folds");
    assert!(WinUiProfile::control(NodeKind::Fold).contains("Expander"));
}

/// The tree heads each page with its own description; the window draws that tree under the
/// page title and adds none, so the description reaches the screen once.
#[test]
fn the_page_tree_carries_its_description_once() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let id = tessera_ui::preferences::sections::page_description_id(SectionId::Layouts, &model);
    let shown = layouts_tree()
        .nodes()
        .filter(|node| {
            node.text
                .as_ref()
                .is_some_and(|text| text.id == id.as_str())
        })
        .count();
    assert_eq!(shown, 1, "{} appears once in the page tree", id.as_str());
}

fn rules_tree() -> Tree {
    let localizer = localizer();
    let model = PreferencesModel::new(&localizer);
    let snapshot = model.clone();
    let rules = RulesState::new(
        model,
        Rc::clone(&localizer),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    RulesPageState::new(window_id(), rules, Box::new(move || snapshot.clone()))
        .tree()
        .clone()
}

/// The window draws the title the page tree carries and adds none, so each page shows it
/// once, as its one level-one heading.
#[test]
fn each_page_has_one_title_and_it_names_the_page() {
    let localizer = Localizer::with_locale("en");
    for (section, tree) in [
        (SectionId::Layouts, layouts_tree()),
        (SectionId::Rules, rules_tree()),
        (SectionId::Session, monitor_cards_tree()),
    ] {
        let title = localizer.text(section.message_id());
        let titles: Vec<_> = tree
            .nodes()
            .filter(|node| paint::is_page_title(node))
            .filter_map(|node| node.text.as_ref().map(|text| text.resolve(&localizer)))
            .collect();
        assert_eq!(
            titles,
            std::slice::from_ref(&title),
            "one page title on {title}"
        );
    }
}

/// The page action ends the head line (`.page-head`): the description starts it, the
/// button stands against its end; the compact form stacks them and has no end run.
#[test]
fn the_page_action_ends_the_head_line() {
    let tree = rules_tree();
    let line = tree
        .nodes()
        .find(|node| node.id.to_string().ends_with("page-head/line"))
        .expect("the rules head line");
    let end = paint::end_run(line, Axis::Horizontal).expect("an end run");
    assert_eq!(line.children[end].kind, NodeKind::Button);
    assert!(
        line.children[..end]
            .iter()
            .all(|child| child.kind != NodeKind::Button)
    );
    assert_eq!(paint::end_run(line, Axis::Vertical), None);
    let layouts = layouts_tree();
    let plain = layouts
        .nodes()
        .find(|node| node.id.to_string().ends_with("page-head/line"))
        .expect("the layouts head line");
    assert_eq!(paint::end_run(plain, Axis::Horizontal), None, "no action");
}

/// Each area card names its monitor in its head, a titled row, and only the card whose
/// windows the list shows wears the selected border.
#[test]
fn area_cards_show_their_name_and_only_the_shown_one_is_selected() {
    let tree = monitor_cards_tree();
    let drawn = DrawnValues::for_design(Design::Windows);
    let cards: Vec<_> = tree
        .nodes()
        .filter(|node| node.look == Look::AreaCard)
        .collect();
    assert_eq!(cards.len(), 2, "one card per monitor");
    let localizer = Localizer::with_locale("en");
    let mut names = Vec::new();
    for card in &cards {
        let head = card
            .children
            .iter()
            .find(|child| paint::is_titled_row(child))
            .expect("the card head is a titled row");
        names.push(head.text.as_ref().expect("name").resolve(&localizer));
        let selected = card.state == NodeState::Checked(true);
        assert_eq!(
            drawn.selected_area_border(card.look, &card.state),
            selected.then_some(drawn.areas.selected_border_width)
        );
    }
    assert_eq!(names, ["Left", "Right"]);
    assert_eq!(
        cards
            .iter()
            .filter(|card| drawn.selected_area_border(card.look, &card.state).is_some())
            .count(),
        1,
        "one shown card"
    );
}

fn find<'a>(node: &'a TreeNode, hit: &dyn Fn(&TreeNode) -> bool) -> Option<&'a TreeNode> {
    if hit(node) {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, hit))
}

/// The open base-combinations fold of the wide Shortcuts page holds its hint alone on a
/// horizontal row: the row is painted as a lone part, which offers the hint the page width
/// to wrap in instead of an unbounded stack it runs past the page in.
#[test]
fn the_open_bases_fold_hint_is_a_lone_part_that_wraps_in_the_page_width() {
    use tessera_ui::preferences::pages::shortcuts;
    use tessera_ui::view_model::ShortcutsState;

    let localizer = Localizer::with_locale("pt-BR");
    let model = PreferencesModel::new(&localizer);
    let content = NodeId::root(Surface::Preferences).child("content");
    let mut state = ShortcutsState::default();
    let closed = shortcuts::page(&content, &model, &[], &state);
    let fold = find(&closed, &|node| node.kind == NodeKind::Fold)
        .expect("the bases fold")
        .id
        .clone();
    assert!(state.folds.toggle(&fold, false));
    let open = shortcuts::page(&content, &model, &[], &state);
    let hint = find(&open, &|node| node.id == fold.child("hint")).expect("the open fold's hint");

    assert_eq!(hint.layout.axis, Axis::Horizontal);
    assert!(paint::is_lone_part(hint, hint.layout.axis, false));
    let base = find(&open, &|node| {
        node.kind == NodeKind::ListRow
            && node.text.is_some()
            && node.id.to_string().contains("bases")
    })
    .expect("a base combination row");
    assert!(
        !paint::is_lone_part(base, base.layout.axis, false),
        "a titled row with several parts stays a line"
    );
}

/// The hint over the cycle stands beside its heading in the first of two columns: its room is
/// that column less the heading, not the page column.
#[test]
fn a_flow_in_a_column_has_the_room_of_the_column() {
    let drawn = DrawnValues::for_design(Design::Windows);
    let sidebar = Win32Translation.metric(Measure::SidebarWidth);
    let page = paint::page_room(
        sidebar + 2 * drawn.page_padding + 796,
        Some(sidebar),
        &drawn,
    );
    assert_eq!(page, 796);
    let wider = paint::page_room(
        sidebar + 2 * drawn.page_padding + 796,
        Some(sidebar + 92),
        &drawn,
    );
    assert_eq!(
        wider, 704,
        "a sidebar with longer names takes its room from the page"
    );
    let column = paint::star_room(page, 14, &[None, None]);
    assert_eq!(column, 391);
    assert_eq!(paint::star_room(column, 8, &[Some(64), None]), 319);
    assert_eq!(paint::star_room(60, 8, &[Some(64), None]), 0);

    let narrow = paint::page_room(2 * drawn.page_padding_compact + 400, None, &drawn);
    assert_eq!(narrow, 400, "the narrow page has no sidebar");
    assert_eq!(
        paint::page_room(4000, Some(sidebar), &drawn),
        Win32Translation.metric(Measure::PageColumnMaxWidth)
    );
}

#[test]
fn shared_headings_follow_the_core_only_while_beside_each_other() {
    use tessera_ui::toolkit::layout::shared_peers;
    let tree = layouts_tree();
    let split = tree
        .get(&layouts::split_id(&layouts_page(&content())))
        .expect("split");
    for compact in [false, true] {
        let peers = shared_peers(&tree, compact);
        let first = &split.children[0].children[0];
        assert_eq!(peers.contains_key(&first.id), !compact);
        assert_eq!(paint::shared_heading_row(split, compact), !compact);
    }
    let mut independent = split.clone();
    independent.children[1].children[0].layout.shared_extent = None;
    assert!(!paint::shared_heading_row(&independent, false));
}

#[test]
fn prominent_and_plain_chips_take_the_same_core_radius() {
    use tessera_ui::toolkit::component::chip_radius;
    let mut drawn = DrawnValues::for_design(Design::Windows);
    let chip = TreeNode::new(content().child("example"), NodeKind::Chip);
    for node in [chip.clone(), chip.with_prominent()] {
        drawn.chip.radius = 99;
        assert_eq!(
            chip_radius(node.kind, false, drawn.chip.radius, 31),
            Some(15.5)
        );
        drawn.chip.radius = 6;
        assert_eq!(
            chip_radius(node.kind, false, drawn.chip.radius, 31),
            Some(6.0)
        );
        assert_eq!(chip_radius(node.kind, true, drawn.chip.radius, 31), None);
    }
    let button = TreeNode::new(content().child("action"), NodeKind::Button);
    assert_eq!(chip_radius(button.kind, false, drawn.chip.radius, 31), None);
}

#[test]
fn shared_heights_follow_one_and_two_line_hints_at_the_column_width() {
    let tree = layouts_tree();
    let split = tree
        .get(&layouts::split_id(&layouts_page(&content())))
        .expect("layout columns");
    let title = &split.children[0].children[0];
    let hint = &split.children[1].children[0];
    for (width, expected) in [(320_u32, 22), (160, 40)] {
        let column = paint::star_room(width, 0, &[None, None]);
        let measure = |part: &TreeNode| {
            if part.id == hint.id {
                20 * 150_u32.div_ceil(column)
            } else {
                22
            }
        };
        let heights = paint::shared_heights(split, false, measure);
        assert_eq!(heights[&title.id], expected);
        assert_eq!(heights[&hint.id], expected);
        assert!(paint::shared_heights(split, true, measure).is_empty());
    }
}

#[test]
fn shared_heights_keep_pictures_and_names_in_separate_rows() {
    let tree = monitor_cards_tree();
    let cards: Vec<_> = tree
        .nodes()
        .filter(|node| node.look == Look::AreaCard)
        .collect();
    let heights = paint::shared_heights(tree.root(), false, |part| {
        if part.id == cards[0].children[0].id {
            90
        } else if part.id == cards[1].children[0].id {
            120
        } else if part.id == cards[0].children[1].id {
            24
        } else {
            18
        }
    });
    for card in cards {
        assert_eq!(heights[&card.children[0].id], 120);
        assert_eq!(heights[&card.children[1].id], 24);
        assert!(!heights.contains_key(&card.children[2].id));
    }
}

#[test]
fn crowded_rows_keep_a_readable_text_column_across_the_sidebar_transition() {
    let drawn = DrawnValues::for_design(Design::Windows);
    let sidebar = Win32Translation.metric(Measure::SidebarWidth);
    let minimum = Win32Translation.metric(Measure::MinTextWidth);
    for width in 640..=1400 {
        for compact in [true, false] {
            let room = paint::page_room(width, (!compact).then_some(sidebar), &drawn);
            // A button group, a recorder with actions, and a long computer name.
            for fixed in [260, 420, 540, 800] {
                let stacked = compact
                    || tessera_ui::toolkit::layout::row_needs_stack(room, fixed, 8, minimum);
                let text = if stacked {
                    room
                } else {
                    paint::star_room(room, 8, &[None, Some(fixed)])
                };
                assert!(text >= minimum, "{width}: {fixed} leaves {text}");
                if !compact && room >= minimum + fixed + 8 {
                    assert!(!stacked, "room for both at {width}");
                }
            }
        }
    }
    assert!(tessera_ui::toolkit::layout::row_needs_stack(
        minimum + 107,
        100,
        8,
        minimum
    ));
    assert!(!tessera_ui::toolkit::layout::row_needs_stack(
        minimum + 108,
        100,
        8,
        minimum
    ));
}
