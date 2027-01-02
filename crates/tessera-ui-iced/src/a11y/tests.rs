// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use accesskit::{Action, Node, NodeId, Rect, Role, Toggled};
use strum::IntoEnumIterator;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{
    Look, NodeKind, NodeState, Role as CoreRole, TextRef, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId as CoreId, Surface};
use tessera_ui::toolkit::layout::Rect as Frame;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_test_support::{assert_eq, assert_ne};

use super::{ROOT, input, node_id, tree};
use crate::input::IcedInput;
use crate::mirror::{IcedPeer, MirrorStore};
use crate::surface_draw::{Item, Msg, Widget, plan};

const FRAME: Frame = Frame {
    x: 4,
    y: 8,
    width: 120,
    height: 32,
};

fn put(store: &MirrorStore, node: &TreeNode) {
    let resolved = ResolvedNode::of(
        node,
        None,
        0,
        Position::Frame(FRAME),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut peer = IcedPeer::new(&resolved, store);
    peer.update(&resolved);
}

fn root() -> CoreId {
    CoreId::root(Surface::Preferences)
}

/// The painted items of the preferences surface for `nodes`.
pub(super) fn items(nodes: &[TreeNode]) -> Vec<Item> {
    let store = MirrorStore::new();
    for node in nodes {
        put(&store, node);
    }
    plan(&store, Surface::Preferences)
}

fn node<'a>(update: &'a accesskit::TreeUpdate, id: &CoreId) -> &'a Node {
    let id = node_id(id);
    &update
        .nodes
        .iter()
        .find(|(node, _)| *node == id)
        .expect("a node for the item")
        .1
}

fn sample() -> Vec<TreeNode> {
    let root = root();
    vec![
        TreeNode::new(root.child("window"), NodeKind::Window)
            .with_text(TextRef::verbatim("Tessera Preferences")),
        TreeNode::new(root.child("gaps"), NodeKind::Switch)
            .with_text(TextRef::verbatim("Gaps"))
            .with_state(NodeState::Checked(true)),
        TreeNode::new(root.child("select"), NodeKind::Switch)
            .with_look(Look::Checkbox)
            .with_text(TextRef::verbatim("Select")),
        TreeNode::new(root.child("reset"), NodeKind::Button)
            .with_text(TextRef::verbatim("Reset"))
            .with_accessible_name(TextRef::verbatim("Reset layouts"))
            .with_enabled(false),
        TreeNode::new(root.child("apply"), NodeKind::Button).with_text(TextRef::verbatim("Apply")),
    ]
}

/// The window node names the root; every other node with a role is one child in paint order
/// (the mirror's, by node id),
/// keyed by the core's node id and placed at its frame.
#[test]
fn a_pane_is_a_window_of_its_nodes() {
    let painted = items(&sample());
    let update = tree(&painted, "fallback", false, Some(&root().child("gaps")));
    let root = root();

    let (id, window) = &update.nodes[0];
    assert_eq!(*id, ROOT);
    assert_eq!(window.role(), Role::Window);
    assert_eq!(window.label(), Some("Tessera Preferences"));
    let children: Vec<NodeId> = ["apply", "gaps", "reset", "select"]
        .into_iter()
        .map(|name| node_id(&root.child(name)))
        .collect();
    assert_eq!(window.children(), children.as_slice());
    assert_eq!(update.focus, node_id(&root.child("gaps")));
    assert_eq!(update.tree.as_ref().map(|info| info.root), Some(ROOT));

    let gaps = node(&update, &root.child("gaps"));
    assert_eq!(gaps.role(), Role::Switch);
    assert_eq!(gaps.label(), Some("Gaps"));
    assert_eq!(gaps.toggled(), Some(Toggled::True));
    assert_eq!(
        gaps.author_id(),
        Some(root.child("gaps").to_string().as_str())
    );
    assert_eq!(gaps.bounds(), Some(Rect::new(4.0, 8.0, 124.0, 40.0)));
    assert!(gaps.supports_action(Action::Click));

    let select = node(&update, &root.child("select"));
    assert_eq!(select.role(), Role::CheckBox);
    assert_eq!(select.toggled(), Some(Toggled::False));

    let reset = node(&update, &root.child("reset"));
    assert_eq!(reset.role(), Role::Button);
    assert_eq!(reset.label(), Some("Reset layouts"));
    assert!(reset.is_disabled());
    assert!(!reset.supports_action(Action::Click));
}

