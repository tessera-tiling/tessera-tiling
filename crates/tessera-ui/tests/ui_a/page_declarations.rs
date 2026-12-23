// SPDX-License-Identifier: GPL-3.0-or-later
//! What the settings pages declare in the tree, so no library decides it:
//! the note under the margin size, the rows the search index and the page both hide, the
//! diagrams that go away in the compact form, the popup that takes the row, the four sides as
//! two pairs, the unit a number is named with, and the detail of the MCP strip.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::build_search_index;
use tessera_ui::preferences::edit::{ControlId, margin_stored_text};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{Margins, PreferencesModel, length_unit_message_on};
use tessera_ui::toolkit::component::{Look, NodeKind, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Compact, Direction, Frame, Rect, Size, SizeRule, TranslationTable, Viewport, shown, solve,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

/// A profile whose single choice is a pop-up from `FEW` options up.
struct Few<const FEW: usize>;

impl<const FEW: usize> Profile for Few<FEW> {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = FEW;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

use tessera_ui_test_support::test_support::TestTable as Table;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn localizer() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model
}

/// The tree of the page `section` of a session in `model`.
fn tree_of(model: &PreferencesModel, section: SectionId) -> Tree {
    let mut ui = UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    ui.preferences = model.clone();
    let snapshot = PreferencesDraft::from_model(ui);
    SettingsState::<Few<{ usize::MAX }>>::new(
        content(),
        section,
        localizer(),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

fn row(tree: &Tree, control: ControlId) -> Option<&TreeNode> {
    tree.nodes()
        .find(|node| node.kind == NodeKind::ListRow && node.id.key("row") == Some(control.id()))
}

fn child_of_kind(node: &TreeNode, kind: NodeKind) -> &TreeNode {
    node.children
        .iter()
        .find(|child| child.kind == kind)
        .unwrap_or_else(|| panic!("{} has a {kind:?}", node.id))
}

fn frames(tree: &Tree, width: u32, compact: bool) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size {
            width,
            height: 4000,
        },
        compact,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 60.min(limit),
            height: 20,
        },
    )
}

fn frame<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Frame {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} is laid out"))
}

// 1. The note under the margin size.

#[test]
fn the_margin_size_note_is_a_description_id_with_its_arguments() {
    let mut off = model();
    off.general.window_margins = false;
    off.general.window_margin_size = 14;
    let tree = tree_of(&off, SectionId::Spacing);
    let size = row(&tree, ControlId::TilingGap).expect("the margin size row");
    let note = child_of_kind(size, NodeKind::Note);
    let text = note.text.as_ref().expect("the note has a text");
    assert_eq!(text.id, "ui-hint-window-margin-stored");
    assert_eq!(
        text.args,
        vec![
            ("px", TextArg::Count(14)),
            (
                "unit",
                TextArg::Text(TextRef::new(length_unit_message_on(off.general.terms)))
            ),
        ]
    );
    let english = Localizer::with_locale("en");
    assert_eq!(
        text.resolve(&english),
        margin_stored_text(&english, 14, off.general.terms)
    );

    let mut on = model();
    on.general.window_margins = true;
    let tree = tree_of(&on, SectionId::Spacing);
    let size = row(&tree, ControlId::TilingGap).expect("the margin size row");
    assert!(
        size.children
            .iter()
            .all(|child| child.kind != NodeKind::Note),
        "a size that applies says nothing under it"
    );
}

// 2. The search index hides what the page hides.

/// Whether the page and the index both list the row of `control`, or neither does.
fn agree(model: &PreferencesModel, section: SectionId, control: ControlId) -> bool {
    let on_page = row(&tree_of(model, section), control).is_some();
    let in_index = build_search_index(&Localizer::with_locale("en"))
        .offered(model)
        .entries()
        .iter()
        .any(|entry| entry.anchor == control.id());
    assert_eq!(
        on_page,
        in_index,
        "{}: the page shows the row {on_page}, the index lists it {in_index}",
        control.id()
    );
    on_page
}

#[test]
fn the_index_lists_the_overlay_rows_only_where_the_page_shows_them() {
    let overlay = [
        ControlId::HudDuration,
        ControlId::LayoutHud,
        ControlId::LayoutHudSpace,
        ControlId::WindowCountHud,
    ];
    for (style, shown) in [
        (NotificationStyle::Hud, true),
        (NotificationStyle::System, false),
    ] {
        let mut model = model();
        model.general.notification_style = style;
        for control in overlay {
            assert_eq!(agree(&model, SectionId::Application, control), shown);
        }
    }
}

#[test]
fn the_area_hud_row_needs_a_session_that_lists_areas() {
    let mut model = model();
    model.general.notification_style = NotificationStyle::Hud;
    let tree = |model: &PreferencesModel| tree_of(model, SectionId::Application);
    assert!(row(&tree(&model), ControlId::LayoutHudSpace).is_some());
    model.general.workspace_assignments_unsupported = Some("no areas".into());
    let tree = tree(&model);
    assert!(row(&tree, ControlId::LayoutHudSpace).is_none());
    assert!(row(&tree, ControlId::LayoutHud).is_some());
}

