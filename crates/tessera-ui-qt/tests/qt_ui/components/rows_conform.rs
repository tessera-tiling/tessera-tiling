// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt rows against the shared rows-actions table (`tessera_ui_test_support::conformance`). The table is
//! driven through the state each page owns (`operate_through_state`) under the Qt profile; the
//! peers of the window report what the reader did to that state, which the other tests of this
//! module drive. The rows the window has no control for are declared, not silent.

use crate::support::fixtures::{OpenWindow, Session};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::view_model::{PreferencesDraft, PreferencesPage, UiModel};
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::preferences::app::QtApp;
use tessera_ui_qt::profile::QtProfile;
use tessera_ui_test_support::conformance::{operate_through_state, provider_rows_conform};

/// The node of the window that holds the rows of a page.
fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// The pages of `model` as `tessera_ui` declares them, in English.
fn pages_of(model: tessera_ui::preferences::PreferencesModel) -> Vec<PreferencesPage> {
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    PreferencesDraft::from_model(ui).pages(&Localizer::with_locale("en"))
}

/// The window the core's controller runs over `session`, open on the page of `section`: its
/// peers are the ones the page is realized with.
fn app_on(session: &Session, section: SectionId) -> Rc<QtApp> {
    let app = QtApp::for_services(&session.services, &Rc::new(Localizer::with_locale("en")));
    app.post(WindowInput::Open {
        page: Some(section.id().to_owned()),
    });
    app
}

/// The node the open page of `app` anchors at `anchor`.
fn anchored_node(app: &QtApp, anchor: &str) -> Option<NodeId> {
    app.controller()
        .page()?
        .tree()
        .nodes()
        .find(|node| node.anchor.as_deref() == Some(anchor))
        .map(|node| node.id.clone())
}

/// The provider's built controls: the anchors of the real control tree the Qt profile builds
/// for the model the tests drive (`state_built_anchors` under [`QtProfile`]).
struct Built<'a> {
    prefs: &'a tessera_ui::preferences::PreferencesModel,
    localizer: &'a Rc<Localizer>,
}
impl tessera_ui_test_support::conformance::BuiltAnchors for Built<'_> {
    fn built_anchors(&self) -> Vec<String> {
        tessera_ui_test_support::conformance::state_built_anchors::<QtProfile>(
            self.prefs,
            self.localizer,
        )
    }
}

/// The rows the Qt window does not draw beyond the conditions every page has, each with the
/// reason. The order of the area rules (`rules.area-order`) and the base combinations
/// (`shortcuts.modifier-group`) are persisted rows without a `drive`: the table skips them.
const WINDOW_EXEMPTS: &[(&str, &str)] = &[];

/// The trees of the pages the window does not draw as rows: the Layouts page (its own state),
/// the Shortcuts page (its own state) and the window header with the organization switch.
fn own_trees(
    prefs: &tessera_ui::preferences::PreferencesModel,
    localizer: &Rc<Localizer>,
) -> Vec<Tree> {
    let snapshot = {
        let prefs = prefs.clone();
        move || {
            let mut ui = UiModel::for_locale("en");
            ui.preferences = prefs.clone();
            PreferencesDraft::from_model(ui)
        }
    };
    let layouts =
        tessera_ui::preferences::pages::layouts_state::LayoutsPageState::<QtProfile>::new(
            content(),
            Rc::clone(localizer),
            Box::new(snapshot),
        )
        .expect("the Layouts section has no control without a title");
    let shortcuts = tessera_ui::preferences::pages::shortcuts::ShortcutsPageState::new(
        content(),
        Rc::clone(localizer),
        Box::new({
            let prefs = prefs.clone();
            move || prefs.clone()
        }),
    );
    vec![
        layouts.tree().clone(),
        shortcuts.tree().clone(),
        header(prefs),
    ]
}

/// The window header of the shell over `prefs`: it holds the organization switch.
fn header(prefs: &tessera_ui::preferences::PreferencesModel) -> Tree {
    tessera_ui::preferences::pages::shell::shell(
        |_| true,
        SectionId::all()[0],
        Some(prefs.tiling_enabled),
    )
}

