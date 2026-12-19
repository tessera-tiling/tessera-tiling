// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use support::settle;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::dialogs::{dialog, reset_layouts, window_id};
use tessera_ui::toolkit::component::{GroupFrame, NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, ContainerHint, LayoutSpec, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_tables::gtk::GnomeHig;

/// What the peers sent the core, in order.
type Heard = Rc<RefCell<Vec<(NodeId, Edit)>>>;

const TITLE: tessera_i18n::Message = tessera_i18n::ids::UI_SECTION_AREAS_ON_MOVE;
const ROW_TITLE: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_SEARCH;

fn factory(app: &gtk4::Application) -> (GtkFactory, Heard) {
    let heard: Heard = Rc::default();
    let sink = {
        let heard = Rc::clone(&heard);
        Rc::new(move |event: UiEvent| {
            if let UiEvent::Control { node, input } = event {
                heard.borrow_mut().push((node, input));
            }
        })
    };
    (
        GtkFactory::new(app, Rc::new(Localizer::with_locale("en")), sink),
        heard,
    )
}

fn resolved(node: &TreeNode, parent: Option<&NodeId>) -> ResolvedNode {
    ResolvedNode::of(
        node,
        parent.cloned(),
        0,
        Position::Container(ContainerHint {
            axis: Axis::Vertical,
            align: Align::Start,
            gap: None,
            pad: None,
            drawn_gap: None,
            min_height: None,
            wrap: false,
            max_children_per_line: None,
            line_gap: None,
            shares: true,
            columns: None,
            trail: false,
            buttons: None,
            grid: None,
            title_gap: None,
            flush: false,
            pad_name: None,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    )
}

fn descendants(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = vec![root.clone()];
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}

/// Whether `root` is, or holds, a framed list: the frame around a list of rows.
fn framed_list(root: &gtk4::Widget) -> bool {
    let all = descendants(root);
    all.iter().any(|widget| widget.is::<gtk4::Frame>())
        && all.iter().any(|widget| widget.is::<gtk4::ListBox>())
}

/// A group with the frame the test declares, whatever its title and its parent say.
fn group(id: &NodeId, titled: bool, frame: GroupFrame) -> TreeNode {
    let mut node = TreeNode::new(id.clone(), NodeKind::Group);
    if titled {
        node = node.with_text(TextRef::new(TITLE));
    }
    node.frame = frame;
    node
}

fn page() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .child("page")
}

/// The frame the core declares is the frame GTK draws, also where the old rule of the factory
/// (a title, a parent that is no list, not the HUD, no wrap) would have said the opposite.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_group_is_a_framed_list_or_a_bare_box_as_the_core_declares() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.frameDialog.frame");
        let page = page();
        // (the group, its parent, whether the core frames it, what the old rule drew)
        let cases = [
            // Titled, under a page: framed by both.
            (
                group(&page.child("a"), true, GroupFrame::Framed),
                Some(&page),
                true,
            ),
            // Titled, no parent: the old rule drew it bare.
            (
                group(&page.child("b"), true, GroupFrame::Framed),
                None,
                true,
            ),
            // Untitled: the old rule drew it bare.
            (
                group(&page.child("c"), false, GroupFrame::Framed),
                Some(&page),
                true,
            ),
            // Titled, under a page: the old rule drew it framed.
            (
                group(&page.child("d"), true, GroupFrame::Bare),
                Some(&page),
                false,
            ),
        ];
        for (node, parent, framed) in cases {
            let (mut factory, _) = factory(&app);
            factory.group(&resolved(&node, parent));
            let root = factory.native(&node.id).expect("the group has a peer");
            assert_eq!(
                framed_list(&root),
                framed,
                "{:?} declared {:?}",
                node.id,
                node.frame
            );
        }
    });
}

