// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::component::{NodeKind, TreeNode};
use crate::toolkit::id::Surface;
use crate::toolkit::names::{ControlSize, Measure, Spacing, Text};

#[test]
fn window_row_gap_keeps_the_larger_native_spacing() {
    assert_eq!(window_row_gap(4.0, 12.0), 12.0);
    assert_eq!(window_row_gap(18.0, 12.0), 18.0);
}

#[test]
fn assignment_table_width_matches_two_cycle_cells_and_their_padding() {
    assert_eq!(assignment_table_width(120.0, 8.0), 248.0);
    assert_eq!(assignment_table_width(0.0, 6.0), 6.0);
}

#[test]
fn window_tags_wrap_only_when_compact_and_names_run_out_of_room() {
    use crate::toolkit::component::TagTone;
    let id = NodeId::root(Surface::Preferences);
    let says = TreeNode::new(id.clone(), NodeKind::Group)
        .with_child(TreeNode::new(id.child("name"), NodeKind::Info))
        .with_child(
            TreeNode::new(id.child("mode"), NodeKind::Info).with_look(Look::Tag(TagTone::Muted)),
        );
    let measure = || RowMeasure {
        room: 100,
        gap: 10,
        min_text: 50,
    };
    assert_eq!(
        window_tag_wrap_start(&says, true, measure(), || 60),
        Some(1)
    );
    assert_eq!(window_tag_wrap_start(&says, true, measure(), || 20), None);
    assert_eq!(
        window_tag_wrap_start(&says, false, measure(), || panic!(
            "wide row measures no compact split"
        )),
        None
    );
}

#[test]
fn feedback_and_question_actions_go_to_their_declared_slots() {
    assert_eq!(
        child_slot(
            SlotContainer::Alert,
            Region::Content,
            NodeKind::Button,
            false
        ),
        Slot::Footer
    );
    assert_eq!(
        child_slot(
            SlotContainer::Row,
            Region::Content,
            NodeKind::Feedback,
            false
        ),
        Slot::Below
    );
    assert_eq!(
        child_slot(SlotContainer::Row, Region::Content, NodeKind::Note, false),
        Slot::UnderTitle
    );
    assert_eq!(
        child_slot(SlotContainer::Row, Region::Content, NodeKind::Info, true),
        Slot::BeforeTitle
    );
    assert_eq!(
        child_slot(SlotContainer::Shell, Region::Overlay, NodeKind::Info, false),
        Slot::Overlay
    );
    assert_eq!(
        child_slot(
            SlotContainer::Ordinary,
            Region::Content,
            NodeKind::Info,
            false
        ),
        Slot::Content
    );
}

/// The table supplies Section, Related, Row, Heading, Tight and ListRowGap spacing; every control
/// size and text role; and GroupTitleBand, ParagraphMaxWidth, MinTextWidth and RadioTitleInset
/// metrics. Other names resolve to zero.
pub(super) struct Table;

impl TranslationTable for Table {
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            Spacing::Section => 20,
            Spacing::Related | Spacing::Row => 8,
            Spacing::Heading => 6,
            Spacing::Tight => 4,
            Spacing::ListRowGap => 3,
            _ => 0,
        }
    }

    fn control_size(&self, _: ControlSize) -> u32 {
        10
    }

    fn text(&self, _: Text) -> u32 {
        0
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::GroupTitleBand => 40,
            Measure::ParagraphMaxWidth => 6,
            Measure::MinTextWidth => 30,
            Measure::RadioTitleInset => 26,
            _ => 0,
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(crate::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(crate::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: crate::toolkit::layout::ShellFrame) -> u32 {
        match role {
            crate::toolkit::layout::ShellFrame::PageBlock => 22,
            crate::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(crate::toolkit::names::Spacing::Tight)
            }
            crate::toolkit::layout::ShellFrame::SelectorMargin
            | crate::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// Three 10 by 10 leaves named `a`, `b` and `c` in a flow along `axis`, with `gap` between
/// them; the child at `index` carries `lead`.
fn flow(axis: Axis, gap: Option<Spacing>, lead: (usize, Option<Spacing>)) -> Vec<Frame> {
    let root_id = NodeId::root(Surface::Preferences);
    let children = ["a", "b", "c"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let mut node = TreeNode::new(root_id.child(name), NodeKind::Button);
            node.layout.size = SizeRule::Control(ControlSize::Regular);
            node.layout.lead = (index == lead.0).then_some(lead.1).flatten();
            node
        })
        .collect();
    let mut root = TreeNode::new(root_id, NodeKind::Group);
    root.layout.axis = axis;
    root.layout.gap = gap;
    root.children = children;
    solve_tree(root)
}

/// The frames of `root` in a 200 by 200 viewport, every leaf measuring 10 by 10.
fn solve_tree(root: TreeNode) -> Vec<Frame> {
    solve_tree_in(root, Direction::Ltr)
}

/// The frames of `root` in a 200 by 200 viewport laid out in `direction`.
fn solve_tree_in(root: TreeNode, direction: Direction) -> Vec<Frame> {
    let tree = Tree::new(root).expect("tree of unique ids");
    solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        direction,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    )
}

fn origin(frames: &[Frame], name: &'static str) -> (u32, u32) {
    let id = NodeId::root(Surface::Preferences).child(name);
    let frame = frames
        .iter()
        .find(|frame| frame.id == id)
        .expect("a frame for each child");
    (frame.rect.x, frame.rect.y)
}

/// The words of a reason wrap in the room after the sign of its severity, on every system.
#[test]
fn the_words_of_a_reason_stand_after_the_sign_of_its_severity() {
    use crate::toolkit::component::{Level, Symbol};
    let sign = Table.metric(Measure::IconSide) + Table.spacing(Spacing::Tight);
    assert!(sign > 0);
    let words_in = |symbol: Option<Symbol>| {
        let id = NodeId::root(Surface::Preferences);
        let mut line = TreeNode::new(id.child("reason"), NodeKind::Note);
        line.symbol = symbol;
        let tree = Tree::new(TreeNode::new(id, NodeKind::Group).with_child(line)).expect("a tree");
        let room = std::cell::Cell::new(0);
        solve(
            &tree,
            &Table,
            Viewport {
                size: Size {
                    width: 200,
                    height: 200,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, width| {
                if node.kind == NodeKind::Note {
                    room.set(room.get().max(width.min(200)));
                }
                Size {
                    width: width.min(200),
                    height: 10,
                }
            },
        );
        room.get()
    };
    let plain = words_in(None);
    assert_eq!(words_in(Some(Symbol::Warning)) + sign, plain);
    assert_eq!(words_in(Some(Symbol::Level(Level::Failure))) + sign, plain);
}

#[test]
fn lead_replaces_the_gap_before_its_child_vertically() {
    let frames = flow(
        Axis::Vertical,
        Some(Spacing::Related),
        (2, Some(Spacing::Section)),
    );

    assert_eq!(origin(&frames, "a"), (0, 0));
    assert_eq!(origin(&frames, "b"), (0, 18));
    assert_eq!(origin(&frames, "c"), (0, 48));
}

#[test]
fn children_without_lead_keep_the_container_gap() {
    let frames = flow(Axis::Vertical, Some(Spacing::Related), (2, None));

    assert_eq!(origin(&frames, "c"), (0, 36));
}

#[test]
fn a_right_to_left_direction_mirrors_every_frame_in_the_viewport() {
    let build = || {
        let root_id = NodeId::root(Surface::Preferences);
        let children: Vec<TreeNode> = ["a", "b"]
            .into_iter()
            .map(|name| {
                let mut node = TreeNode::new(root_id.child(name), NodeKind::Button);
                node.layout.size = SizeRule::Control(ControlSize::Regular);
                node
            })
            .collect();
        let mut root = TreeNode::new(root_id, NodeKind::Group);
        root.layout.axis = Axis::Horizontal;
        root.children = children;
        root
    };

    let ltr = solve_tree_in(build(), Direction::Ltr);
    let rtl = solve_tree_in(build(), Direction::Rtl);

    assert!(
        ltr.iter().any(|frame| frame.rect.x == 0),
        "the flow starts at the left edge"
    );
    for frame in &ltr {
        let mirrored = rtl
            .iter()
            .find(|other| other.id == frame.id)
            .expect("a frame for each node");
        assert_eq!(mirrored.rect.y, frame.rect.y, "{:?}", frame.id);
        assert_eq!(mirrored.rect.x, 200 - frame.rect.right(), "{:?}", frame.id);
    }
}

#[test]
fn a_button_keeps_its_own_width_in_a_stretching_flow() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(TreeNode::new(root_id.child("a"), NodeKind::Button))
        .with_child(TreeNode::new(root_id.child("b"), NodeKind::Info));
    root.layout.axis = Axis::Vertical;
    root.layout.align = Align::Stretch;
    let frames = solve_tree(root);
    let width = |name| {
        frames
            .iter()
            .find(|frame| frame.id == root_id.child(name))
            .map(|frame| frame.rect.width)
    };
    assert_eq!((width("a"), width("b")), (Some(10), Some(200)));
}

/// The numbers under a slider stand under its steps, so equal parts of a room that does not divide
/// evenly start where an exact share would put them, and the last child ends at the edge.
#[test]
fn equal_parts_stay_in_place_when_the_room_does_not_divide_evenly() {
    let root_id = NodeId::root(Surface::Preferences);
    let names = ["a", "b", "c", "d", "e", "f", "last"];
    let mut root =
        TreeNode::new(root_id.clone(), NodeKind::Group).with_children(names.map(|name| {
            let mut node = TreeNode::new(root_id.child(name), NodeKind::Info);
            node.layout.size = if name == "last" {
                SizeRule::Intrinsic
            } else {
                SizeRule::Fill
            };
            node
        }));
    root.layout.axis = Axis::Horizontal;
    root.layout.gap = None;
    let frames = solve_tree(root);
    for (index, name) in names.into_iter().enumerate() {
        let (x, exact) = (
            f64::from(origin(&frames, name).0),
            index as f64 * 190.0 / 6.0,
        );
        assert!(
            (x - exact).abs() < 1.0,
            "{name} starts at {x}, not at {exact}"
        );
    }
}

#[test]
fn a_part_of_a_wrapping_line_takes_what_the_line_leaves() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut entry = TreeNode::new(root_id.child("a"), NodeKind::TextField);
    entry.layout.size = SizeRule::Fill;
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(entry)
        .with_child(TreeNode::new(root_id.child("b"), NodeKind::Button));
    root.layout.axis = Axis::Horizontal;
    root.layout.wrap = true;
    root.layout.gap = Some(Spacing::Related);
    let frames = solve_tree(root);
    let width = |name| {
        frames
            .iter()
            .find(|frame| frame.id == root_id.child(name))
            .map(|frame| frame.rect.width)
    };
    // `input { flex: 1 }` beside its button: 200 less the button (10) and the gap (8).
    assert_eq!((width("a"), width("b")), (Some(182), Some(10)));
}

#[test]
fn a_wrap_row_keeps_one_line_wide_and_gives_a_full_span_child_the_second_when_compact() {
    let run = |compact| {
        let root_id = NodeId::root(Surface::Preferences);
        let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
            .with_child(TreeNode::new(root_id.child("a"), NodeKind::Info))
            .with_child(TreeNode::new(root_id.child("b"), NodeKind::Info))
            .with_child(TreeNode::new(root_id.child("c"), NodeKind::Group));
        root.layout.axis = Axis::Horizontal;
        root.layout.compact = Compact::Wrap;
        root.children[2].layout.span_compact = Span::Full;
        solve(
            &Tree::new(root).expect("unique ids"),
            &Table,
            Viewport {
                size: Size {
                    width: 200,
                    height: 200,
                },
                compact,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, _| Size {
                width: 10,
                height: 10,
            },
        )
    };
    let wide = run(false);
    assert_eq!(
        [
            origin(&wide, "a").1,
            origin(&wide, "b").1,
            origin(&wide, "c").1
        ],
        [0, 0, 0]
    );
    let narrow = run(true);
    assert_eq!(origin(&narrow, "a").1, origin(&narrow, "b").1);
    assert!(origin(&narrow, "c").1 > origin(&narrow, "a").1);
    assert_eq!(origin(&narrow, "c").0, 0);
}

#[test]
fn a_stacked_banner_keeps_its_text_beside_the_glyph_and_action_at_the_edge() {
    use crate::toolkit::component::Symbol;

    let id = NodeId::root(Surface::Preferences);
    let mut banner = TreeNode::new(id.clone(), NodeKind::Banner)
        .with_symbol(Symbol::Warning)
        .with_child(TreeNode::new(id.child("text"), NodeKind::Note))
        .with_child(TreeNode::new(id.child("action"), NodeKind::Button));
    banner.layout.axis = Axis::Horizontal;
    banner.layout.compact = Compact::Stack;
    banner.layout.gap = Some(Spacing::Related);
    banner.layout.pad = None;
    assert!(placed_layout(&banner, 0, true).beside_symbol);
    assert!(!placed_layout(&banner, 1, true).beside_symbol);
    assert!(!placed_layout(&banner, 0, false).beside_symbol);
    let frames = solve(
        &Tree::new(banner).expect("unique ids"),
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    );
    assert_eq!(origin(&frames, "text").0, 8);
    assert_eq!(
        frames
            .iter()
            .find(|frame| frame.id == id.child("text"))
            .unwrap()
            .rect
            .width,
        192
    );
    assert_eq!(origin(&frames, "action").0, 0);
}

#[test]
fn a_note_stands_in_by_the_control_that_holds_or_describes_it() {
    let root_id = NodeId::root(Surface::Preferences);
    let help = root_id.child("help");
    let radio = TreeNode::new(root_id.child("radio"), NodeKind::Radio);
    let option = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(radio.clone().with_described_by([help.clone()]))
        .with_child(TreeNode::new(help.clone(), NodeKind::Note))
        .with_child(TreeNode::new(root_id.child("after"), NodeKind::Note));
    let held = radio.with_child(TreeNode::new(help, NodeKind::Note));
    let inset = Some(Measure::RadioTitleInset);
    assert_eq!(placed_layout(&option, 1, false).note_inset, inset);
    // A line after the radios that no radio names keeps the start of the card.
    assert_eq!(placed_layout(&option, 2, false).note_inset, None);
    assert_eq!(placed_layout(&held, 0, false).note_inset, inset);
}

#[test]
fn the_solver_stands_a_radio_note_in_by_the_inset_and_narrows_it() {
    let root_id = NodeId::root(Surface::Preferences);
    let help = root_id.child("help");
    let radio =
        TreeNode::new(root_id.child("radio"), NodeKind::Radio).with_described_by([help.clone()]);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(radio)
        .with_child(TreeNode::new(help, NodeKind::Note))
        .with_child(TreeNode::new(root_id.child("after"), NodeKind::Note));
    root.layout.axis = Axis::Vertical;
    let frames = solve_tree(root);
    let rect = |name: &'static str| {
        let id = root_id.child(name);
        frames.iter().find(|frame| frame.id == id).unwrap().rect
    };
    assert_eq!((rect("radio").x, rect("help").x), (0, 26));
    assert_eq!(rect("help").right(), rect("radio").right());
    // A line that no radio names keeps the start of the card.
    assert_eq!(rect("after").x, 0);
}

#[test]
fn lead_on_the_first_child_is_ignored() {
    let frames = flow(
        Axis::Vertical,
        Some(Spacing::Related),
        (0, Some(Spacing::Section)),
    );

    assert_eq!(origin(&frames, "a"), (0, 0));
    assert_eq!(origin(&frames, "b"), (0, 18));
}

#[test]
fn lead_on_the_first_child_of_a_titled_group_stands_under_the_title() {
    let mut a = leaf("a", NodeKind::Button);
    a.layout.size = SizeRule::Control(ControlSize::Regular);
    a.layout.lead = Some(Spacing::Section);
    let mut titled = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Group)
        .with_text(crate::toolkit::component::TextRef::verbatim("title"))
        .with_child(a);
    titled.layout.axis = Axis::Vertical;

    // The title band (40) and then the lead (20), as `space_before` tells a toolkit.
    assert_eq!(origin(&solve_tree(titled), "a"), (0, 60));
}