/// A pane with a parent is a dialog; with no window node it takes the title it is given.
#[test]
fn a_dialog_pane_is_a_dialog_named_by_its_title() {
    let painted = items(&sample()[1..]);
    let update = tree(&painted, "Rule", true, None);
    assert_eq!(update.nodes[0].1.role(), Role::Dialog);
    assert_eq!(update.nodes[0].1.label(), Some("Rule"));
}

/// A repaint keeps every node's identity, so a reader keeps its place.
#[test]
fn a_repaint_keeps_the_node_ids() {
    let first = tree(&items(&sample()), "", false, None);
    let second = tree(&items(&sample()), "", false, None);
    let ids = |update: &accesskit::TreeUpdate| -> Vec<NodeId> {
        update.nodes.iter().map(|(id, _)| *id).collect()
    };
    assert_eq!(ids(&first), ids(&second));
}

/// Every node kind the core declares maps to an AccessKit role, and every widget a pointer
/// presses answers Click.
#[test]
fn every_kind_has_a_role_and_every_pressable_widget_answers_click() {
    let root = root();
    let nodes: Vec<TreeNode> = NodeKind::iter()
        .enumerate()
        .map(|(index, kind)| {
            TreeNode::new(root.keyed("kind", index.to_string()), kind)
                .with_text(TextRef::verbatim("x"))
                .with_accessible_name(TextRef::verbatim("Reader name"))
        })
        .collect();
    let painted = items(&nodes);
    let update = tree(&painted, "", false, None);
    let window = |item: &&Item| {
        matches!(
            item.semantics.role,
            None | Some(CoreRole::Window | CoreRole::Dialog)
        )
    };
    for item in painted.iter().filter(|item| !window(item)) {
        let node = node(&update, &item.id);
        assert!(
            !matches!(node.role(), Role::Unknown | Role::GenericContainer),
            "{:?} has no role",
            item.id
        );
        let name = if node.role() == Role::Label {
            node.value()
        } else {
            node.label()
        };
        assert_eq!(name, Some("Reader name"), "{:?}", item.id);
        let pressable = matches!(
            item.widget,
            Widget::Button(_)
                | Widget::Tab { .. }
                | Widget::Switch(_)
                | Widget::Check { .. }
                | Widget::Radio { .. }
        );
        let can_focus = item.enabled
            && (pressable
                || matches!(
                    item.widget,
                    Widget::Entry { .. }
                        | Widget::Slider { .. }
                        | Widget::Stepper { .. }
                        | Widget::Choice { .. }
                ));
        assert_eq!(
            node.supports_action(Action::Focus),
            can_focus,
            "{:?}",
            item.id
        );
        let focused = tree(&painted, "", false, Some(&item.id));
        assert_eq!(
            focused.focus,
            if can_focus { node_id(&item.id) } else { ROOT },
            "{:?}",
            item.id
        );
        assert_eq!(
            node.supports_action(Action::Click),
            pressable && item.enabled,
            "{:?} draws as {:?}",
            item.id,
            item.widget
        );
    }
}

/// Click on a node sends what a pointer press on it sends: a button presses, a switch or a
/// check box flips, a radio selects.
#[test]
fn click_sends_the_press_of_the_widget() {
    let root = root();
    let painted = items(&[
        TreeNode::new(root.child("apply"), NodeKind::Button).with_text(TextRef::verbatim("Apply")),
        TreeNode::new(root.child("gaps"), NodeKind::Switch).with_state(NodeState::Checked(true)),
        TreeNode::new(root.child("select"), NodeKind::Switch).with_look(Look::Checkbox),
        TreeNode::new(root.child("hud"), NodeKind::Radio).with_text(TextRef::verbatim("HUD")),
    ]);
    let click = |name: &'static str| input(&painted, node_id(&root.child(name)), Action::Click);
    assert_eq!(
        click("apply"),
        Some(Msg(root.child("apply"), IcedInput::Press))
    );
    assert_eq!(
        click("gaps"),
        Some(Msg(root.child("gaps"), IcedInput::Toggle(false)))
    );
    assert_eq!(
        click("select"),
        Some(Msg(root.child("select"), IcedInput::Toggle(true)))
    );
    assert_eq!(
        click("hud"),
        Some(Msg(root.child("hud"), IcedInput::Toggle(true)))
    );
}