/// A tree the core builds declares the frame in `Tree::new`, and the realization draws exactly it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_frames_a_tree_declares_are_the_frames_it_realizes() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.frameDialog.tree");
        let page = page();
        let (plain, titled) = (page.child("head"), page.child("on-move"));
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(plain.clone(), NodeKind::Group).with_child(
                        TreeNode::new(plain.child("title"), NodeKind::Info)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
                    ),
                )
                .with_child(
                    TreeNode::new(titled.clone(), NodeKind::Group).with_text(TextRef::new(TITLE)),
                ),
        )
        .expect("the ids are unique and nested");
        let (factory, _) = factory(&app);
        let mut realizer = Realizer::new(factory);

        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes");

        for id in [&page, &plain, &titled] {
            let declared = tree.get(id).expect("the node").frame == GroupFrame::Framed;
            let root = realizer.factory().native(id).expect("a peer");
            // The page holds the other two, so it shows their frame: ask its own widget only.
            if id != &page {
                assert_eq!(framed_list(&root), declared, "{id:?}");
            }
        }
        assert_eq!(
            tree.get(&plain).map(|node| node.frame),
            Some(GroupFrame::Bare)
        );
        assert_eq!(
            tree.get(&titled).map(|node| node.frame),
            Some(GroupFrame::Framed)
        );
    });
}

/// A row draws its title once, whatever frame holds it: the switch of a row of a framed group
/// and the one of a row of a bare group (the untitled groups of the Layouts page) are named by
/// that title and draw no caption of their own beside it. The core declares both the frame and
/// the caption (`row_captions`); the tree is realized as the core resolves it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_switch_draws_no_title_beside_the_one_its_row_draws_in_either_frame() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.frameDialog.rows");
        let title = Localizer::with_locale("en").text(ROW_TITLE);
        let titles = |titled: bool| -> (GroupFrame, usize) {
            let page = page();
            let owner = page.child("g");
            let row = owner.child("row");
            let mut group = TreeNode::new(owner.clone(), NodeKind::Group);
            if titled {
                group = group.with_text(TextRef::new(TITLE));
            }
            let tree = Tree::new(
                TreeNode::new(page.clone(), NodeKind::Group).with_child(
                    group.with_child(
                        TreeNode::new(row.clone(), NodeKind::ListRow)
                            .with_text(TextRef::new(ROW_TITLE))
                            .with_child(
                                TreeNode::new(row.child("control"), NodeKind::Switch)
                                    .with_text(TextRef::new(ROW_TITLE))
                                    .with_state(NodeState::Checked(false)),
                            ),
                    ),
                ),
            )
            .expect("the ids are unique and nested");
            let (factory, _) = factory(&app);
            let mut realizer = Realizer::new(factory);
            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &Localizer::with_locale("en"),
                    Placement::Containers,
                )
                .expect("the tree realizes");
            let root = realizer.factory().native(&owner).expect("the group");
            let drawn = descendants(&root)
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                .filter(|label| label.text() == title)
                .count();
            (tree.get(&owner).expect("the group").frame, drawn)
        };

        assert_eq!(
            [titles(true), titles(false)],
            [(GroupFrame::Framed, 1), (GroupFrame::Bare, 1)],
            "the row title is drawn once and the switch draws none beside it, in a framed and in a bare group"
        );
    });
}

/// The window of the node `id` the realizer made.
fn window_of(realizer: &Realizer<GtkFactory>, id: &NodeId) -> gtk4::Window {
    realizer
        .factory()
        .native(id)
        .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
        .expect("the node is a window")
}

fn realize(app: &gtk4::Application, tree: &Tree) -> (Realizer<GtkFactory>, Heard) {
    let (factory, heard) = factory(app);
    let mut realizer = Realizer::new(factory);
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the tree realizes");
    (realizer, heard)
}