#[test]
fn lead_replaces_the_gap_before_its_child_horizontally() {
    let frames = flow(
        Axis::Horizontal,
        Some(Spacing::Related),
        (1, Some(Spacing::Section)),
    );

    assert_eq!(origin(&frames, "a"), (0, 0));
    assert_eq!(origin(&frames, "b"), (30, 0));
    assert_eq!(origin(&frames, "c"), (48, 0));
}

#[test]
fn the_buttons_a_line_ends_stand_against_its_end_as_one_run() {
    let root_id = NodeId::root(Surface::Preferences);
    let leaf = |name: &'static str, kind| {
        let mut node = TreeNode::new(root_id.child(name), kind);
        node.layout.size = SizeRule::Control(ControlSize::Regular);
        node
    };
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group);
    root.layout.axis = Axis::Horizontal;
    root.layout.gap = Some(Spacing::Related);
    root.layout.buttons = Some(Align::End);
    root.children = vec![
        leaf("a", NodeKind::Note),
        leaf("b", NodeKind::Button),
        leaf("c", NodeKind::Button),
    ];
    let frames = solve_tree(root);

    // The text keeps the start; the two buttons and the gap between them end at 200.
    assert_eq!(origin(&frames, "a"), (0, 0));
    assert_eq!(origin(&frames, "b"), (172, 0));
    assert_eq!(origin(&frames, "c"), (190, 0));
}

#[test]
fn the_tight_breakpoint_sits_under_the_compact_one() {
    let spec = WindowSpec::PREFERENCES;
    assert!(spec.tight_width() < spec.compact_width());
}

/// A viewport 200 square, and 10 by 10 for every leaf.
fn place(root: TreeNode) -> Vec<Frame> {
    let tree = Tree::new(root).expect("tree of unique ids");
    solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    )
}

fn rect(frames: &[Frame], id: &NodeId) -> Rect {
    frames
        .iter()
        .find(|frame| frame.id == *id)
        .expect("a frame for the node")
        .rect
}

/// A group `group` of two buttons `a` and `b`, with the group's title when `titled`.
fn group_of_rows(titled: bool) -> (TreeNode, NodeId, NodeId, NodeId) {
    let group = NodeId::root(Surface::Preferences).child("group");
    let (a, b) = (group.child("a"), group.child("b"));
    let button = |id: &NodeId| {
        let mut node = TreeNode::new(id.clone(), NodeKind::Button);
        node.layout.size = SizeRule::Control(ControlSize::Regular);
        node
    };
    let mut node = TreeNode::new(group.clone(), NodeKind::Group)
        .with_child(button(&a))
        .with_child(button(&b));
    if titled {
        node = node.with_text(crate::toolkit::component::TextRef::new(
            tessera_i18n::ids::UI_SECTION_SCOPE,
        ));
    }
    (node, group, a, b)
}

#[test]
fn a_titled_group_leaves_a_band_for_its_title_above_its_rows() {
    let (node, group, a, _) = group_of_rows(true);
    let frames = place(node);

    assert_eq!(rect(&frames, &group).y, 0);
    // The title band (40) and the heading gap (6) the first row stands under the title.
    assert_eq!(rect(&frames, &a).y, 46);
}