#[test]
fn tab_follows_the_page_tree_in_both_directions_and_skips_disabled_controls() {
    let nodes = sample();
    let mut painted = items(&nodes);
    let page = tessera_ui::toolkit::component::Tree::new(
        TreeNode::new(root(), NodeKind::Window).with_children(nodes[1..].to_vec()),
    )
    .unwrap();
    crate::surface_draw::set_order(&mut painted, &page);
    let mut focus = None;
    for (reverse, name) in [
        (false, "gaps"),
        (false, "select"),
        (false, "apply"),
        (false, "gaps"),
        (true, "apply"),
    ] {
        focus = crate::shell::next_focus(&painted, focus.as_ref(), reverse);
        let update = tree(&painted, "", false, focus.as_ref());
        assert_eq!(update.focus, node_id(&root().child(name)));
    }
}

#[test]
fn no_live_control_means_window_focus() {
    let painted = items(&sample());
    for focus in [
        None,
        Some(root().child("missing")),
        Some(root().child("reset")),
    ] {
        assert_eq!(tree(&painted, "", false, focus.as_ref()).focus, ROOT);
    }
}

#[test]
fn a_reader_moves_the_focus_that_takes_space_and_tab() {
    let painted = items(&sample());
    let gaps = root().child("gaps");
    let focus = super::focus_target(&painted, node_id(&gaps)).unwrap();
    let update = tree(&painted, "", false, Some(focus));
    assert!(node(&update, &gaps).supports_action(Action::Focus));
    assert_eq!(update.focus, node_id(&gaps));
    assert_eq!(
        super::activate(&painted, focus),
        Some(Msg(gaps, IcedInput::Toggle(false)))
    );
    assert_eq!(
        crate::shell::next_focus(&painted, Some(focus), false),
        Some(root().child("select"))
    );
}

#[test]
fn disabled_and_unknown_targets_cannot_take_focus_or_receive_a_click() {
    let root = root();
    let painted = items(&sample());
    let reset = root.child("reset");
    let update = tree(&painted, "", false, Some(&root.child("apply")));
    assert!(!node(&update, &reset).supports_action(Action::Focus));
    for id in [node_id(&reset), ROOT, NodeId(7)] {
        assert_eq!(super::focus_target(&painted, id), None);
    }
    assert_eq!(
        input(&painted, node_id(&root.child("reset")), Action::Click),
        None
    );
    assert_eq!(input(&painted, NodeId(7), Action::Click), None);
    assert_eq!(input(&painted, ROOT, Action::Click), None);
}

/// The window's own node never stands for a widget.
#[test]
fn the_root_id_is_never_a_node_id() {
    assert_ne!(node_id(&root()), ROOT);
}

/// AccessKit reads the words of a label from its value; with a label alone a screen reader finds
/// a text without words.
#[test]
fn a_text_is_read_with_its_words() {
    let hint = root().child("hint");
    let update = tree(
        &items(&[TreeNode::new(hint.clone(), NodeKind::Info)
            .with_text(TextRef::verbatim("Choose an app"))]),
        "Tessera",
        false,
        None,
    );
    let text = node(&update, &hint);
    assert_eq!(text.role(), Role::Label);
    assert_eq!(text.value(), Some("Choose an app"));
}
/// The description of `node` without the text value that AT-SPI only passes there.
fn notes(node: &Node) -> String {
    let said = node.description().unwrap_or_default();
    let value = node.value().filter(|_| {
        cfg!(target_os = "linux")
            && matches!(
                node.role(),
                Role::ComboBox | Role::TextInput | Role::SearchInput
            )
    });
    value
        .and_then(|value| said.strip_suffix(value))
        .map_or(said, str::trim_end)
        .to_owned()
}

