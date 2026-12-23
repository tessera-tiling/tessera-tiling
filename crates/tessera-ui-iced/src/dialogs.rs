// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal question and the sheet over the preferences window: the core's
//! `DialogsState` holds the open one, the iced factory realizes its tree into a mirror of its
//! own, and the painter draws that mirror in a window of its own.
//! shortcut: the window has the width of a form dialog; read the width of the solved root when a
//! sheet needs more.

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs::{CLOSE_KEY, FOOTER_KEY};
use tessera_ui::toolkit::component::{HeadingLevel, Level, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{
    self, Align, Axis, Direction, LayoutSpec, Size, SizeRule, TranslationTable as _, Viewport,
    child_form, container_hints,
};
use tessera_ui::toolkit::names::{Color, Spacing};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_tables::iced::IcedTable;

use crate::factory::IcedFactory;
use crate::mirror::MirrorStore;
use crate::surface_draw::{self, Item};
use crate::view;

/// The width of the dialog window, and the least height it opens with over a window as tall.
const SIZE: (u32, u32) = {
    use tessera_ui::toolkit::{design_values::DesignValues, names::Measure};
    (
        DesignValues::metric(Measure::FormDialogWidth).expect("form width"),
        DesignValues::metric(Measure::FormDialogMinHeight).expect("form height"),
    )
};

/// What the painter draws in the dialog window, and the size the window opens with.
pub(crate) type Painted = (Vec<Item>, (u32, u32));

/// The key of the line that leads a dialog: its title, then its close button.
const HEAD_KEY: &str = "head";
/// The key of the line of the buttons that answer a question.
const ANSWERS_KEY: &str = "answers";

/// `tree` with its title, the text of its root, on a line above its parts. The close button ends
/// that line. The line and the parts keep the title gap the root declares. The other buttons of
/// the root share a last line when the root says which end they keep to.
fn with_lines(tree: &Tree, width: u32, localizer: &Localizer, drawn: &DrawnValues) -> Tree {
    let mut root = tree.root().clone();
    let Some(title) = root.text.clone() else {
        return tree.clone();
    };
    let id = root.id.child(HEAD_KEY);
    let close = root.id.child(CLOSE_KEY);
    let close = root
        .children
        .iter()
        .position(|child| child.id == close)
        .map(|at| {
            let mut close = root.children.remove(at);
            // A tree holds a child under the id of its parent; the drawn item takes its own back.
            close.id = id.child(CLOSE_KEY);
            close
        });
    let hints = container_hints(tree.root(), false, drawn);
    if let Some(first) = root.children.first_mut() {
        first.layout = LayoutSpec {
            lead: child_form(&first.layout, false).lead.or(hints.title_gap),
            ..first.layout
        };
    }
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(title)
        .with_heading(HeadingLevel::Two)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Info)
        });
    let head = TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(title)
        .with_children(close);
    root.children.insert(0, head);
    if hints.buttons.is_some() {
        let (answers, parts): (Vec<_>, Vec<_>) = root
            .children
            .into_iter()
            .partition(|child| child.kind == NodeKind::Button);
        root.children = parts;
        let spacing = |gap: Option<Spacing>| gap.map_or(0, |name| IcedTable.spacing(name));
        let room = width.saturating_sub(2 * spacing(root.layout.pad));
        let widths: Vec<_> = answers
            .iter()
            .map(|node| crate::preferences::measure(node, room, localizer).width)
            .collect();
        // Each run gets the core's button alignment, including a short final line.
        let lines = layout::flow_lines(
            &widths,
            room,
            |i| spacing(child_form(&answers[i].layout, false).lead.or(hints.gap)),
            |i| answers[i].layout.keeps_with_previous,
        );
        let mut answers = answers.into_iter();
        for line in lines {
            let id = root.id.keyed(ANSWERS_KEY, line.start.to_string());
            let mut row: Vec<_> = answers.by_ref().take(line.len()).collect();
            for answer in &mut row {
                answer.id = answer.id.moved(&root.id, &id).expect("a child of the root");
            }
            root.children.push(
                TreeNode::new(id, NodeKind::Group)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        align: Align::Center,
                        gap: hints.gap,
                        buttons: hints.buttons,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_children(row),
            );
        }
    }
    Tree::new(root).unwrap_or_else(|_| tree.clone())
}

/// Places `tree` in the dialog window, which grows with the tree up to `most`, the height of the
/// window it opens over. Past that the form scrolls above the footer.
pub(crate) fn paint_tree(
    realizer: &mut Realizer<IcedFactory>,
    store: &MirrorStore,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
    width: Option<u32>,
    most: u32,
) -> Painted {
    let width = width.unwrap_or(SIZE.0);
    let tree = &with_lines(tree, width, localizer, drawn);
    let viewport = |height| Viewport {
        size: Size { width, height },
        compact: false,
    };
    let least = SIZE.1.min(most);
    let measure = |node: &TreeNode, width: u32| {
        if node.kind == NodeKind::Button && node.id.key(ANSWERS_KEY).is_some() {
            let pad = iced::widget::button::DEFAULT_PADDING;
            let inline = (pad.left + pad.right) as u32;
            let room = width.saturating_sub(inline).max(1);
            let mut size = crate::preferences::measure(node, room, localizer);
            size.width = size.width.min(width);
            size.height += (pad.top + pad.bottom) as u32;
            size
        } else {
            crate::preferences::measure(node, width, localizer)
        }
    };
    let frames = layout::solve(
        tree,
        &IcedTable,
        viewport(least),
        Direction::Ltr,
        drawn,
        measure,
    );
    let root = &tree.root().id;
    let footer = root.child(FOOTER_KEY);
    let form = frames
        .iter()
        .filter(|frame| frame.id != *root && frame.id != footer && !frame.id.is_under(&footer))
        .map(|frame| frame.rect.y + frame.rect.height)
        .max()
        .unwrap_or(0);
    let gap = tree
        .root()
        .layout
        .gap
        .map_or(0, |gap| IcedTable.spacing(gap));
    let height = frames
        .iter()
        .find(|frame| frame.id == footer)
        .map_or(least, |footer| {
            (least + (form + gap).saturating_sub(footer.rect.y)).min(most)
        });
    let realized = view::draw(
        realizer,
        tree,
        &IcedTable,
        viewport(height),
        Direction::Ltr,
        drawn,
        localizer,
        measure,
    );
    debug_assert!(realized.is_ok(), "the dialog realizes: {realized:?}");
    let mut items = surface_draw::plan(store, Surface::Preferences);
    for item in &mut items {
        if !matches!(item.widget, surface_draw::Widget::Button(_)) {
            continue;
        }
        let line = if let Some(key) = item.id.key(ANSWERS_KEY) {
            item.style.wrap_answer = true;
            if tree.root().level == Level::Failure && item.style.fill.is_some() {
                item.style.fill = Some(Color::Danger);
            }
            root.keyed(ANSWERS_KEY, key)
        } else {
            root.child(HEAD_KEY)
        };
        if let Some(declared) = item.id.moved(&line, root) {
            item.id = declared;
        }
    }
    (items, (width, height))
}