#[test]
fn a_group_without_a_title_has_no_band() {
    let (node, _, a, _) = group_of_rows(false);

    assert_eq!(rect(&place(node), &a).y, 0);
}

#[test]
fn the_rows_of_a_group_are_a_boxed_list_apart_by_the_name_of_its_table() {
    let (node, _, a, b) = group_of_rows(false);
    let frames = place(node);

    let first = rect(&frames, &a);
    assert_eq!(rect(&frames, &b).y, first.y + first.height + 3);
}

#[test]
fn a_card_sits_inside_its_margin_and_its_children_inside_the_card() {
    let drawn = crate::toolkit::drawn::DrawnValues::DEFAULT.card;
    let margin = drawn.margin;
    let page = NodeId::root(Surface::Preferences);
    let (card, inside) = (page.child("card"), page.child("card").child("inside"));
    let mut leaf = TreeNode::new(inside.clone(), NodeKind::TextField);
    leaf.layout.size = SizeRule::Control(ControlSize::Regular);
    let root = TreeNode::new(page, NodeKind::Window)
        .with_child(TreeNode::new(card.clone(), NodeKind::Card).with_child(leaf));
    let frames = place(root);

    let card = rect(&frames, &card);
    assert_eq!((card.x, card.y), (margin, margin));
    assert_eq!(card.width, 200 - 2 * margin);
    // The padding the libraries draw (inline at the sides, block above and below) is inside it.
    let inside = rect(&frames, &inside);
    assert_eq!(
        (inside.x, inside.y),
        (margin + drawn.padding_inline, margin + drawn.padding_block)
    );
    assert_eq!(inside.width, card.width - 2 * drawn.padding_inline);
}

#[test]
fn a_row_with_its_own_title_places_its_part_after_the_room_of_the_title() {
    let page = NodeId::root(Surface::Preferences);
    let (row, part) = (page.child("row"), page.child("row").child("part"));
    let mut control = TreeNode::new(part.clone(), NodeKind::Button);
    control.layout.size = SizeRule::Control(ControlSize::Regular);
    let titled = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(crate::toolkit::component::TextRef::new(
            tessera_i18n::ids::UI_SECTION_SCOPE,
        ))
        .with_child(control.clone());
    let bare = TreeNode::new(row.clone(), NodeKind::ListRow).with_child(control);
    let place_in = |row: TreeNode| {
        let root = TreeNode::new(page.clone(), NodeKind::Window).with_child(row);
        place(root)
    };

    let frames = place_in(titled);
    let pad = DrawnValues::list_row().padding.inline;
    // The part trails at the row's end, inside the side pad, and never nearer the start
    // than the room of the title.
    let (row_frame, part_frame) = (rect(&frames, &row), rect(&frames, &part));
    assert_eq!(
        part_frame.x + part_frame.width,
        row_frame.x + row_frame.width - pad
    );
    assert!(part_frame.x >= row_frame.x + 30);
    let frames = place_in(bare);
    assert_eq!(rect(&frames, &part).x, rect(&frames, &row).x + pad);
}

#[test]
fn a_titled_row_leaves_its_gap_between_the_title_and_a_part_as_wide_as_the_room() {
    let page = NodeId::root(Surface::Preferences);
    let (row, part) = (page.child("row"), page.child("row").child("part"));
    let titled = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(crate::toolkit::component::TextRef::new(
            tessera_i18n::ids::UI_SECTION_SCOPE,
        ))
        .with_child(TreeNode::new(part.clone(), NodeKind::Number));
    let root = TreeNode::new(page, NodeKind::Window).with_child(titled);
    let tree = Tree::new(root).expect("tree of unique ids");
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 190,
            height: 10,
        },
    );
    // The side pad, then the title keeps 30, the row's gap is 8.
    let pad = DrawnValues::list_row().padding.inline;
    assert_eq!(rect(&frames, &part).x, rect(&frames, &row).x + pad + 38);
}

/// The table of `Table`, but a body line is 12 high.
struct Lined;

impl TranslationTable for Lined {
    fn spacing(&self, name: Spacing) -> u32 {
        Table.spacing(name)
    }

    fn control_size(&self, size: ControlSize) -> u32 {
        Table.control_size(size)
    }

    fn text(&self, name: Text) -> u32 {
        if name == Text::Body { 12 } else { 0 }
    }

    fn metric(&self, name: Measure) -> u32 {
        Table.metric(name)
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(crate::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(crate::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: crate::toolkit::layout::ShellFrame) -> u32 {
        match role {
            crate::toolkit::layout::ShellFrame::PageBlock => 22,
            crate::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(crate::toolkit::names::Spacing::Tight)
            }
            crate::toolkit::layout::ShellFrame::SelectorMargin
            | crate::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

#[test]
fn the_description_of_a_row_sits_under_its_title_and_the_control_trails() {
    let page = NodeId::root(Surface::Preferences);
    let row = page.child("row");
    let (description, control) = (row.child("description"), row.child("control"));
    let mut button = TreeNode::new(control.clone(), NodeKind::Button);
    button.layout.size = SizeRule::Control(ControlSize::Regular);
    let titled = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(crate::toolkit::component::TextRef::new(
            tessera_i18n::ids::UI_SECTION_SCOPE,
        ))
        .with_child(TreeNode::new(description.clone(), NodeKind::Note))
        .with_child(button);
    let tree = Tree::new(TreeNode::new(page, NodeKind::Window).with_child(titled))
        .expect("tree of unique ids");
    let frames = solve(
        &tree,
        &Lined,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: if node.kind == NodeKind::Note { 120 } else { 10 }.min(limit),
            height: 10,
        },
    );

    let (row, note, control) = (
        rect(&frames, &row),
        rect(&frames, &description),
        rect(&frames, &control),
    );
    let pad = DrawnValues::list_row().padding;
    // The line of the title is above the description, which starts where the title does.
    assert_eq!(
        (note.x, note.y),
        (row.x + pad.inline, row.y + pad.block + 12)
    );
    // The control is at the end of the row, inside the side pad, centred on the height of
    // the two lines, and the description ends before it.
    assert_eq!(control.x + control.width, row.x + row.width - pad.inline);
    assert_eq!(control.y, row.y + (row.height - control.height) / 2);
    assert!(note.x + note.width <= control.x);
    assert_eq!(row.height, pad.block + 12 + note.height + pad.block);
}

#[test]
fn a_banner_sits_inside_the_margin_of_its_drawn_values() {
    let margin = crate::toolkit::drawn::DrawnValues::DEFAULT.banner.margin;
    let page = NodeId::root(Surface::Preferences);
    let banner = page.child("banner");
    let root = TreeNode::new(page, NodeKind::Window)
        .with_child(TreeNode::new(banner.clone(), NodeKind::Banner));
    let frames = place(root);

    let banner = rect(&frames, &banner);
    assert_eq!((banner.x, banner.y), (margin, margin));
    assert_eq!(banner.width, 200 - 2 * margin);
}

#[test]
fn a_preview_is_never_wider_than_the_width_it_is_capped_at() {
    use crate::toolkit::component::PreviewFrame;
    let page = NodeId::root(Surface::Preferences);
    let picture = page.child("picture");
    let frame = PreviewFrame {
        layout: None,
        aspect: 0.5,
        cap_width: Some(60.0),
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    let root = TreeNode::new(page, NodeKind::Window)
        .with_child(TreeNode::new(picture.clone(), NodeKind::Preview).with_preview(frame));

    assert_eq!(rect(&place(root), &picture).width, 60);
}

#[test]
fn a_child_that_names_a_max_width_stops_there_though_its_flow_stretches_it() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut capped = TreeNode::new(root_id.child("capped"), NodeKind::Note);
    capped.layout.max_width = Some(Measure::ParagraphMaxWidth);
    let free = TreeNode::new(root_id.child("free"), NodeKind::Note);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group);
    root.layout.align = Align::Stretch;
    root.children = vec![capped, free];
    let tree = Tree::new(root).expect("tree of unique ids");
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 50.min(limit),
            height: 10,
        },
    );
    let width = |name: &'static str| {
        frames
            .iter()
            .find(|frame| frame.id == root_id.child(name))
            .expect("a frame for each child")
            .rect
            .width
    };
    assert_eq!(width("capped"), 6);
    assert_eq!(width("free"), 200);
}

#[test]
fn flow_lines_break_where_the_next_child_no_longer_fits() {
    assert_eq!(
        flow_lines(&[40, 40, 40], 100, |_| 10, |_| false),
        [0..2, 2..3]
    );
    // The line is exactly full at 90: a child that fits to the last pixel stays on it.
    assert_eq!(
        flow_lines(&[40, 40, 40], 90, |_| 10, |_| false),
        [0..2, 2..3]
    );
    assert_eq!(
        flow_lines(&[40, 40, 40], 89, |_| 10, |_| false),
        [0..1, 1..2, 2..3]
    );
}

#[test]
fn flow_lines_use_the_lead_of_the_child_that_would_join_the_line() {
    let lead = |index| if index == 1 { 30 } else { 5 };
    assert_eq!(
        flow_lines(&[40, 40, 10], 100, lead, |_| false),
        [0..1, 1..3]
    );
}

#[test]
fn flow_lines_take_a_child_that_keeps_with_the_previous_one_to_the_next_line() {
    // The third child does not fit; the second, which it keeps with, goes down with it.
    let joined = |index| index == 2;
    assert_eq!(flow_lines(&[40, 40, 40], 100, |_| 10, joined), [0..1, 1..3]);
    // Nothing before the pair to leave behind: it stays on the line, past the room.
    let pair = flow_lines(&[60, 60], 100, |_| 10, |index| index == 1);
    assert_eq!(pair.len(), 1);
    assert_eq!(pair[0], 0..2);
}