#[test]
fn the_index_lists_the_side_fields_only_where_the_page_shows_them() {
    let sides = [
        ControlId::PaddingTop,
        ControlId::PaddingRight,
        ControlId::PaddingBottom,
        ControlId::PaddingLeft,
    ];
    for (padding, uneven) in [
        (
            Margins {
                top: 12,
                right: 12,
                bottom: 12,
                left: 12,
            },
            false,
        ),
        (
            Margins {
                top: 12,
                right: 12,
                bottom: 12,
                left: 4,
            },
            true,
        ),
    ] {
        let mut model = model();
        model.general.screen_padding = padding;
        for control in sides {
            assert_eq!(agree(&model, SectionId::Spacing, control), uneven);
        }
        assert_eq!(
            agree(&model, SectionId::Spacing, ControlId::TilingPadding),
            !uneven
        );
    }
}

// 3. The diagrams of the Mouse page.

#[test]
fn the_mouse_diagrams_go_away_in_the_compact_form() {
    let tree = tree_of(&model(), SectionId::Mouse);
    let diagrams: Vec<_> = tree
        .nodes()
        .filter(|node| node.kind == NodeKind::Diagram)
        .collect();
    assert!(!diagrams.is_empty(), "the Mouse page draws its diagrams");
    for diagram in diagrams {
        assert_eq!(diagram.layout.compact, Compact::Hide, "{}", diagram.id);
        assert!(shown(diagram, false) && !shown(diagram, true));
    }
}

// 4. The pop-up with help takes the row in the compact form.

#[test]
fn a_choice_and_a_slider_take_the_row_in_the_compact_form() {
    for (section, kinds) in [
        (SectionId::Application, [NodeKind::Choice, NodeKind::Group]),
        (SectionId::Spacing, [NodeKind::Number, NodeKind::Number]),
    ] {
        let tree = tree_of(&model(), section);
        let compact = frames(&tree, 400, true);
        let wide = frames(&tree, 700, false);
        let mut checked = 0;
        for row in tree.nodes().filter(|node| node.kind == NodeKind::ListRow) {
            let Some(control) = row.children.iter().find(|child| {
                child.id == row.id.child("control")
                    && (child.kind == kinds[0] || child.kind == kinds[1])
            }) else {
                continue;
            };
            if control.kind == NodeKind::Group && control.children.is_empty() {
                continue;
            }
            // The row pads itself (`Look::FormRow`): its content box is what the control takes.
            let pad = DrawnValues::DEFAULT
                .look_box(row.look)
                .map_or(0, |held| held.padding_inline);
            let inside = |rect: Rect| (rect.x + pad, rect.width - 2 * pad);
            let row_frame = frame(&compact, &row.id).rect;
            // The unit of a number stands beside it, on its line: the two take the row.
            let unit = row
                .children
                .iter()
                .find(|child| child.id == row.id.child("unit"))
                .map(|unit| frame(&compact, &unit.id).rect);
            for id in std::iter::once(&control.id).chain(control.children.iter().map(|c| &c.id)) {
                let held = frame(&compact, id).rect;
                let (x, width) = inside(row_frame);
                match unit {
                    Some(unit) if *id == control.id => {
                        assert_eq!(held.x, x, "{id} starts the row {}", row.id);
                        assert_eq!(unit.y, held.y, "the unit of {id} is on its line");
                        assert_eq!(
                            unit.x + unit.width,
                            x + width,
                            "{id} and its unit take the row"
                        );
                    }
                    _ => assert_eq!(
                        (held.x, held.width),
                        (x, width),
                        "{id} takes the row {} in the compact form",
                        row.id
                    ),
                }
            }
            if row.layout.axis == Axis::Vertical {
                // A stacked row fills by design: the `.row.stack` is a column
                // whose children stretch, so the control takes the row in both forms.
                for laid_out in [&compact, &wide] {
                    let held = frame(laid_out, &control.id).rect;
                    let row_frame = frame(laid_out, &row.id).rect;
                    assert_eq!(
                        (held.x, held.width),
                        inside(row_frame),
                        "{} fills the stacked row {}",
                        control.id,
                        row.id
                    );
                }
            } else {
                assert!(
                    frame(&wide, &control.id).rect.width < frame(&wide, &row.id).rect.width,
                    "{} keeps its own width in the wide form",
                    control.id
                );
            }
            checked += 1;
        }
        assert!(checked > 0, "{section:?} has a row to check");
    }
}

// 5. The four sides.

fn side(tree: &Tree, control: ControlId) -> NodeId {
    row(tree, control)
        .unwrap_or_else(|| panic!("the row of {}", control.id()))
        .id
        .clone()
}

