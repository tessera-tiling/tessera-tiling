// SPDX-License-Identifier: GPL-3.0-or-later
//! The accessible names of each page's parts: areas, shortcuts, rules, the rule editor and About.

use super::*;

/// Names the parts the search and the accessibility tree find by anchor. What lists the windows
/// is one of three nodes: the list, what the page says of an empty one, or why it lists none.
/// The board takes the focus itself, so a search result lands on it; the list of windows is
/// named by the heading over it, which says whose windows it lists. The switch that makes the
/// focus follow a thrown window keeps the core's id, which the factory gave it.
pub(super) fn name_areas(realizer: &dyn TreeRealizer, tree: &Tree) {
    let page = tree.root().id.clone();
    let native = |id: &NodeId| tree.get(id).and_then(|_| realizer.native(id));
    let list = page.child("windows");
    let board = native(&page.child("board")).and_then(|board| board.first_child());
    if let Some(board) = &board {
        board.set_focusable(true);
    }
    let title = native(&page.child("head").child("title"))
        .and_then(|title| find_where(&title, &|widget| widget.is::<gtk4::Label>()));
    if let (Some(list), Some(title)) = (native(&list), title) {
        list.update_relation(&[gtk4::accessible::Relation::LabelledBy(
            &[title.upcast_ref()],
        )]);
    }
    let found = [
        ("session.board", board),
        (
            "session.windows",
            [list.clone(), list.child("empty"), page.child("unavailable")]
                .iter()
                .find_map(native),
        ),
        (
            "session.window-search",
            native(&page.child("head").child("search")),
        ),
        (
            action_anchor(IntegrationAction::Install),
            native(&integration::action_id(&page, IntegrationAction::Install)),
        ),
    ];
    for (anchor, widget) in found {
        if let Some(widget) = widget {
            register_anchor(anchor, &widget);
        }
    }
}

/// Names the nodes the search lands on: the filter for every command, the toggle of the base
/// combinations, and the recorder of each command the page lists. The page registers them
/// again after each realization: a node the tree dropped takes its widget with it.
pub(super) fn name_shortcuts(realizer: &dyn TreeRealizer, tree: &Tree) {
    let page = tree.root().id.clone();
    let list = page.child("list");
    let rows = tree
        .get(&list)
        .into_iter()
        .flat_map(|list| &list.children)
        .filter_map(|row| {
            let command = row.id.key("row")?;
            Some((command_anchor(command), recorder_id(&page, command)))
        });
    let nodes = [
        (SEARCH_ANCHOR.to_owned(), search_id(&page)),
        (
            chip_anchor(ShortcutFilter::All),
            chip_id(&page, filter_key(ShortcutFilter::All)),
        ),
        (BASES_ANCHOR.to_owned(), bases_toggle_id(&page)),
    ];
    // The box of each modifier of each base combination, while the group is open.
    let keys = (1..=4u8).flat_map(|number| {
        ["control", "option", "shift", "command"].map(|key| {
            (
                base_key_anchor(number, key),
                base_key_id(&page, number, key),
            )
        })
    });
    for (anchor, id) in nodes.into_iter().chain(rows).chain(keys) {
        if let Some(widget) = realizer.control(&id) {
            register_anchor(&anchor, &widget);
        }
    }
}