#[test]
fn the_widest_kept_run_counts_the_leads_inside_it_and_no_run_of_one() {
    let widths = [90, 30, 10, 10, 20, 20];
    let kept =
        |joined: &'static [usize]| widest_kept_run(&widths, |_| 5, |index| joined.contains(&index));
    assert_eq!(kept(&[2, 3, 5]), 30 + 10 + 10 + 2 * 5);
    assert_eq!(kept(&[1]), 90 + 5 + 30);
    assert_eq!(kept(&[]), 0);
}

/// Red when a part that fills its wrapping row parts a run it keeps together, instead of the row
/// moving what follows to the next line.
#[test]
fn a_kept_run_moves_the_next_part_of_the_row_to_another_line() {
    let row_id = NodeId::root(Surface::Preferences);
    let keys_id = row_id.child("keys");
    let key = |name: &'static str, joined: bool| {
        let mut key = TreeNode::new(keys_id.child(name), NodeKind::Info);
        key.layout.keeps_with_previous = joined;
        key.layout.can_break_before = joined;
        key
    };
    let wrapping = LayoutSpec {
        axis: Axis::Horizontal,
        wrap: true,
        gap: None,
        size: SizeRule::Fill,
        ..LayoutSpec::of(NodeKind::Group)
    };
    let keys = TreeNode::new(keys_id.clone(), NodeKind::Group)
        .with_layout(wrapping)
        .with_child(key("first", false))
        .with_child(key("second", true));
    let link = TreeNode::new(row_id.child("link"), NodeKind::Info);
    let row = TreeNode::new(row_id.clone(), NodeKind::Group)
        .with_layout(wrapping)
        .with_child(keys)
        .with_child(link);
    // Two parts fit in the 200 of the window, three do not.
    let frames = solve_measured(row, |_, _| Size {
        width: 80,
        height: 20,
    });
    let first = rect(&frames, &keys_id.child("first"));
    let second = rect(&frames, &keys_id.child("second"));
    let link = rect(&frames, &row_id.child("link"));
    assert_eq!(first.y, second.y, "the run stands on one line");
    assert!(link.y >= first.y + first.height, "{link:?} under {first:?}");
}

#[test]
fn flow_break_points_need_an_oversized_run_and_a_declared_start() {
    let widths = [30, 10, 30, 10, 30];
    let joined = |index| index > 0;
    let can_break_before = |index| index == 2 || index == 4;
    assert_eq!(
        flow_break_points(&widths, 80, |_| 0, joined, can_break_before),
        [2, 4]
    );
    assert_eq!(
        flow_break_points(
            &widths[..3],
            70,
            |_| 0,
            |index| index > 0,
            |index| index == 2
        ),
        Vec::<usize>::new()
    );
}

#[test]
fn flow_lines_keep_fit_groups_whole_and_break_oversized_groups_at_declared_starts() {
    let fits = flow_lines_with_breaks(
        &[20, 30, 10, 30],
        70,
        |_| 0,
        |index| index > 1,
        |index| index == 3,
    );
    assert_eq!(fits, [0..1, 1..4]);

    let oversized = flow_lines_with_breaks(
        &[10, 20, 10, 20, 10, 20],
        70,
        |_| 0,
        |index| index > 1,
        |index| index == 3 || index == 5,
    );
    assert_eq!(oversized, [0..1, 1..5, 5..6]);
}

#[test]
fn the_reorder_chord_crosses_the_line_as_one_at_the_fit_boundary() {
    let drawn = DrawnValues::DEFAULT;
    let hint = container_form(
        &LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            wrap: true,
            gap: None,
            ..LayoutSpec::of(NodeKind::Group)
        },
        Look::Plain,
        false,
        &drawn,
    );
    let mut cards = [FlowCard {
        kind: NodeKind::Info,
        layout: LayoutSpec::of(NodeKind::Info),
    }; 7];
    cards[1].layout.inline_run = true;
    let spec = FlowCards {
        hint,
        cards: &cards,
        margin: 0,
        grid: None,
    };
    let frames = |width| {
        flow_frames_with_chord(
            spec,
            &Table,
            &drawn,
            width,
            |index, _| Size {
                width: [70, 24, 14, 24, 26, 24, 150][index],
                height: 20,
            },
            |_, _| None,
        )
    };
    let positions = |frames: Vec<Rect>| [1, 2, 3].map(|at| (frames[at].x, frames[at].y));
    assert_eq!(positions(frames(132)), [(70, 0), (94, 0), (108, 0)]);
    assert_eq!(positions(frames(131)), [(0, 20), (24, 20), (38, 20)]);
}

#[test]
fn a_child_that_keeps_with_the_previous_one_stands_beside_it_in_the_compact_stack() {
    let page = NodeId::root(Surface::Preferences);
    let row = page.child("row");
    let rects = |keeps: bool| {
        let leaf = |name: &'static str, kind| {
            let mut node = TreeNode::new(row.child(name), kind);
            node.layout.keeps_with_previous = name == "unit" && keeps;
            node
        };
        let list = TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_child(leaf("number", NodeKind::Number))
            .with_child(leaf("unit", NodeKind::Info))
            .with_child(leaf("next", NodeKind::Button));
        let tree = Tree::new(TreeNode::new(page.clone(), NodeKind::Window).with_child(list))
            .expect("tree of unique ids");
        let frames = solve(
            &tree,
            &Table,
            Viewport {
                size: Size {
                    width: 200,
                    height: 200,
                },
                compact: true,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, _| Size {
                width: 10,
                height: 10,
            },
        );
        let at = |name| rect(&frames, &row.child(name));
        [rect(&frames, &row), at("number"), at("unit"), at("next")]
    };

    let [list, number, unit, next] = rects(true);
    assert_eq!(unit.y, number.y, "the unit is on the line of the number");
    assert!(unit.x >= number.right(), "the unit follows the number");
    assert!(
        number.right() < list.right(),
        "the number leaves room for the unit"
    );
    assert!(unit.right() <= list.right(), "the unit stays in the row");
    assert!(
        next.y >= number.bottom(),
        "the next child is under the line"
    );

    let [_, number, unit, _] = rects(false);
    assert!(
        unit.y >= number.bottom(),
        "without the flag the unit is under the number"
    );
}

#[test]
fn a_chain_of_children_that_keep_together_shares_the_line_of_the_compact_stack() {
    let page = NodeId::root(Surface::Preferences);
    let row = page.child("row");
    let leaf = |name: &'static str| {
        let mut node = TreeNode::new(row.child(name), NodeKind::Info);
        node.layout.keeps_with_previous = name != "first";
        node
    };
    let list = TreeNode::new(row.clone(), NodeKind::ListRow).with_children([
        leaf("first"),
        leaf("second"),
        leaf("third"),
    ]);
    let tree = Tree::new(TreeNode::new(page, NodeKind::Window).with_child(list))
        .expect("tree of unique ids");
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: if node.id == row.child("first") {
                190
            } else {
                40
            }
            .min(limit),
            height: 10,
        },
    );
    let at = |name| rect(&frames, &row.child(name));
    let (list, first, second, third) =
        (rect(&frames, &row), at("first"), at("second"), at("third"));
    assert!(first.y == second.y && second.y == third.y, "one line");
    assert!(
        first.right() <= second.x && second.right() <= third.x,
        "in order, apart"
    );
    assert!(third.right() <= list.right(), "the last stays in the row");
    assert!(
        second.width == 40 && third.width == 40,
        "only the first gives up room: the others keep their width"
    );
}

#[test]
fn flow_lines_keep_a_child_wider_than_the_room_alone_on_its_line() {
    assert_eq!(flow_lines(&[150, 20], 100, |_| 0, |_| false), [0..1, 1..2]);
    assert!(flow_lines(&[], 100, |_| 0, |_| false).is_empty());
}

#[test]
fn a_grid_holds_as_many_tracks_as_fit_between_one_and_its_cap() {
    assert_eq!(grid_columns(100, 10, 40, 5, 9), 2, "110 / (40 + 10)");
    assert_eq!(grid_columns(0, 10, 40, 5, 9), 1, "never fewer than one");
    assert_eq!(
        grid_columns(1000, 10, 40, 3, 9),
        3,
        "never more than the cap"
    );
    assert_eq!(
        grid_columns(100, 0, 0, 4, 9),
        4,
        "a zero track still counts"
    );
}

#[test]
fn an_unbounded_grid_collapses_the_tracks_no_card_fills_and_a_capped_one_keeps_them() {
    assert_eq!(grid_columns(1000, 10, 40, u32::MAX, 2), 2);
    assert_eq!(grid_columns(1000, 10, 40, u32::MAX, 0), 1);
    assert_eq!(grid_columns(1000, 10, 40, 30, 2), 20);
}

fn space_in(parent: &TreeNode, index: usize) -> u32 {
    space_before(parent, index, &Table, &DrawnValues::DEFAULT, false)
}

fn leaf(name: &'static str, kind: NodeKind) -> TreeNode {
    TreeNode::new(NodeId::root(Surface::Preferences).child(name), kind)
}

fn group(titled: bool, children: Vec<TreeNode>) -> TreeNode {
    let group = leaf("group", NodeKind::Group).with_children(children);
    if titled {
        group.with_text(crate::toolkit::component::TextRef::verbatim("title"))
    } else {
        group
    }
}

#[test]
fn the_space_before_a_child_is_the_gap_of_its_parent_and_none_for_the_first() {
    let parent = group(
        false,
        vec![leaf("a", NodeKind::Button), leaf("b", NodeKind::Button)],
    );
    assert_eq!(space_in(&parent, 0), 0);
    assert_eq!(space_in(&parent, 1), 3);
    assert_eq!(space_in(&parent, 2), 0);
}