/// A question is modal and fixed in size, as the core declares; Escape presses the button the
/// core names and closes nothing by itself.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_question_is_modal_and_fixed_and_escape_presses_the_declared_button() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.frameDialog.question");
        let question = reset_layouts(&window_id());
        let cancel = question.id.child("cancel");
        let tree = Tree::new(question.clone()).expect("the question is one tree");
        let (realizer, heard) = realize(&app, &tree);
        let window = window_of(&realizer, &question.id);

        assert!(window.is_modal(), "the core declares the question modal");
        assert!(!window.is_resizable(), "the core declares it fixed in size");
        assert_eq!(
            window.height_request(),
            -1,
            "the content decides the height of a question that names none"
        );

        window.present();
        settle();
        support::press_key(
            &window,
            gtk4::gdk::Key::Escape,
            gtk4::gdk::ModifierType::empty(),
        );
        settle();

        assert_eq!(
            heard.borrow().as_slice(),
            [(cancel, Edit::Press)],
            "Escape sends one press of the declared button"
        );
        assert!(
            window.is_visible(),
            "the core closes the question, not the key"
        );
        window.destroy();
    });
}

/// A dialog is modal and fixed, opens at the least height the core names, and answers Escape
/// with the press of its close button; one with no such button ignores the key.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dialog_follows_the_declared_height_and_escape() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.frameDialog.dialog");
        let window_id = window_id();
        let layout = LayoutSpec {
            min_height: Some(Measure::FormDialogMinHeight),
            ..LayoutSpec::of(NodeKind::Dialog)
        };
        let title = || TextRef::new(TITLE);
        let closable = dialog(&window_id, "closable", title(), layout, []).with_child(
            TreeNode::new(
                window_id.keyed("dialog", "closable").child("close"),
                NodeKind::Button,
            )
            .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE)),
        );
        let bare = dialog(&window_id, "plain", title(), layout, []);

        for (node, escape) in [(closable, true), (bare, false)] {
            let tree = Tree::new(node.clone()).expect("the dialog is one tree");
            let (realizer, heard) = realize(&app, &tree);
            let window = window_of(&realizer, &node.id);

            assert!(window.is_modal() && !window.is_resizable(), "{:?}", node.id);
            assert_eq!(
                u32::try_from(window.height_request()),
                Ok(GnomeHig.metric(Measure::FormDialogMinHeight)),
                "the dialog keeps the least height the core names"
            );
            window.present();
            settle();
            support::press_key(
                &window,
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty(),
            );
            settle();

            let expected: Vec<_> = escape
                .then(|| (node.id.child("close"), Edit::Press))
                .into_iter()
                .collect();
            assert_eq!(*heard.borrow(), expected, "{:?}", node.id);
            window.destroy();
        }
    });
}

/// A row of radios is anchored once, on the group of its options, which carries the anchor in
/// the tree; the radio of an option is not the row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_of_radios_is_named_once_by_the_group_that_carries_its_anchor() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.frameDialog.anchor");
        let (mut factory, _) = factory(&app);
        let row = page().keyed("row", "notification-style");
        let control = group(&row.child("control"), true, GroupFrame::Framed);
        factory.group(&resolved(&control, None));
        for label in [tessera_i18n::ids::UI_AREAS_SEARCH, TITLE] {
            let option = control.id.keyed("option", label.as_str());
            let radio = TreeNode::new(option.child("radio"), NodeKind::Radio)
                .with_text(TextRef::new(label))
                .with_state(NodeState::Checked(false));
            factory.group(&resolved(
                &group(&option, false, GroupFrame::Bare),
                Some(&control.id),
            ));
            factory.radio(&resolved(&radio, Some(&option)));
        }

        let root = factory
            .native(&control.id)
            .expect("the group of the options");
        let named: Vec<_> = descendants(&root)
            .into_iter()
            .filter(|widget| widget.widget_name() == "notification-style")
            .collect();

        assert_eq!(named.len(), 1, "one widget carries the anchor of the row");
        assert!(
            !named[0].is::<gtk4::CheckButton>(),
            "it is the group of the options, not a radio"
        );
    });
}
