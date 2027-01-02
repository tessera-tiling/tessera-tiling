// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A row's title stands at the start of its text column, on the line above its description:
/// not at the row's corner.
#[test]
fn a_row_title_stands_over_its_description() {
    use tessera_ui::toolkit::layout::describes_row;
    let items = drawn_on(SectionId::Spacing);
    let gap = IcedTable.spacing(Spacing::RowDescription);
    let mut rows = 0;
    for row in &items {
        let Widget::Group { title, at } = &row.widget else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let Some(description) = items
            .iter()
            .find(|item| describes_row(&row.id, &item.id, NodeKind::Note))
        else {
            continue;
        };
        let (x, y, room) = at.unwrap_or_else(|| panic!("{} places its title", row.id));
        assert_eq!(room, description.frame.2, "{}", row.id);
        let line = super::super::measure::shaped(
            title,
            description.frame.2 as f32,
            surface_draw::BODY,
            false,
        )
        .height
        .ceil() as u32;
        assert_eq!(row.frame.0 + x, description.frame.0, "{}", row.id);
        assert_eq!(
            row.frame.1 + y + line + gap,
            description.frame.1,
            "{}",
            row.id
        );
        rows += 1;
    }
    assert!(rows > 0, "the page has described rows");
}

/// A row with no description holds its title in the middle of its height, inside its padding,
/// wrapped before the row's controls.
#[test]
fn a_row_title_without_description_is_centred_in_the_row() {
    use tessera_ui::toolkit::layout::describes_row;
    let items = drawn_on(SectionId::Shortcuts);
    let mut rows = 0;
    for row in items.iter().filter(|item| item.id.name() == Some("row")) {
        let Widget::Group { title, at } = &row.widget else {
            continue;
        };
        if title.is_empty()
            || items
                .iter()
                .any(|item| describes_row(&row.id, &item.id, NodeKind::Note))
        {
            continue;
        }
        let (x, y, room) = at.unwrap_or_else(|| panic!("{} places its title", row.id));
        let line = super::super::measure::shaped(title, room as f32, surface_draw::BODY, false)
            .height
            .ceil() as u32;
        assert!(x > 0, "{} keeps its padding", row.id);
        assert!(
            (row.frame.3 - line) / 2 - y <= 1,
            "{} at {y} in {}",
            row.id,
            row.frame.3
        );
        let controls = items
            .iter()
            .filter(|item| item.id.is_child_of(&row.id))
            .filter(|item| !matches!(item.widget, Widget::Rule))
            .filter(|item| item.frame.1 < row.frame.1 + y + line)
            .map(|item| item.frame.0)
            .min();
        assert!(
            controls.is_none_or(|start| row.frame.0 + x + room < start),
            "{} at {:?} with its title {at:?} runs into {controls:?}",
            row.id,
            row.frame
        );
        rows += 1;
    }
    assert!(rows > 0, "the page has rows without a description");
}

/// A stacked row keeps its whole title inside the room reserved for it.
#[test]
fn the_title_of_a_stacked_row_is_whole_and_inside_its_row() {
    use tessera_ui::toolkit::layout::describes_row;
    let words = Localizer::with_locale("en");
    for section in [SectionId::Shortcuts, SectionId::Layouts] {
        let sink = Rc::new(RefCell::new(Vec::new()));
        let mut host = host(Rc::clone(&sink));
        host.open(section);
        host.resized(430, 900);
        let tree = host.shown_tree();
        let items = sink.borrow();
        let mut stacked = 0;
        for node in tree.nodes().filter(|node| node.kind == NodeKind::ListRow) {
            let Some(expected) = node.text.as_ref().map(|text| text.resolve(&words)) else {
                continue;
            };
            if expected.is_empty()
                || node
                    .children
                    .iter()
                    .any(|child| describes_row(&node.id, &child.id, child.kind))
            {
                continue;
            }
            let row = items
                .iter()
                .find(|item| item.id == node.id)
                .expect("the row is drawn");
            let Widget::Group {
                title,
                at: Some((x, y, room)),
            } = &row.widget
            else {
                panic!("{} has no place for its title", node.id);
            };
            let under = items
                .iter()
                .filter(|item| item.id.is_child_of(&row.id) && !matches!(item.widget, Widget::Rule))
                .any(|item| item.frame.0 <= row.frame.0 + x);
            if !under {
                continue;
            }
            let needs =
                super::super::measure::shaped(&expected, f32::INFINITY, surface_draw::BODY, false);
            let id = &row.id;
            assert_eq!(title, &expected, "{id}: the title is whole");
            assert!(
                *room as f32 >= needs.width,
                "{id}: '{title}' needs {} and has {room}",
                needs.width
            );
            assert!(
                x + room <= row.frame.2,
                "{id}: '{title}' leaves its row horizontally"
            );
            assert!(
                *y as f32 + needs.height <= row.frame.3 as f32,
                "{id}: '{title}' leaves its row vertically"
            );
            stacked += 1;
        }
        assert!(stacked > 0, "{section:?} has no stacked row");
    }
}

/// The line a node declares is drawn over it, as wide as the node, when a part of its parent
/// stands above it, and nowhere else.
#[test]
fn a_declared_line_is_drawn_over_every_part_but_the_first() {
    let mut drawn = 0;
    for section in [
        SectionId::Shortcuts,
        SectionId::Layouts,
        SectionId::Spacing,
        SectionId::Application,
    ] {
        for width in [1120, 430] {
            let sink = Rc::new(RefCell::new(Vec::new()));
            let mut host = host(Rc::clone(&sink));
            host.open(section);
            host.resized(width, 900);
            let tree = host.shown_tree();
            let items = sink.borrow();
            let frame = |id: &NodeId| {
                let item = items.iter().find(|item| item.id == *id);
                item.map(|item| item.frame)
            };
            for parent in tree.root().nodes() {
                for (at, node) in parent.children.iter().enumerate() {
                    let Some((x, y, across, _)) = frame(&node.id) else {
                        continue;
                    };
                    let mut before = parent.children[..at].iter();
                    let above = parent.kind == NodeKind::Fold
                        || before.any(|other| {
                            frame(&other.id).is_some_and(|(_, top, _, high)| top + high <= y)
                        });
                    let line = frame(&node.id.child("divider"));
                    let id = &node.id;
                    assert_eq!(
                        line.is_some(),
                        node.layout.divider && above,
                        "{id} at {width}"
                    );
                    if let Some((left, top, wide, high)) = line {
                        assert_eq!((left, wide, high), (x, across, 1), "{id} at {width}");
                        assert!(top <= y, "{id} at {width}");
                        drawn += 1;
                    }
                }
            }
        }
    }
    assert!(drawn > 0, "the pages declare lines");
}