/// A control that is off says why after its name, as its page does in a line, and says nothing
/// once it is on again.
#[test]
fn a_control_that_is_off_says_why() {
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport};
    use tessera_ui::toolkit::realize::Realizer;
    use tessera_ui_test_support::conformance::{ShownReason, assert_disabled_reason_conforms};

    let localizer = Localizer::with_locale("en");
    let store = MirrorStore::new();
    let mut realizer = Realizer::new(crate::IcedFactory::new(store.clone()));
    let mut draw = |page: &tessera_ui::toolkit::component::Tree| {
        crate::view::draw(
            &mut realizer,
            page,
            &tessera_ui_tables::iced::IcedTable,
            Viewport {
                size: Size {
                    width: 1120,
                    height: 800,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            &localizer,
            |node, room| crate::preferences::measure(node, room, &localizer),
        )
        .expect("the page realizes");
        tree(&plan(&store, Surface::Preferences), "", false, None)
    };
    assert_disabled_reason_conforms::<crate::IcedProfile>(tessera_ui::Platform::Linux, |step| {
        let update = draw(&step.tree);
        let said = |id: &CoreId| {
            let id = node_id(id);
            update
                .nodes
                .iter()
                .find(|(node, _)| *node == id)
                .map(|(_, node)| node)
        };
        step.rows
            .iter()
            .map(|row| ShownReason {
                line: said(&row.line).and_then(|line| Some(line.value()?.to_owned())),
                description: notes(said(&row.control).expect("the control stays")),
            })
            .collect()
    });
    use tessera_ui_test_support::conformance::{
        ReaderControl, ReaderState, assert_reader_conforms,
    };
    assert_reader_conforms::<crate::IcedProfile, _, _>(
        tessera_ui::Platform::Linux,
        |control| match control.kind {
            NodeKind::Switch
                if matches!(control.look, Look::Checkbox | Look::CaptionedCheckbox) =>
            {
                Role::CheckBox
            }
            NodeKind::Number if control.stepper || control.box_only => Role::SpinButton,
            NodeKind::Number => Role::Slider,
            NodeKind::Color => Role::TextInput,
            _ => super::role(control.role, &Widget::Container),
        },
        |page| {
            let update = draw(page);
            move |id: &CoreId| {
                let key = node_id(id);
                let (_, peer) = update.nodes.iter().find(|(id, _)| *id == key)?;
                Some(ReaderControl {
                    // AT-SPI does not expose string values on buttons.
                    shortcut_value: if cfg!(target_os = "linux") || peer.role() != Role::Button {
                        None
                    } else {
                        peer.value().map(str::to_owned)
                    },
                    role: peer.role(),
                    name: peer.label().unwrap_or_default().to_owned(),
                    description: notes(peer),
                    enabled: !peer.is_disabled(),
                    state: ReaderState {
                        checked: peer.toggled().map(|value| value == Toggled::True),
                        expanded: peer.is_expanded(),
                        selected: peer.is_selected(),
                    },
                })
            }
        },
    );
}

#[test]
fn failure_live_region_changes_only_with_its_reason() {
    use tessera_ui::preferences::pages::notices::{Failure, failure_band};
    let mut previous = None;
    for (reason, changed) in [
        ("Disk full", true),
        ("Disk full", false),
        ("Volume read only", true),
    ] {
        let band = failure_band(
            &root(),
            &Failure {
                title: Some(TextRef::verbatim("Not saved")),
                lines: vec![TextRef::verbatim(reason)],
                retry: TextRef::verbatim("Retry"),
            },
        );
        let update = tree(&items(&[band]), "Preferences", false, None);
        let live: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, n)| n.live() == Some(accesskit::Live::Assertive))
            .collect();
        assert_eq!(live.len(), 1);
        let (id, n) = live[0];
        let label = n.label().or_else(|| n.value()).expect("spoken reason");
        assert!(label.contains(reason));
        let current = (*id, label.to_owned());
        assert_eq!(previous.as_ref() != Some(&current), changed);
        previous = Some(current);
    }
}
#[test]
fn folds_and_chips_expose_both_states_on_the_same_node() {
    let fold = root().child("fold");
    let chip = root().child("chip");
    for on in [false, true, false] {
        let update = tree(
            &items(&[
                TreeNode::new(fold.clone(), NodeKind::Fold).with_state(NodeState::Checked(on)),
                TreeNode::new(chip.clone(), NodeKind::Chip).with_state(NodeState::Checked(on)),
            ]),
            "",
            false,
            None,
        );
        assert_eq!(node(&update, &fold).is_expanded(), Some(on));
        assert_eq!(node(&update, &chip).is_selected(), Some(on));
    }
}