#[test]
fn the_lead_of_a_child_replaces_the_gap_of_its_parent() {
    let mut led = leaf("b", NodeKind::Button);
    led.layout.lead = Some(Spacing::Section);
    let parent = group(false, vec![leaf("a", NodeKind::Button), led]);
    assert_eq!(space_in(&parent, 1), 20);
}

#[test]
fn a_flush_node_keeps_no_margin_and_stands_a_heading_gap_under_a_title() {
    let flushed = |kind| {
        let mut node = leaf("f", kind);
        node.layout.flush = true;
        node
    };
    let drawn = DrawnValues::DEFAULT;
    assert!(drawn.card.margin > 0);
    for kind in [NodeKind::Card, NodeKind::List, NodeKind::Group] {
        assert_eq!(margin_of(&flushed(kind), &drawn), 0, "{kind:?}");
    }
    // Under the title of a group the flush node keeps the gap of a heading, whatever its kind...
    let titled = group(true, vec![flushed(NodeKind::List)]);
    assert_eq!(space_in(&titled, 0), 6);
    // ...and between two flush nodes there is the gap of the parent alone.
    let pair = group(
        false,
        vec![flushed(NodeKind::Card), flushed(NodeKind::Card)],
    );
    assert_eq!(space_in(&pair, 1), 3);
}

#[test]
fn the_margin_of_a_card_and_of_the_card_before_it_grow_the_space() {
    let margin = DrawnValues::DEFAULT.card.margin;
    assert!(margin > 0);
    let parent = group(
        false,
        vec![
            leaf("a", NodeKind::Card),
            leaf("b", NodeKind::Card),
            leaf("c", NodeKind::Button),
        ],
    );
    assert_eq!(space_in(&parent, 0), 0);
    assert_eq!(space_in(&parent, 1), 3 + 2 * margin);
    assert_eq!(space_in(&parent, 2), 3 + margin);
}

#[test]
fn the_first_child_under_a_title_keeps_the_heading_gap_and_its_margin() {
    let margin = DrawnValues::DEFAULT.card.margin;
    let card = group(
        true,
        vec![leaf("a", NodeKind::Card), leaf("b", NodeKind::Card)],
    );
    assert_eq!(space_in(&card, 0), 6 + margin);
    assert_eq!(space_in(&card, 1), 3 + 2 * margin);
    let plain = group(true, vec![leaf("a", NodeKind::Button)]);
    assert_eq!(space_in(&plain, 0), 6);
    assert_eq!(placed_layout(&plain, 0, false).lead, Some(Spacing::Heading));
    let untitled = group(false, vec![leaf("a", NodeKind::Button)]);
    assert_eq!(placed_layout(&untitled, 0, false).lead, None);
}

#[test]
fn a_help_line_under_a_title_stands_tight_and_in_like_the_title() {
    let mut titled = group(
        true,
        vec![leaf("hint", NodeKind::Note), leaf("note", NodeKind::Note)],
    );
    titled.layout.title_inset = Some(Spacing::HeadingIndent);
    assert_eq!(space_in(&titled, 0), 4);
    let first = placed_layout(&titled, 0, false);
    let second = placed_layout(&titled, 1, false);
    assert_eq!(first.lead, Some(Spacing::Tight));
    assert_eq!(second.lead, None);
    for help in [first, second] {
        assert_eq!(help.title_inset, Some(Spacing::HeadingIndent));
    }
    let mut untitled = titled.clone();
    untitled.text = None;
    assert_eq!(placed_layout(&untitled, 0, false).title_inset, None);
}

#[test]
fn an_overlay_has_no_space_before_it_and_does_not_count_as_a_sibling() {
    let mut overlay = leaf("o", NodeKind::Toast);
    overlay.layout.region = Region::Overlay;
    let parent = group(
        false,
        vec![
            leaf("a", NodeKind::Button),
            overlay,
            leaf("b", NodeKind::Button),
        ],
    );
    assert_eq!(space_in(&parent, 1), 0);
    assert_eq!(space_in(&parent, 2), 3);
}

fn screen(x: i32, y: i32, width: u32, height: u32) -> ScreenRect {
    ScreenRect::new(x, y, width, height).expect("not empty")
}

#[test]
fn a_hung_list_stands_under_its_field_wider_by_the_declared_measure() {
    let hang = Hang::Below {
        gap: Spacing::Related,
        wider: Measure::MinTextWidth,
    };
    let (origin, size) = hung_rect(hang, screen(10, 20, 100, 30), 70, &Table);
    assert_eq!(origin, Point::new(10, 20 + 30 + 8));
    assert_eq!(
        size,
        Size {
            width: 130,
            height: 70
        }
    );
}

#[test]
fn a_hung_bar_floats_over_the_bottom_of_its_page_inside_its_sides() {
    let hang = Hang::Bottom {
        gap: Spacing::Section,
        sides: Spacing::Related,
    };
    let (origin, size) = hung_rect(hang, screen(10, 20, 100, 300), 40, &Table);
    assert_eq!(origin, Point::new(10 + 8, 20 + 300 - 20 - 40));
    assert_eq!(
        size,
        Size {
            width: 100 - 16,
            height: 40
        }
    );
}

#[test]
fn a_bar_hung_over_the_bottom_reserves_its_height_and_gap_under_the_content() {
    let bottom = Hang::Bottom {
        gap: Spacing::Section,
        sides: Spacing::Related,
    };
    assert_eq!(hung_reserve(bottom, 40, &Table), 40 + 20);
    let below = Hang::Below {
        gap: Spacing::Related,
        wider: Measure::MinTextWidth,
    };
    assert_eq!(hung_reserve(below, 40, &Table), 0);
}

#[test]
fn a_notice_floated_at_the_foot_reserves_its_height_and_edge_gap() {
    let drawn = DrawnValues::DEFAULT;
    let gap = EdgeGap::Toast.distance(&drawn);
    assert_eq!(
        floated_reserve(Anchor::BottomCenter(EdgeGap::Toast), 40, &drawn),
        40 + gap
    );
    assert_eq!(floated_reserve(Anchor::Center, 40, &drawn), 0);
}

#[test]
fn compact_stack_declares_full_span() {
    for kind in [NodeKind::Number, NodeKind::Choice, NodeKind::Preview] {
        let layout = LayoutSpec::of(kind);
        assert_eq!(layout.span_in(true), Span::Full, "{kind:?} stacked");
        assert_eq!(layout.span_in(false), Span::Content, "{kind:?} wide");
    }
    assert_eq!(
        LayoutSpec::of(NodeKind::Button).span_in(true),
        Span::Content
    );
}

#[test]
fn a_row_title_is_medium_other_text_is_regular_and_both_wrap() {
    for kind in [NodeKind::ListRow, NodeKind::Header] {
        assert_eq!(LayoutSpec::of(kind).weight, Weight::Medium, "{kind:?}");
    }
    let row = LayoutSpec::of(NodeKind::ListRow);
    assert_eq!(row.lines, None);
    let note = LayoutSpec::of(NodeKind::Note);
    assert_eq!((note.weight, note.lines), (Weight::Regular, None));
}

#[test]
fn title_and_emphasis_weights_map_to_css_roles() {
    // 2.6 core roles: Medium titles (Qt Font.Medium) and Semibold emphasis (Qt Font.DemiBold).
    assert_eq!(Weight::Medium.css(), 500);
    assert_eq!(Weight::Semibold.css(), 600);
    assert_eq!(Weight::Heading.css(), 650);
}

#[test]
fn a_question_declares_the_gap_under_its_title_and_the_pad_of_its_window() {
    let question = LayoutSpec::of(NodeKind::Question);
    assert_eq!(question.title_gap, Some(Spacing::Heading));
    assert_eq!(question.gap, Some(Spacing::Related));
    assert_eq!(question.pad, Some(Spacing::Page));
    assert_eq!(question.buttons, Some(Align::End));
}

#[test]
fn the_box_of_a_number_ends_its_text_in_both_forms() {
    let number = LayoutSpec::of(NodeKind::Number);
    assert_eq!(number.text_align_in(false), Align::End);
    assert_eq!(number.text_align_in(true), Align::End);
}

#[test]
fn a_choice_is_at_most_a_popup_wide_keeps_its_widest_item_and_cuts_its_title() {
    let choice = LayoutSpec::of(NodeKind::Choice);
    assert_eq!(choice.size, SizeRule::AtMost(Measure::PopupMaxWidth));
    assert!(choice.keeps_widest);
    assert_eq!(choice.lines, Some(NonZeroU8::MIN));
    assert!(!LayoutSpec::of(NodeKind::Switch).keeps_widest);
}

#[test]
fn a_description_note_wraps_at_the_intro_characters() {
    let description = LayoutSpec::description();
    assert_eq!(description.wrap_at, Some(Measure::IntroChars));
    assert_eq!(description.text, Some(Text::Body));
}

#[test]
fn a_fold_header_declares_its_pads_the_summary_end_and_who_yields() {
    let header = LayoutSpec::of(NodeKind::Fold)
        .header
        .expect("a fold has a header");
    assert_eq!(header.pad_inline, Spacing::RowPadH);
    assert_eq!(header.pad_block, Spacing::ControlPadV);
    assert_eq!(header.summary_gap, Spacing::RowPadH);
    assert_eq!(header.arrow_gap, Spacing::Related);
    assert_eq!(header.summary_align, Align::End);
    assert_eq!(header.title, GiveWay::Late);
    assert_eq!(header.summary, GiveWay::Early);
    assert_eq!(LayoutSpec::of(NodeKind::Card).header, None);
}

#[test]
fn the_preferences_window_grows_in_height_only_and_opens_on_the_focused_output() {
    assert_eq!(WindowSpec::PREFERENCES.resize(), Resize::Vertical);
    assert_eq!(WindowSpec::PREFERENCES.opens_on(), Output::Focused);
}