#[test]
fn the_four_sides_form_two_pairs() {
    let mut uneven = model();
    uneven.general.screen_padding = Margins {
        top: 12,
        right: 12,
        bottom: 12,
        left: 4,
    };
    let tree = tree_of(&uneven, SectionId::Spacing);
    let order = [
        ControlId::PaddingTop,
        ControlId::PaddingRight,
        ControlId::PaddingBottom,
        ControlId::PaddingLeft,
    ];
    let ids: Vec<_> = order.iter().map(|control| side(&tree, *control)).collect();
    let group_of = |id: &NodeId| {
        tree.nodes()
            .find(|node| node.children.iter().any(|child| &child.id == id))
            .expect("the row has a group")
    };
    let (first, second) = (group_of(&ids[0]), group_of(&ids[2]));
    assert_eq!(group_of(&ids[1]).id, first.id);
    assert_eq!(group_of(&ids[3]).id, second.id);
    let held: Vec<_> = first.children.iter().map(|child| &child.id).collect();
    assert_eq!(held, [&ids[0], &ids[1]]);
    let held: Vec<_> = second.children.iter().map(|child| &child.id).collect();
    assert_eq!(held, [&ids[2], &ids[3]]);
    for pair in [first, second] {
        assert_eq!(pair.layout.axis, Axis::Horizontal);
        assert_eq!(pair.layout.size, SizeRule::Fill);
        assert!(
            pair.children
                .iter()
                .all(|child| child.layout.size == SizeRule::Fill)
        );
    }

    let sides = tree
        .nodes()
        .find(|node| node.children.iter().any(|child| child.id == first.id))
        .expect("the pairs have a parent");
    let held: Vec<_> = sides.children.iter().map(|child| &child.id).collect();
    assert_eq!(held, [&first.id, &second.id]);
    assert_eq!(sides.layout.axis, Axis::Horizontal);

    // Wide: four fields share a line. Compact: two pairs stack.
    let wide = frames(&tree, 700, false);
    let wide_top = frame(&wide, &ids[0]);
    let wide_right = frame(&wide, &ids[1]);
    let wide_bottom = frame(&wide, &ids[2]);
    let wide_left = frame(&wide, &ids[3]);
    assert_eq!(wide_top.rect.y, wide_right.rect.y);
    assert_eq!(wide_top.rect.y, wide_bottom.rect.y);
    assert_eq!(wide_top.rect.y, wide_left.rect.y);
    assert!(wide_top.rect.x < wide_right.rect.x);
    assert!(wide_right.rect.x < wide_bottom.rect.x);
    assert!(wide_bottom.rect.x < wide_left.rect.x);

    let narrow = frames(&tree, 400, true);
    let narrow_top = frame(&narrow, &ids[0]);
    let narrow_right = frame(&narrow, &ids[1]);
    let narrow_bottom = frame(&narrow, &ids[2]);
    let narrow_left = frame(&narrow, &ids[3]);
    assert_eq!(narrow_top.rect.y, narrow_right.rect.y);
    assert_eq!(narrow_bottom.rect.y, narrow_left.rect.y);
    assert!(narrow_top.rect.y < narrow_bottom.rect.y);
    assert!(narrow_top.rect.x < narrow_right.rect.x);
    assert!(narrow_bottom.rect.x < narrow_left.rect.x);
}

// 6. A number with a unit is named with it.

#[test]
fn a_number_with_a_unit_is_named_with_it() {
    let tree = tree_of(&model(), SectionId::Spacing);
    let size = row(&tree, ControlId::TilingGap).expect("the margin size row");
    let number = child_of_kind(size, NodeKind::Number);
    let name = number
        .accessible_name
        .as_ref()
        .expect("the number is named");
    let english = Localizer::with_locale("en");
    assert_eq!(
        name.resolve(&english),
        format!(
            "{} ({})",
            english.text("ui-label-window-margin-size"),
            length_unit_message_on(model().general.terms).text(&english)
        )
    );
    // A number with no unit keeps its own title as its name.
    let none = tree_of(&model(), SectionId::Application);
    assert!(
        none.nodes()
            .filter(|node| node.kind == NodeKind::Number)
            .all(|node| node.accessible_name.is_some()),
        "the Application numbers all show a unit"
    );
}

// 7. The rows of a card.

#[test]
fn the_rows_of_a_card_pad_themselves_and_a_line_sets_them_apart() {
    for section in [SectionId::Application, SectionId::Spacing, SectionId::Mouse] {
        let tree = tree_of(&model(), section);
        let wide = frames(&tree, 700, false);
        let mut checked = 0;
        for card in tree.nodes().filter(|node| node.kind == NodeKind::Card) {
            assert_eq!(
                card.layout.pad, None,
                "{} holds its rows edge to edge",
                card.id
            );
            let card_frame = frame(&wide, &card.id).rect;
            for (index, row) in card.children.iter().enumerate() {
                assert_eq!(row.look, Look::FormRow, "{} pads itself", row.id);
                assert_eq!(
                    row.layout.divider,
                    index > 0,
                    "{} has a line above it unless it is the first",
                    row.id
                );
                let at = frame(&wide, &row.id).rect;
                assert_eq!(
                    (at.x, at.width),
                    (card_frame.x, card_frame.width),
                    "{}",
                    row.id
                );
                if index > 0 {
                    let above = frame(&wide, &card.children[index - 1].id).rect;
                    // The line takes one hairline, and the card names no gap.
                    assert_eq!(
                        at.y,
                        above.y + above.height + Table.metric(Measure::Hairline)
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "{section:?} has a card of two rows");
    }
}