/// Names the nodes the search lands on: every node that carries an anchor by that anchor (the
/// core's ids). The buttons, the rows and the controls of the rows carry no anchor, so each is
/// named by the id of its node. The page names them again after each realization: a node the
/// tree dropped takes its widget with it.
pub(super) fn name_rules(realizer: &dyn TreeRealizer, tree: &Tree) {
    let page = tree.root().id.clone();
    for node in tree.nodes() {
        let (Some(anchor), Some(widget)) = (&node.anchor, realizer.control(&node.id)) else {
            continue;
        };
        // A number is a knob and a box in one line: the anchor names the box.
        let target = if node.kind == NodeKind::Number {
            find_where(&widget, &|inner| inner.is::<gtk4::SpinButton>()).unwrap_or(widget)
        } else {
            widget
        };
        register_anchor(anchor, &target);
    }
    let rows = ["exceptions", "areas"]
        .into_iter()
        .filter_map(|key| tree.get(&page.child(key).child("list")))
        .flat_map(|list| list.children.iter())
        .filter(|node| node.kind == NodeKind::ListRow)
        .map(|node| node.id.clone());
    let controls = ["move-earlier", "move-later", "enabled", "edit", "remove"];
    let by_id = [new_id(&page), page.child("test").child("window")]
        .into_iter()
        .chain(rows.flat_map(|row| {
            let direct = controls.map(|key| row.child(key));
            let grouped = controls.map(|key| row.child("controls").child(key));
            std::iter::once(row).chain(direct).chain(grouped)
        }));
    for id in by_id {
        if tree.get(&id).is_some()
            && let Some(widget) = realizer.control(&id)
        {
            widget.set_widget_name(&id.to_string());
        }
    }
}

/// Names the editor and its fields and buttons by the anchors the tests and the search find
/// them by; the names come from the ids of the core's tree.
pub(super) fn name_editor(editor: &dyn TreeRealizer, root: NodeId) {
    let when = root.child("when");
    let footer = root.child("footer");
    let named = [
        ("rules.editor.close", root.child("close")),
        ("rules.editor.app", when.child("app").child("entry")),
        ("rules.editor.title", when.child("title").child("entry")),
        ("rules.editor.click-pick-window", when.child("pick")),
        ("rules.editor.save", footer.child("save")),
        ("rules.editor.cancel", footer.child("cancel")),
    ];
    for (name, id) in named {
        if let Some(widget) = editor.native(&id) {
            // A field is a row (its name and the entry): the name goes on the entry.
            let target = if widget.is::<gtk4::Button>() {
                widget
            } else {
                first_entry(&widget).unwrap_or(widget)
            };
            target.set_widget_name(name);
        }
    }
}

/// The first text entry in the widget or under it.
pub(super) fn first_entry(widget: &gtk4::Widget) -> Option<gtk4::Widget> {
    if widget.is::<gtk4::Entry>() {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(found) = first_entry(&next) {
            return Some(found);
        }
        child = next.next_sibling();
    }
    None
}

/// Names the card of the identity, the group of the integration and the way out of the
/// warnings, besides the anchors the core's nodes carry.
pub(super) fn name_about(realizer: &dyn TreeRealizer, tree: &Tree, page: &NodeId) {
    let found = |id: &NodeId| tree.get(id).and_then(|_| realizer.native(id));
    // The card carries the name the tests and the accessibility tree find it by.
    if let Some(card) = found(&card_id(page, "identity")) {
        card.set_widget_name("tessera-about-brand-card");
    }
    // Every anchor the core's nodes carry names its widget: the facts of the card
    // (`card:identity`), the buttons of the page and the folds of the Help group.
    register_tree_anchors(realizer, tree);
    // The group of the integration, where the session offers one: the core names the group and
    // its buttons by their own anchors (`integration`).
    if let Some(group) = found(&integration::group_id(page)) {
        register_anchor(tessera_ui::integration::ANCHOR_GROUP, &group);
    }
    for action in [IntegrationAction::Install, IntegrationAction::Remove] {
        if let Some(widget) = found(&integration::action_id(page, action)) {
            register_anchor(action_anchor(action), &widget);
        }
    }
    // The way out of the warnings to the Shortcuts page: the core's action table gives that
    // button no search anchor, so it carries the id of its node.
    if let Some(node) = tree
        .nodes()
        .find(|node| matches!(action_of(page, &node.id), Some(Action::OpenShortcuts)))
        && let Some(widget) = found(&node.id)
    {
        widget.set_widget_name(&node.id.to_string());
    }
}