#[test]
fn sheet_hangs_from_the_top_on_macos_only() {
    let sheet = LayoutSpec::of(NodeKind::Sheet);
    for design in crate::provider::Design::ALL {
        let expected = if *design == crate::provider::Design::MacOs {
            Anchor::TopCenter
        } else {
            Anchor::Center
        };
        assert_eq!(
            sheet_layout(&sheet, &DrawnValues::for_design(*design)).anchor,
            Some(expected)
        );
    }
}

#[test]
fn a_top_centred_overlay_hangs_from_the_top_of_its_owner() {
    let drawn = DrawnValues::DEFAULT;
    let owner = screen(100, 50, 400, 300);
    let origin = anchored_origin(
        Anchor::TopCenter,
        owner,
        None,
        Size {
            width: 200,
            height: 80,
        },
        &drawn,
    );
    assert_eq!(origin, Point::new(200, 50));
    assert_eq!(floated_reserve(Anchor::TopCenter, 40, &drawn), 0);
}

#[test]
fn a_row_with_no_description_is_one_line_high() {
    let id = NodeId::root(Surface::Preferences).child("row");
    let help = id.child("description");
    let plain = TreeNode::new(id.clone(), NodeKind::ListRow);
    let described = plain
        .clone()
        .with_child(TreeNode::new(help, NodeKind::Note));
    assert_eq!(
        row_size(&plain),
        SizeRule::AtLeast(Measure::SingleRowHeight)
    );
    assert_eq!(
        row_size(&described),
        SizeRule::AtLeast(Measure::DescribedRowHeight)
    );
}

/// The frame of a row that carries a description note of `lines` lines: the library measures
/// the note as a line per line of text, and the core measures the row from that content.
fn described_row(lines: usize) -> u32 {
    let id = NodeId::root(Surface::Preferences).child("row");
    let note = TreeNode::new(id.child("description"), NodeKind::Note).with_text(
        crate::toolkit::component::TextRef::verbatim("a".repeat(lines * 40)),
    );
    let mut row = TreeNode::new(id, NodeKind::ListRow).with_child(note);
    row.layout.size = SizeRule::AtLeast(Measure::DescribedRowHeight);
    let root = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Group).with_child(row);
    let tree = Tree::new(root).expect("tree of unique ids");
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, _| {
            let lines = node.text.as_ref().map_or(1, |text| {
                let text = text.resolve(&tessera_i18n::Localizer::with_locale("en"));
                text.len() / 40
            });
            Size {
                width: 10,
                height: 10 * u32::try_from(lines.max(1)).unwrap_or(1),
            }
        },
    );
    frames
        .iter()
        .find(|frame| frame.id == NodeId::root(Surface::Preferences).child("row"))
        .expect("a frame for the row")
        .rect
        .height
}

#[test]
fn a_described_row_is_taller_with_a_longer_note() {
    let one = described_row(1);
    let two = described_row(2);
    assert!(
        two > one,
        "a note of two lines is taller than a note of one: {two} against {one}"
    );
}

#[test]
fn a_radio_is_not_inset_by_the_inset_it_declares_for_its_line() {
    let root_id = NodeId::root(Surface::Preferences);
    let radio = TreeNode::new(root_id.child("radio"), NodeKind::Radio);
    let option = TreeNode::new(root_id, NodeKind::Group).with_child(radio);
    assert_eq!(placed_layout(&option, 0, false).note_inset, None);
}

#[test]
fn a_grid_with_fewer_cards_than_columns_measures_them_at_the_width_they_share() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(TreeNode::new(root_id.child("a"), NodeKind::Button))
        .with_child(TreeNode::new(root_id.child("b"), NodeKind::Button));
    root.layout.axis = Axis::Horizontal;
    root.layout.wrap = true;
    root.layout.grid = Some((Measure::MinTextWidth, u32::MAX));
    let tree = Tree::new(root).expect("tree of unique ids");
    let viewport = Viewport {
        size: Size {
            width: 200,
            height: 200,
        },
        compact: false,
    };
    // A leaf as tall as it is wide: 200 holds six columns of 30, but two cards fill the room
    // (`repeat(auto-fit, ..)`), about 100 wide each, and are as tall.
    let frames = solve(
        &tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, width| Size {
            width,
            height: width,
        },
    );
    let a = rect(&frames, &root_id.child("a"));
    assert_eq!(a.width, a.height);
    assert!(a.width > 90, "{a:?}");
}

/// A card whose text the library measures wider than the grid's named minimum takes a column
/// away: the core solves the columns the real text fits in, so every library follows it.
#[test]
fn a_grid_track_is_never_narrower_than_the_widest_card_the_library_measures() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group);
    for key in ["a", "b", "c", "d"] {
        root = root.with_child(TreeNode::new(root_id.child(key), NodeKind::Info));
    }
    root.layout.axis = Axis::Horizontal;
    root.layout.wrap = true;
    root.layout.grid = Some((Measure::MinTextWidth, 4));
    let tree = Tree::new(root).expect("tree of unique ids");
    // One word 70 wide, measured no wider than the room: 200 holds four tracks of the named
    // minimum, two of 70.
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 2000,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, room| Size {
            width: 70.min(room),
            height: 10,
        },
    );
    let a = rect(&frames, &root_id.child("a"));
    let c = rect(&frames, &root_id.child("c"));
    assert!(a.width >= 70, "{a:?}");
    assert!(c.y > a.y, "{a:?} {c:?}");
}

/// A health card leads its text with the glyph of its level: the text starts past the glyph
/// and the banner's gap after it, so a card measures the room its glyph takes.
#[test]
fn a_status_card_led_by_a_glyph_starts_its_text_past_the_glyph() {
    use crate::toolkit::component::{Look, Symbol};
    let start = |symbol: Option<Symbol>| {
        let root_id = NodeId::root(Surface::Preferences);
        let card_id = root_id.child("card");
        let mut card = TreeNode::new(card_id.clone(), NodeKind::Card)
            .with_look(Look::StatusBanner)
            .with_child(TreeNode::new(card_id.child("title"), NodeKind::Info));
        card.layout.pad = Some(Spacing::Related);
        if let Some(symbol) = symbol {
            card = card.with_symbol(symbol);
        }
        let tree = Tree::new(TreeNode::new(root_id, NodeKind::Group).with_child(card))
            .expect("tree of unique ids");
        let frames = solve(
            &tree,
            &Table,
            Viewport {
                size: Size {
                    width: 400,
                    height: 400,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, room| Size {
                width: 70.min(room),
                height: 10,
            },
        );
        rect(&frames, &card_id.child("title")).x - rect(&frames, &card_id).x
    };

    assert_eq!(
        start(Some(Symbol::StatusGranted)),
        start(None) + Table.metric(Measure::IconSide) + DrawnValues::DEFAULT.banner_icon_gap
    );
}

/// `repeat(auto-fit, minmax(least, 1fr))`: a card alone on the last line keeps the width of the
/// column it was measured at, so its content stays inside it.
#[test]
fn a_card_alone_on_the_last_grid_line_keeps_the_column_width() {
    let root_id = NodeId::root(Surface::Preferences);
    let card = |id: NodeId| {
        let mut card = TreeNode::new(id, NodeKind::Button);
        card.layout.size = SizeRule::AtLeast(Measure::AreaCardMinWidth);
        card
    };
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(card(root_id.child("a")))
        .with_child(card(root_id.child("b")))
        .with_child(card(root_id.child("c")));
    root.layout.axis = Axis::Horizontal;
    root.layout.wrap = true;
    root.layout.grid = Some((Measure::MinTextWidth, u32::MAX));
    root.layout.gap = Some(Spacing::Related);
    let tree = Tree::new(root).expect("tree of unique ids");
    // Room for two columns of 30 and a gap of 8, not three.
    let width = 83;
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width,
                height: 2000,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, width| Size {
            width,
            height: width,
        },
    );
    let a = rect(&frames, &root_id.child("a"));
    let c = rect(&frames, &root_id.child("c"));
    assert!(c.y > a.y, "{a:?} {c:?}");
    assert_eq!(c.width, a.width);
    assert_eq!(c.height, c.width);
}

/// A group's title is a name, not a label column: the pill that trails it keeps its own width
/// even where `MinTextWidth` of the title would leave it less.
#[test]
fn a_pill_beside_a_group_name_is_never_squeezed_by_the_title_floor() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_text(crate::toolkit::component::TextRef::verbatim("name"))
        .with_child(TreeNode::new(root_id.child("pill"), NodeKind::Info));
    root.layout.axis = Axis::Horizontal;
    root.layout.trail = true;
    let tree = Tree::new(root).expect("tree of unique ids");
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 100,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, width| Size {
            width: 80.min(width),
            height: 10,
        },
    );
    let pill = frames
        .iter()
        .find(|frame| frame.id == root_id.child("pill"))
        .expect("a frame for the pill");
    assert_eq!(pill.rect.width, 80);
}

