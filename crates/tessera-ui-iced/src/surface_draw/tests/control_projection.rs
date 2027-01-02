// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A diagram, a preview and an area board draw as the core plans them, never as the red
/// placeholder; a slider shows its value.
#[test]
fn drawn_pictures_are_not_placeholders() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::toolkit::component::PreviewFrame;
    let store = MirrorStore::new();
    let nodes = [
        (
            "diagram",
            TreeNode::new(
                NodeId::root(Surface::Preferences).child("diagram"),
                NodeKind::Diagram,
            )
            .with_diagram(RowDiagram::SwapOnDrag.geometry()),
        ),
        (
            "preview",
            TreeNode::new(
                NodeId::root(Surface::Preferences).child("preview"),
                NodeKind::Preview,
            )
            .with_preview(PreviewFrame::monitor_topology(0.5)),
        ),
        (
            "board",
            TreeNode::new(
                NodeId::root(Surface::Preferences).child("board"),
                NodeKind::AreaBoard,
            ),
        ),
    ];
    for (_, node) in &nodes {
        let resolved = ResolvedNode::of(
            node,
            None,
            0,
            Position::Frame(FRAME),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        IcedPeer::new(&resolved, &store).update(&resolved);
    }
    let items = plan(&store, Surface::Preferences);
    assert!(
        items
            .iter()
            .all(|i| !matches!(i.widget, Widget::Placeholder(_)))
    );
    let by = |name: &str| {
        items
            .iter()
            .find(|item| item.id.to_string().ends_with(name))
            .map(|item| item.widget.clone())
            .expect("the node is painted")
    };
    assert!(matches!(by("diagram"), Widget::Picture(_)));
    assert!(matches!(by("preview"), Widget::Picture(_)));
    assert!(matches!(by("board"), Widget::Container));
    let _ = element_at_scale(&items, true, None, None, 1.0);
}

/// Whether `widget` is the control the core asks for with the kind of `node`.
fn is_the_control_of(node: &TreeNode, widget: &Widget) -> bool {
    match node.kind {
        NodeKind::Number if node.stepper || node.box_only => {
            matches!(widget, Widget::Stepper { .. })
        }
        NodeKind::Number => matches!(widget, Widget::Slider { .. }),
        NodeKind::Switch => matches!(widget, Widget::Switch(_) | Widget::Check { .. }),
        NodeKind::Choice if node.options.is_empty() => matches!(widget, Widget::Container),
        NodeKind::Choice | NodeKind::MenuButton => matches!(widget, Widget::Choice { .. }),
        NodeKind::Radio => matches!(widget, Widget::Radio { .. }),
        NodeKind::Entry | NodeKind::TextField | NodeKind::Search | NodeKind::Color => {
            matches!(widget, Widget::Entry { .. })
        }
        NodeKind::Button
        | NodeKind::FieldButton
        | NodeKind::Link
        | NodeKind::Chip
        | NodeKind::ShortcutRecorder => matches!(widget, Widget::Button(_)),
        NodeKind::NavItem => matches!(widget, Widget::Tab { .. }),
        _ => !matches!(widget, Widget::Placeholder(_)),
    }
}

/// Every control of every page, in each state of its session, is drawn as the kind the core
/// gives it.
#[test]
fn every_page_draws_the_control_kinds_of_the_core() {
    let mut wrong = std::collections::BTreeSet::new();
    let mut controls = 0;
    let pages = tessera_ui_test_support::conformance::sweep::<crate::profile::IcedProfile>(
        tessera_ui::Platform::Linux,
    );
    let localizer = Localizer::with_locale("en");
    for page in pages {
        let store = MirrorStore::new();
        crate::view::draw(
            &mut tessera_ui::toolkit::realize::Realizer::new(crate::IcedFactory::new(
                store.clone(),
            )),
            &page.tree,
            &IcedTable,
            page.viewport,
            tessera_ui::toolkit::layout::Direction::Ltr,
            &DrawnValues::DEFAULT,
            &localizer,
            |node, room| crate::preferences::measure(node, room, &localizer),
        )
        .expect("the page realizes");
        let items = plan(&store, Surface::Preferences);
        for node in page.tree.nodes() {
            // A part without a frame of its own is not painted: the list of a closed search.
            let painted = |item: &&Item| item.frame.2 > 0 && item.frame.3 > 0;
            let Some(item) = items.iter().filter(painted).find(|item| item.id == node.id) else {
                continue;
            };
            controls += 1;
            if !is_the_control_of(node, &item.widget) {
                wrong.insert(format!("{} {:?}: {:?}", node.id, node.kind, item.widget));
            }
        }
    }
    assert!(controls > 0, "the pages have nodes");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