crate::support::qt_tests! {
    fn application_switch_cell_matches_the_drawn_row() {
        use crate::support::fixtures::Probe;
        let open = OpenWindow::builder().locale("en").drawn(tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::provider::Design::Kde)).edit(|model| {
            model.general.notification_style = tessera_settings::NotificationStyle::Hud;
        }).open();
        open.show(SectionId::Application);
        crate::support::settle();
        let dump = open.root.tree_dump().expect("application tree");
        let switches: Vec<String> = dump.lines().filter_map(|line| {
            let name = line.split('\t').nth(2)?;
            name.strip_prefix("settings-row-")?.strip_suffix("-switch").map(str::to_owned)
        }).collect();
        assert!(!switches.is_empty(), "application has switch rows");
        for anchor in switches {
            let cell = format!("settings-item-{anchor}");
            let row = format!("settings-row-{anchor}");
            let switch = format!("{row}-switch");
            let cell_height = open.root.item_rect(&cell).expect("switch cell")[3];
            let row_height = open.root.item_rect(&row).expect("switch row")[3];
            let switch_height = open.root.item_rect(&switch).expect("switch target")[3];
            let cell_implicit = open.number(&cell, "implicitHeight");
            let row_implicit = open.number(&row, "implicitHeight");
            assert!(switch_height >= 24.0, "{anchor}: target {switch_height}");
            assert!((cell_height - row_height).abs() <= 1.0,
                "{anchor}: cell {cell_height} (implicit {cell_implicit}), row {row_height} (implicit {row_implicit}), switch {switch_height}");
        }
    }

    /// The window realizes the rows `tessera_ui` declares for a page (`rows()`) through its Qt
    /// factory, one peer per control, and a peer reports what the reader did as
    /// `UiEvent::Control`: the window turns it into the change through `control_change` and
    /// sends it on the change channel. A disabled control sends nothing.
    fn the_window_realizes_the_full_page_through_its_peers() {
        let session = OpenWindow::builder().locale("en").session();
        let app = app_on(&session, SectionId::Mouse);
        let pages = pages_of((session.services.snapshot)());
        for section in [SectionId::Mouse, SectionId::Spacing, SectionId::Application] {
            app.post(WindowInput::SectionPicked(section));
            // A closed fold hides its rows from the realizer until the reader opens it.
            let folds: Vec<NodeId> = app
                .controller()
                .page()
                .into_iter()
                .flat_map(|page| page.tree().nodes())
                .filter(|node| {
                    node.kind == NodeKind::Fold
                        && node.state != tessera_ui::toolkit::component::NodeState::Checked(true)
                })
                .map(|node| node.id.clone())
                .collect();
            for fold in folds {
                app.post(WindowInput::Edit(fold, Edit::Press));
            }
            let peers = app.factory();
            let page = pages.iter().find(|page| page.section == section).unwrap();
            let titled: Vec<_> = page
                .controls
                .iter()
                // The tiling switch is drawn in the window's header, and the four-side padding
                // fields show only when "adjust each side" is on (`sides_row_shown`).
                .filter(|control| {
                    control.label_id.is_some()
                        && control.id != "application.tiling"
                        && tessera_ui::preferences::edit::sides_row_shown(&control.id, false)
                })
                .collect();
            assert!(!titled.is_empty(), "{section:?} has controls");
            for control in titled {
                let node = anchored_node(&app, &control.id).unwrap_or_else(|| {
                    panic!("{section:?}: {} has no node in page tree", control.id)
                });
                assert!(
                    peers.record(&node).is_some(),
                    "{section:?}: {} has no peer",
                    control.id
                );
            }
        }

        app.post(WindowInput::SectionPicked(SectionId::Mouse));
        let switch = anchored_node(&app, "general.focus-follows-mouse")
            .expect("the Mouse page has focus-follows-mouse");
        assert_eq!(
            app.factory().record(&switch).map(|record| record.kind),
            Some(NodeKind::Switch)
        );
        let target = !session.held.borrow().mouse.focus_follows_mouse;
        app.post(WindowInput::Edit(switch, Edit::Toggle(target)));
        assert_eq!(
            *session.sent.borrow(),
            [PreferencesChange::SetFocusFollowsMouse(target)]
        );

        // The notice duration applies to the overlay channel alone: off it, the page hides
        // the field, so the controller sends no change for its input.
        let hud = |model: &mut tessera_ui::preferences::PreferencesModel| {
            model.general.notification_style = tessera_settings::NotificationStyle::Hud;
        };
        let hud_session = OpenWindow::builder().locale("en").edit(hud).session();
        let hud_app = app_on(&hud_session, SectionId::Application);
        let duration = anchored_node(&hud_app, "application.hud-duration")
            .expect("the overlay Application page has hud-duration");
        app.post(WindowInput::SectionPicked(SectionId::Application));
        app.post(WindowInput::Edit(duration.clone(), Edit::Number(2500)));
        assert_eq!(session.sent.borrow().len(), 1, "a hidden control sent a change");

        hud_app.post(WindowInput::Edit(duration, Edit::Number(2500)));
        assert_eq!(
            *hud_session.sent.borrow(),
            [PreferencesChange::SetHudDuration(2500)]
        );
    }

    /// An event a peer sends while the window applies the one before it (the peers are brought
    /// to the new model then, which a native control may answer with its own signal) is not
    /// sent: one input of the reader is one event.
    fn a_peer_sends_nothing_while_its_event_is_applied() {
        let node = content().child("switch");
        let factory: Rc<RefCell<Option<QtFactory>>> = Rc::default();
        let received = Rc::new(Cell::new(0));
        let events: EventSink = {
            let (factory, received, node) = (Rc::clone(&factory), Rc::clone(&received), node.clone());
            Rc::new(move |event| {
                assert!(matches!(event, UiEvent::Control { input: Edit::Toggle(true), .. }));
                received.set(received.get() + 1);
                if let Some(factory) = factory.borrow().as_ref() {
                    factory.send(&node, Edit::Toggle(true));
                }
            })
        };
        let mut realizer = Realizer::new(QtFactory::new(events));
        let tree = Tree::new(
            TreeNode::new(content(), NodeKind::Page)
                .with_child(TreeNode::new(node.clone(), NodeKind::Switch)),
        )
        .expect("a tree");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("containers place every node");
        *factory.borrow_mut() = Some(realizer.factory().clone());
        realizer.factory().send(&node, Edit::Toggle(true));
        assert_eq!(received.get(), 1);
        // A node that is not realized has no peer to send from.
        realizer.factory().send(&content().child("gone"), Edit::Toggle(true));
        assert_eq!(received.get(), 1);
    }

    /// The Qt profile conforms to the shared rows-actions table: every row is operated through
    /// the state of its page, and a refusal the core declares shows under the row of the tree.
    fn qt_rows_conform_to_the_shared_table() {
        let mut prefs = UiModel::for_locale("en").preferences;
        prefs.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS].into_iter().collect();
        // The overlay switches apply only to the overlay channel and the smart margins only to
        // the window margins: both are disabled otherwise, and a disabled control refuses input
        // by design, so the table is driven with the overlay channel and the margins on.
        prefs.general.notification_style = tessera_settings::NotificationStyle::Hud;
        prefs.general.window_margins = true;
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut operate =
            operate_through_state::<QtProfile>(&prefs, &localizer);
        // The rows the pages do not draw under the model the tests drive (the shared
        // conditions) and those the Qt window leaves out, with the code that drops each.
        let exempt: Vec<(&str, &str)> = tessera_ui_test_support::conformance::page_conditions()
            .iter()
            .copied()
            .chain(WINDOW_EXEMPTS.iter().copied())
            .collect();
        provider_rows_conform(
            &localizer,
            &Built {
                prefs: &prefs,
                localizer: &localizer,
            },
            &exempt,
            &mut *operate,
        );
    }

    /// Every titled control of every section has a row in the tree of its page, anchored by
    /// its id: the search names it and the tree answers.
    fn qt_rows_are_anchored_at_the_ids_of_the_sections() {
        let session = OpenWindow::builder().locale("en").session();
        let state = session.state();
        let prefs = (session.services.snapshot)();
        let elsewhere: Vec<String> = own_trees(&prefs, &state.localizer())
            .iter()
            .flat_map(|tree| tree.nodes().filter_map(|node| node.anchor.clone()))
            .collect();
        let pages = pages_of(prefs);
        for page in &pages {
            let index = state
                .pages()
                .iter()
                .position(|shown| shown.section == page.section)
                .expect("the window has the page");
            let tree = state.tree(index).expect("the page has a tree");
            for control in page.controls.iter().filter(|control| {
                control.label_id.is_some()
                    && tessera_ui::preferences::edit::sides_row_shown(&control.id, false)
            }) {
                let wanted = if control.id == "rules.areas" {
                    "rules.area-order"
                } else {
                    control.id.as_str()
                };
                assert!(
                    tree.nodes().any(|node| {
                        node.anchor.as_deref() == Some(wanted)
                            || node.id.key("note") == Some(wanted)
                    }) || elsewhere.contains(&control.id),
                    "{:?}: {} has no anchor in its page tree",
                    page.section,
                    control.id
                );
            }
        }
    }

    /// The radios of a row stand the option-column gap apart, as `tessera-ui` declares, and the
    /// help line under each radio follows it flush (the caption gap).
    fn the_radios_of_a_row_keep_the_cadence_the_core_declares() {
        let open = OpenWindow::open();
        let mut columns = 0;
        for page in 0..open.state.pages().len() {
            let Some(tree) = open.state.tree(page) else {
                continue;
            };
            for node in tree.nodes() {
                if node.layout.gap != Some(Spacing::OptionColumn) {
                    continue;
                }
                let options: Vec<_> = node
                    .children
                    .iter()
                    .filter(|child| {
                        child.kind == NodeKind::Group
                            && child.children.iter().any(|part| part.kind == NodeKind::Radio)
                    })
                    .collect();
                if options.is_empty() {
                    continue;
                }
                columns += 1;
                for option in options {
                    assert_eq!(
                        option.layout.gap,
                        Some(Spacing::Caption),
                        "the help of a radio follows it flush"
                    );
                }
            }
        }
        assert!(columns > 0, "a page declares a column of radios");
    }
}