/// `.sc-filter`: a field that fills a wrapping line starts at its least and takes the room the
/// tabs that wrapped under it leave, so it is as wide as its line.
#[test]
fn a_field_that_fills_a_wrapping_line_grows_to_the_line() {
    let root_id = NodeId::root(Surface::Preferences);
    let mut field = TreeNode::new(root_id.child("field"), NodeKind::TextField);
    field.layout.size = SizeRule::Fill;
    field.layout.min_width = Some(Measure::MinTextWidth);
    let mut root = TreeNode::new(root_id.clone(), NodeKind::Group)
        .with_child(field)
        .with_child(TreeNode::new(root_id.child("tabs"), NodeKind::Group));
    root.layout.axis = Axis::Horizontal;
    root.layout.wrap = true;
    let tree = Tree::new(root).expect("tree of unique ids");
    let solved = |width| {
        solve(
            &tree,
            &Table,
            Viewport {
                size: Size { width, height: 200 },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, _| Size {
                width: if node.id == root_id.child("tabs") {
                    120
                } else {
                    10
                },
                height: 10,
            },
        )
    };

    // The tabs do not fit beside the field: they wrap and the field fills its line.
    let narrow = solved(140);
    assert_eq!(rect(&narrow, &root_id.child("field")).width, 140);
    assert!(rect(&narrow, &root_id.child("tabs")).y > rect(&narrow, &root_id.child("field")).y);
    // They fit: both share the line and the field takes what the tabs leave.
    let wide = solved(300);
    assert_eq!(
        rect(&wide, &root_id.child("field")).y,
        rect(&wide, &root_id.child("tabs")).y
    );
    let (field, tabs) = (
        rect(&wide, &root_id.child("field")),
        rect(&wide, &root_id.child("tabs")),
    );
    assert_eq!(field.width + (tabs.x - field.right()) + tabs.width, 300);
}

/// [`Table`] with a one-line row lower than a row that holds a description.
struct RowTable;

impl TranslationTable for RowTable {
    fn spacing(&self, name: Spacing) -> u32 {
        Table.spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        Table.control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        Table.text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::MinRowHeight => 70,
            Measure::DescribedRowHeight => 60,
            Measure::SingleRowHeight => 50,
            _ => Table.metric(name),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(crate::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(crate::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: crate::toolkit::layout::ShellFrame) -> u32 {
        match role {
            crate::toolkit::layout::ShellFrame::PageBlock => 22,
            crate::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(crate::toolkit::names::Spacing::Tight)
            }
            crate::toolkit::layout::ShellFrame::SelectorMargin
            | crate::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

#[test]
fn the_solver_sizes_a_row_by_whether_a_description_stands_under_it() {
    let page = NodeId::root(Surface::Preferences).child("page");
    let row = |name: &'static str, described: bool| {
        let id = page.child(name);
        let row = TreeNode::new(id.clone(), NodeKind::ListRow);
        if described {
            row.with_child(TreeNode::new(id.child("description"), NodeKind::Note))
        } else {
            row
        }
    };
    let root = TreeNode::new(page.clone(), NodeKind::Group)
        .with_child(row("plain", false))
        .with_child(row("described", true));
    let tree = Tree::new(root).expect("tree of unique ids");
    let frames = solve(
        &tree,
        &RowTable,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    );
    let height = |name: &'static str| {
        frames
            .iter()
            .find(|frame| frame.id == page.child(name))
            .expect("the row has a frame")
            .rect
            .height
    };
    assert_eq!(height("plain"), 50);
    // The row that carries a description is as tall as the height the core declares for it:
    // the title's line and the note's line, with the row's insets.
    assert_eq!(height("described"), 60);
}

#[test]
fn providers_read_the_core_max_children_per_line() {
    let root = NodeId::root(Surface::Preferences);
    let node = TreeNode::new(root, NodeKind::Group).with_layout(LayoutSpec {
        max_children_per_line: Some(4),
        ..LayoutSpec::of(NodeKind::Group)
    });

    assert_eq!(
        container_hints(&node, false, &DrawnValues::DEFAULT).max_children_per_line,
        Some(4)
    );
}

#[test]
fn a_chrome_child_keeps_its_own_width_rule_in_a_vertical_parent() {
    let id = NodeId::root(Surface::Preferences);
    let mut sidebar = TreeNode::new(id.child("side"), NodeKind::Sidebar);
    sidebar.layout.region = Region::Sidebar;
    sidebar.layout.size = SizeRule::Metric(Measure::SidebarWidth);
    let mut content = TreeNode::new(id.child("c"), NodeKind::Choice);
    content.layout.size = SizeRule::AtMost(Measure::PopupMaxWidth);
    let mut parent = TreeNode::new(id, NodeKind::Group)
        .with_child(sidebar)
        .with_child(content);
    parent.layout.axis = Axis::Vertical;
    assert_eq!(
        placed_layout(&parent, 0, false).size,
        SizeRule::Metric(Measure::SidebarWidth)
    );
    assert_eq!(placed_layout(&parent, 1, false).size, SizeRule::Intrinsic);
}

/// The compact split is one column, in the order list, hint, card, with no cap on a column;
/// side by side it is two columns: the title and the list in the first, the hint and the card in
/// the second, no two parts on one cell.
#[test]
fn the_split_stacks_in_one_column_and_stands_in_two_beside() {
    let stacked = split_cells(true);
    assert_eq!(stacked.columns, 1);
    assert_eq!(stacked.max_width, None);
    let rows: Vec<u32> = [stacked.title, stacked.gallery, stacked.hint, stacked.detail]
        .iter()
        .map(|cell| {
            assert_eq!(cell.column, 0);
            cell.row
        })
        .collect();
    assert_eq!(rows, [0, 1, 2, 3]);

    let beside = split_cells(false);
    assert_eq!(beside.columns, 2);
    assert_eq!(beside.max_width, Some(SPLIT_COLUMN_WIDTH));
    assert_eq!((beside.title.column, beside.gallery.column), (0, 0));
    assert_eq!((beside.hint.column, beside.detail.column), (1, 1));
    assert_eq!(beside.title.row, beside.hint.row);
    assert!(beside.title.row < beside.gallery.row);
    assert_eq!(beside.gallery.row, beside.detail.row);
}

/// A line of "Where to use" is one column stacked, else the area and one cell per monitor.
#[test]
fn a_where_line_is_one_column_stacked_else_the_area_and_each_choice() {
    assert_eq!(where_line_columns(true, 3), 1);
    assert_eq!(where_line_columns(false, 3), 4);
    assert_eq!(where_line_columns(false, 0), 1);
}

/// The frames of `root` in a 200 by 200 viewport, each leaf measured by `measure`.
fn solve_measured(root: TreeNode, measure: impl Fn(&TreeNode, u32) -> Size) -> Vec<Frame> {
    let tree = Tree::new(root).expect("tree of unique ids");
    solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    )
}

#[test]
fn a_row_too_narrow_keeps_its_grip_and_shrinks_its_label() {
    let row_id = NodeId::root(Surface::Preferences);
    let mut row = TreeNode::new(row_id.clone(), NodeKind::Group);
    row.layout.axis = Axis::Horizontal;
    row.layout.gap = None;
    let mut label = TreeNode::new(row_id.child("label"), NodeKind::Note);
    label.layout.text = None;
    row.children = vec![
        TreeNode::new(row_id.child("grip"), NodeKind::Diagram),
        label,
    ];
    // 150 + 100 in 200: by width alone the grip, the wider part, would shrink.
    let frames = solve_measured(row, |node, limit| Size {
        width: limit.min(if node.kind == NodeKind::Diagram {
            150
        } else {
            100
        }),
        height: 10,
    });

    let grip = rect(&frames, &row_id.child("grip"));
    let label = rect(&frames, &row_id.child("label"));
    assert_eq!((grip.width, label.width), (150, 50), "{frames:?}");
}

#[test]
fn the_text_that_gives_way_early_is_measured_narrower_first() {
    let row_id = NodeId::root(Surface::Preferences);
    let mut row = TreeNode::new(row_id.clone(), NodeKind::Group);
    row.layout.axis = Axis::Horizontal;
    row.layout.gap = None;
    let mut early = TreeNode::new(row_id.child("early"), NodeKind::Note);
    early.layout.give_way = GiveWay::Early;
    let mut late = TreeNode::new(row_id.child("late"), NodeKind::Note);
    // Wider than the early one: by width alone it would give way first.
    late.layout.min_width = None;
    row.children = vec![late, early];
    let squeezed = std::cell::RefCell::new(Vec::new());
    let wide = |node: &TreeNode| {
        if node.id == row_id.child("late") {
            150
        } else {
            120
        }
    };
    solve_measured(row, |node, limit| {
        let natural = wide(node);
        if limit < natural {
            squeezed.borrow_mut().push(node.id.clone());
        }
        Size {
            width: limit.min(natural),
            height: 10 * natural.div_ceil(limit.clamp(1, natural)),
        }
    });

    assert_eq!(
        squeezed.borrow().first(),
        Some(&row_id.child("early")),
        "the early text is the first measured under its width"
    );
}

#[test]
fn parts_that_share_a_height_take_the_tallest_across_sibling_cards() {
    let board_id = NodeId::root(Surface::Preferences);
    let mut board = TreeNode::new(board_id.clone(), NodeKind::Group);
    board.layout.axis = Axis::Horizontal;
    let card = |name: &'static str| {
        let card_id = board_id.child(name);
        let mut picture = TreeNode::new(card_id.child("picture"), NodeKind::Preview);
        picture.layout.shared_extent = Some(SharedExtent::Height);
        TreeNode::new(card_id, NodeKind::Group).with_child(picture)
    };
    board.children = vec![card("wide"), card("tall")];
    let frames = solve_measured(board, |node, _| Size {
        width: 40,
        height: if node.id == board_id.child("tall").child("picture") {
            60
        } else {
            25
        },
    });

    let wide = rect(&frames, &board_id.child("wide").child("picture"));
    let tall = rect(&frames, &board_id.child("tall").child("picture"));
    assert_eq!((wide.height, tall.height), (60, 60));
    assert_eq!(wide.width, 40, "the width is not shared");
}

/// The height a part shares is the one of the column it stands in: the row that holds a short
/// list beside a hint that wraps is as tall as the list under the wrapped hint.
#[test]
fn a_shared_height_is_measured_at_the_width_of_the_column() {
    let page = NodeId::root(Surface::Preferences);
    let row_id = page.child("row");
    let mut row = TreeNode::new(row_id.clone(), NodeKind::Group);
    row.layout.axis = Axis::Horizontal;
    row.layout.gap = None;
    let column = |name: &'static str| {
        let id = row_id.child(name);
        let mut head = TreeNode::new(id.child("head"), NodeKind::Preview);
        head.layout.shared_extent = Some(SharedExtent::Height);
        let mut column = TreeNode::new(id.clone(), NodeKind::Group)
            .with_child(head)
            .with_child(TreeNode::new(id.child("body"), NodeKind::Preview));
        column.layout.size = SizeRule::Fill;
        column.layout.gap = None;
        column
    };
    row.children = vec![column("list"), column("card")];
    let body = row_id.child("list").child("body");
    let hint = row_id.child("card").child("head");
    let column_of_rows = TreeNode::new(page, NodeKind::Group).with_child(row);
    let frames = solve_measured(column_of_rows, |node, limit| {
        // The hint is 150 wide: one line in the row, two in its column of 100.
        let run = if node.id == hint { 150_u32 } else { 40 };
        Size {
            width: run.min(limit),
            height: if node.id == body {
                50
            } else {
                10 * run.div_ceil(limit.max(1))
            },
        }
    });
    assert_eq!(
        rect(&frames, &row_id.child("list").child("head")).height,
        20
    );
    assert_eq!(rect(&frames, &body).y, 20);
    assert_eq!(rect(&frames, &row_id).height, 70, "{frames:?}");
}

/// The columns of the Layouts matrix in miniature: a title of at least 200 and three equal
/// shares, 10 apart.
const MATRIX_COLUMNS: Columns = Columns {
    least: 200,
    title: 10,
    part: 10,
};

#[test]
fn columns_fit_at_the_exact_width_of_their_widest_cells() {
    // 200 for the title, three gaps of 10 and three cells of 190.
    assert!(columns_fit(MATRIX_COLUMNS, 3, 10, 800, 190));
}

#[test]
fn columns_do_not_fit_one_point_under_their_widest_cells() {
    assert!(!columns_fit(MATRIX_COLUMNS, 3, 10, 799, 190));
}

#[test]
fn a_title_wider_than_its_least_leaves_the_cells_its_share_only() {
    // At 1000 the title takes its share (243), so each cell has 242 of the 727 left.
    let columns = Columns {
        least: 100,
        ..MATRIX_COLUMNS
    };
    assert!(columns_fit(columns, 3, 10, 1000, 242));
    assert!(!columns_fit(columns, 3, 10, 1000, 243));
}

#[test]
fn columns_without_parts_fit_while_the_title_does() {
    assert!(columns_fit(MATRIX_COLUMNS, 0, 10, 200, 500));
    assert!(!columns_fit(MATRIX_COLUMNS, 0, 10, 199, 0));
}

/// A table that gives every name a value of its own, so a name the solver reads through the
/// hints instead of the spec cannot hide behind a zero.
struct Distinct;

impl TranslationTable for Distinct {
    fn spacing(&self, name: Spacing) -> u32 {
        format!("{name:?}").len() as u32
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        8 + format!("{name:?}").len() as u32
    }

    fn text(&self, name: Text) -> u32 {
        6 + format!("{name:?}").len() as u32
    }

    fn metric(&self, name: Measure) -> u32 {
        2 * format!("{name:?}").len() as u32
    }

    fn rule_row_step(&self) -> u32 {
        30
    }

    fn one_control(&self, _: Look) -> bool {
        false
    }

    fn row_cards(&self) -> bool {
        true
    }

    fn page_head_in_list(&self) -> bool {
        true
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        3 * format!("{role:?}").len() as u32
    }
}

/// Every frame of every reference tree, wide and compact, one line per node.
fn reference_frames() -> String {
    let mut out = String::new();
    for tree in crate::toolkit::reference::reference_trees() {
        for (compact, width) in [(false, 900), (true, 400)] {
            let viewport = Viewport {
                size: Size { width, height: 700 },
                compact,
            };
            let frames = solve(
                &tree,
                &Distinct,
                viewport,
                Direction::Ltr,
                &DrawnValues::DEFAULT,
                |_, width| Size {
                    width: width.min(60),
                    height: 12,
                },
            );
            for frame in frames {
                let Rect {
                    x,
                    y,
                    width,
                    height,
                } = frame.rect;
                out.push_str(&format!(
                    "{compact} {} {x} {y} {width} {height}\n",
                    frame.id
                ));
            }
        }
    }
    out
}

#[test]
fn the_solver_reads_the_hints_and_keeps_every_reference_frame() {
    let drawn = DrawnValues::DEFAULT;
    for tree in crate::toolkit::reference::reference_trees() {
        for node in tree.nodes() {
            for compact in [false, true] {
                let layout = &node.layout;
                let container = container_hints(node, compact, &drawn);
                assert_eq!(
                    (container.columns, container.trail),
                    (layout.columns, layout.trail),
                    "{}",
                    node.id
                );
                assert_eq!(
                    (
                        container.buttons,
                        container.grid,
                        container.title_gap,
                        container.flush,
                        container.pad_name,
                    ),
                    (
                        layout.buttons,
                        layout.grid,
                        layout.title_gap,
                        layout.flush,
                        layout.pad,
                    ),
                    "{}",
                    node.id
                );
                let child = child_hints(node, compact, &Distinct, &drawn);
                assert_eq!(
                    child,
                    ChildHint {
                        span: layout.span,
                        own_line: compact && layout.span_compact == Span::Full,
                        min_width: layout.min_width.map(|name| Distinct.metric(name)),
                        max_width: layout.max_width.map(|name| Distinct.metric(name)),
                        min_height: drawn
                            .look_box(node.look)
                            .and_then(|boxed| boxed.min_height)
                            .or(layout.min_height.map(|name| Distinct.metric(name))),
                        max_height: layout
                            .max_height
                            .or(layout.compact_max_height.filter(|_| compact)),
                        lines: layout.lines,
                        text_align: layout.text_align_in(compact),
                        hang: layout.hang,
                        compact: layout.compact,
                        divider: divider_space(node, &Distinct, &drawn),
                        before_title: layout.before_title,
                        keeps_with_previous: layout.keeps_with_previous,
                        can_break_before: layout.can_break_before,
                        inline_run: layout.inline_run,
                        text_size: layout.text.map(|name| Distinct.text(name)),
                        weight: layout.weight,
                        anchor: layout.anchor,
                        form_span: layout.span_in(compact),
                        size: layout.size,
                        wrap_at: layout.wrap_at,
                        overlay: layout.region == Region::Overlay,
                        ink: layout.ink,
                        note_inset: layout.note_inset.map(|name| Distinct.metric(name)),
                        selected_fill: layout.selected_fill,
                        text: layout.text,
                        lead: layout.lead,
                        scrolls: layout.scrolls,
                        sticky: layout.sticky,
                        centered: layout.centered,
                        compact_max_height: layout.compact_max_height,
                        min_height_name: layout.min_height,
                        max_width_name: layout.max_width,
                        region: layout.region,
                        ruled: layout.divider,
                        divider_pad: layout.divider_pad,
                        min_width_name: layout.min_width,
                        note_inset_name: layout.note_inset,
                        wraps: layout.wrap,
                        title_inset: layout.title_inset,
                        buttons_beside: layout.buttons_beside,
                        bar: layout.bar,
                        give_way: layout.give_way,
                        keeps_widest: layout.keeps_widest,
                        header: layout.header,
                        one_line: layout.lines == Some(NonZeroU8::MIN),
                        shared_extent: layout.shared_extent,
                    },
                    "{}",
                    node.id
                );
            }
        }
    }
    insta::assert_snapshot!("reference_frames", reference_frames());
}

#[test]
fn a_row_parts_its_text_from_its_control_by_the_row_gap_in_both_forms() {
    let row = TreeNode::new(
        NodeId::root(Surface::Preferences).child("row"),
        NodeKind::ListRow,
    );
    let gap = |compact| {
        container_hints(&row, compact, &DrawnValues::DEFAULT)
            .gap
            .map(DesignValues::spacing)
    };

    assert_eq!(gap(false), Some(16), "the gap of `.row`");
    assert_eq!(
        gap(true),
        Some(10),
        "the gap of `.row` in the narrow window"
    );
}

#[test]
fn answer_lines_include_padding_and_lead_and_keep_each_line_at_the_end() {
    let id = NodeId::root(Surface::Preferences);
    let question = TreeNode::new(id.clone(), NodeKind::Question)
        .with_layout(LayoutSpec {
            pad: Some(Spacing::Section),
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Question)
        })
        .with_child(TreeNode::new(id.child("cancel"), NodeKind::Button))
        .with_child(
            TreeNode::new(id.child("confirm"), NodeKind::Button).with_layout(LayoutSpec {
                lead: Some(Spacing::Related),
                ..LayoutSpec::of(NodeKind::Button)
            }),
        );
    for (width, count) in [(148, 1), (147, 2)] {
        let mut root = question.clone();
        answer_lines(
            &mut root,
            width,
            &Table,
            &DrawnValues::DEFAULT,
            |_, room| {
                assert_eq!(room, width - 40);
                50
            },
        );
        assert_eq!(root.children.len(), count);
        for row in &root.children {
            assert_eq!(row.layout.axis, Axis::Horizontal);
            assert_eq!(row.layout.buttons, Some(Align::End));
        }
        let ids: Vec<_> = root
            .children
            .iter()
            .flat_map(|row| {
                row.children
                    .iter()
                    .map(|answer| answer.id.moved(&row.id, &id).unwrap())
            })
            .collect();
        assert_eq!(ids, [id.child("cancel"), id.child("confirm")]);
    }
}

#[test]
fn checkbox_and_rule_tile_geometry_come_from_neutral_layout() {
    assert_eq!(super::checkbox_geometry(9.0, 16.5), (4.5, 14.5));
    assert_eq!(super::rule_tile_size(24.0, 3.5), 31.0);
}
