// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The libadwaita factory realizes every kind of node of the reference trees as one peer, a
//! second realization changes those peers instead of building them again, and the libadwaita
//! table answers every semantic name.
//!
//! The kinds libadwaita has a row for are the rows of libadwaita (`AdwSwitchRow`,
//! `AdwComboRow`, `AdwSpinRow`, `AdwEntryRow` and an `AdwActionRow` carrying its button). The
//! remaining kinds have no libadwaita component, so the factory inherits the peer GTK has for
//! them: the native control of such a kind is the GTK control the plain look uses.
//!
//! The widgets need a display and the library: the `all` live session runs `cargo test -p
//! tessera-ui-adwaita --test peer_factory`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rows::{popup_help_id, popup_id, rows};
use tessera_ui::toolkit::component::{
    ChoiceOption, NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{ControlKind, ControlOption, PreferencesDraft};
use tessera_ui_adwaita::AdwProfile;
use tessera_ui_adwaita::peers::AdwFactory;
use tessera_ui_adwaita::platform::loader::Adw;
use tessera_ui_gtk_toolkit::peers::PeerRecord;
use tessera_ui_gtk_toolkit::preferences::LookFactory;
use tessera_ui_tables::adwaita::Libadwaita;

const DISPLAY_PROFILES: &[&str] = &["x11-bare", "x11", "all"];

/// The loaded libadwaita, or `None` after announcing the test as UNRUN.
fn libadwaita(test: &str) -> Option<Adw> {
    libadwaita_for(test, DISPLAY_PROFILES)
}

fn libadwaita_for(test: &str, profiles: &[&str]) -> Option<Adw> {
    if !support::test_env::require_profile(test, profiles) {
        return None;
    }
    let look = tessera_ui_linux_test_support::adwaita::widget_suite_look();
    if look.is_none() {
        support::test_env::unrun(test, "libadwaita", "libadwaita look is unavailable");
    }
    look.map(|look| look.adw())
}

fn application() -> gtk4::Application {
    gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.AdwPeerFactoryTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

fn realizer(adw: Adw, app: &gtk4::Application) -> Realizer<AdwFactory> {
    reporting(adw, app, Rc::new(|_| {}))
}

fn reporting(adw: Adw, app: &gtk4::Application, sink: EventSink) -> Realizer<AdwFactory> {
    let factory = AdwFactory::new(adw, app, Rc::new(crate::support::en_localizer()), sink)
        .expect("libadwaita initializes");
    Realizer::new(factory)
}

fn realize(realizer: &mut Realizer<AdwFactory>, tree: &Tree, locale: &str) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale(locale),
            Placement::Containers,
        )
        .expect("a reference tree realizes with container placement");
}

fn inventory(realizer: &Realizer<AdwFactory>) -> Vec<PeerRecord> {
    realizer
        .factory()
        .inventory()
        .into_iter()
        .map(|peer| {
            if realizer.factory().dialog(&peer.id).is_some() {
                PeerRecord {
                    native: Some("AdwAlertDialog"),
                    ..peer
                }
            } else {
                peer
            }
        })
        .collect()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_node_of_the_reference_trees_gets_the_native_control_of_its_kind() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("every_node_of_the_reference_trees_gets_the_native_control")
        else {
            return;
        };
        let app = application();
        for tree in reference_trees() {
            let mut realizer = realizer(adw.clone(), &app);

            realize(&mut realizer, &tree, "en");

            // A closed fold hands no peer to its body: the realized nodes are what a peer is made for.
            let expected: Vec<_> = tree
                .realized_nodes(false)
                .map(|node| {
                    let parent = tree
                        .nodes()
                        .find(|above| above.children.iter().any(|child| child.id == node.id))
                        .map(|above| above.kind);
                    let role = AdwProfile::role_at(&RoleSite::of_tree(node, parent));
                    (node.id.clone(), node.kind, role)
                })
                .collect();
            let made: Vec<_> = inventory(&realizer)
                .into_iter()
                .map(|peer| (peer.id, peer.kind, peer.native))
                .collect();
            assert_eq!(made, expected);

            // The peers conform to the tree: a name the node declares is the one the native
            // widget carries as its Label (the role and the kind are the table above). A name
            // only `node.text` gives is composed by the widget's own children, so it is not
            // the Label property of the peer.
            let localizer = crate::support::en_localizer();
            for node in tree.realized_nodes(false) {
                let Some(name) = node.accessible_name.as_ref() else {
                    continue;
                };
                let expected = name.resolve(&localizer);
                let widget = realizer
                    .factory()
                    .native(&node.id)
                    .unwrap_or_else(|| panic!("{:?}: no native peer", node.id));
                assert_eq!(
                    support::accessible_property_text(&widget, gtk4::AccessibleProperty::Label)
                        .as_deref(),
                    Some(expected.as_str()),
                    "{:?}: accessible name of the {:?} peer",
                    node.id,
                    node.kind
                );
            }
        }
    });
}

/// A choice in a group is an `AdwComboRow`: the group draws its rows in a `GtkListBox`, and a
/// combo row belongs in a list. A choice in the row of a list is the plain drop-down: the row
/// is a `GtkListBoxRow`, and libadwaita lets a combo row live only in a `GtkListBox`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_choice_is_a_combo_row_in_a_group_and_a_drop_down_in_the_row_of_a_list() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_choice_is_a_combo_row_in_a_group_and_a_drop_down_in_the_row")
        else {
            return;
        };
        let app = application();
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let group = content.child("group");
        let list = content.child("list");
        let row = list.keyed("row", "one");
        let lang = group.keyed("row", "lang");
        let in_group = TreeNode::new(lang.child("control"), NodeKind::Choice).with_options(
            [ChoiceOption {
                key: "one".to_owned(),
                text: TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE),
                accessible_name: None,
            }],
            None,
        );
        let in_row = TreeNode::new(row.child("more"), NodeKind::Choice).with_options(
            [ChoiceOption {
                key: "one".to_owned(),
                text: TextRef::new(tessera_i18n::ids::UI_LABEL_LANGUAGE),
                accessible_name: None,
            }],
            None,
        );
        let tree =
            TreeNode::new(window.clone(), NodeKind::Window).with_child(
                TreeNode::new(content.clone(), NodeKind::Page)
                    .with_child(TreeNode::new(group.clone(), NodeKind::Group).with_child(
                        TreeNode::new(lang.clone(), NodeKind::ListRow).with_child(in_group),
                    ))
                    .with_child(TreeNode::new(list.clone(), NodeKind::List).with_child(
                        TreeNode::new(row.clone(), NodeKind::ListRow).with_child(in_row),
                    )),
            );
        let tree = Tree::new(tree).expect("the ids are unique and nested");
        let mut realizer = realizer(adw, &app);

        realize(&mut realizer, &tree, "en");

        let native = |id: &NodeId| realizer.factory().native(id).expect("a native widget");
        assert_eq!(
            native(&lang.child("control")).type_().name(),
            "AdwComboRow",
            "a choice in a group is a combo row"
        );
        assert_eq!(
            native(&row.child("more")).type_().name(),
            "GtkDropDown",
            "a choice in the row of a list is the plain drop-down"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_second_realization_updates_the_peers_it_has() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_second_realization_updates_the_peers_it_has") else {
            return;
        };
        let app = application();
        let tree = reference_trees()
            .into_iter()
            .next()
            .expect("the first reference tree is the Preferences window");
        let mut realizer = realizer(adw, &app);
        let title = |locale: &str| Localizer::with_locale(locale).text("ui-preferences-title");
        let titles = || -> Vec<String> {
            gtk4::Window::list_toplevels()
                .into_iter()
                .filter_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .filter_map(|window| window.title())
                .map(Into::into)
                .collect()
        };
        // Windows other tests left open count the same before and after.
        let open = |locale: &str| titles().iter().filter(|t| **t == title(locale)).count();
        let (english_before, portuguese_before) = (open("en"), open("pt-BR"));

        realize(&mut realizer, &tree, "en");
        let made = inventory(&realizer);
        realize(&mut realizer, &tree, "pt-BR");

        assert_eq!(inventory(&realizer), made, "no peer was made again");
        assert_ne!(title("en"), title("pt-BR"), "the two languages differ");
        assert_eq!(open("pt-BR"), portuguese_before + 1);
        assert_eq!(open("en"), english_before);
    });
}

#[test]
fn the_table_gives_every_name_a_native_value_in_the_order_libadwaita_has_them() {
    let table = Libadwaita;

    assert!(table.spacing(Spacing::Related) > table.spacing(Spacing::Tight));
    assert!(table.spacing(Spacing::Section) >= table.spacing(Spacing::Related));
    assert!(table.control_size(ControlSize::Regular) > table.control_size(ControlSize::Compact));
    assert!(table.text(Text::Title) > table.text(Text::Body));
    assert!(table.text(Text::Body) > table.text(Text::Caption));
    for name in Spacing::ALL
        .iter()
        .filter(|name| !matches!(**name, Spacing::ListRowGap | Spacing::Caption))
    {
        assert!(table.spacing(*name) > 0, "{name:?}");
    }
    // The core: a native boxed list puts no gap between its rows, and the rows of an
    // `AdwPreferencesGroup` touch (the list draws its own separators).
    assert_eq!(table.spacing(Spacing::ListRowGap), 0);
    for name in Text::ALL {
        assert!(table.text(*name) > 0, "{name:?}");
    }
    for name in Measure::ALL {
        let value = table.metric(*name);
        assert!(value > 0 || *name == Measure::HeaderGap, "{name:?}");
    }
}

#[test]
fn a_row_of_the_table_holds_its_regular_control() {
    let table = Libadwaita;

    assert!(table.control_size(ControlSize::Regular) <= table.metric(Measure::MinRowHeight));
}

/// a pop-up choice is an `AdwComboRow` listing its options, in the group of the
/// pop-up as a row of its own, with a label right under it that reads the help of the option it
/// shows; a new selection, in another language, relists and reselects that one combo row and
/// changes that one label in place; an option with no help takes the label away, and an
/// explained one brings it back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_popup_lists_its_options_and_its_help_follows_the_selection() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("a_popup_lists_its_options_and_its_help_follows_the_selection")
        else {
            return;
        };
        let app = application();
        let english = crate::support::en_localizer();
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let (mut page, at) = PreferencesDraft::for_locale("en")
            .pages(&english)
            .into_iter()
            .find_map(|page| {
                let at = page.controls.iter().position(|control| {
                    let helps: Vec<_> = control.options.iter().map(|o| o.description_id).collect();
                    matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
                        && helps.iter().any(|help| help.is_some() && *help != helps[0])
                })?;
                Some((page, at))
            })
            .expect("a choice has two options with their own help");
        let options = &mut page.controls[at].options;
        let first = options[0].clone();
        let second = options
            .iter()
            .position(|option| option.description_id != first.description_id)
            .expect("a second help");
        let unexplained = options.len();
        options.push(ControlOption {
            label: "unexplained".to_owned(),
            description_id: None,
            description: String::new(),
            ..first.clone()
        });
        while options.len() <= AdwProfile::FEW_OPTIONS {
            options.push(first.clone());
        }
        let control = page.controls[at].clone();
        let (popup, help) = (
            popup_id(&content, &control),
            popup_help_id(&content, &control),
        );
        let tree = |chosen: usize| {
            let mut shown = page.clone();
            shown.controls[at].value = control.options[chosen].label.clone();
            let nodes = rows::<AdwProfile>(&content, &shown).expect("the page has rows");
            let root = TreeNode::new(window.clone(), NodeKind::Window)
                .with_child(TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes));
            Tree::new(root).expect("the ids are unique and nested")
        };
        let listed = |combo: &gtk4::Widget| -> Vec<String> {
            let list = combo.property::<Option<gtk4::StringList>>("model");
            let list = list.expect("a list of strings");
            (0..list.n_items())
                .filter_map(|at| list.string(at).map(Into::into))
                .collect()
        };
        let selected = |combo: &gtk4::Widget| combo.property::<u32>("selected");
        let labels = |locale: &str| -> Vec<String> {
            let localizer = Localizer::with_locale(locale);
            control
                .options
                .iter()
                .map(|o| localizer.text(o.label_id))
                .collect()
        };
        let help_of = |locale: &str, chosen: usize| {
            let id = control.options[chosen].description_id;
            Localizer::with_locale(locale).text(id.expect("an explained option"))
        };
        let mut realizer = realizer(adw, &app);

        realize(&mut realizer, &tree(0), "en");
        let made = inventory(&realizer);
        let native = |id: &NodeId| realizer.factory().native(id).expect("a native widget");
        let combo = native(&popup);
        assert_eq!(combo.type_().name(), "AdwComboRow");
        let label = native(&help).downcast::<gtk4::Label>().expect("a label");
        // AdwFactory wraps a standalone AdwComboRow in its own GtkListBox inside the popup group.
        let popup_holder = combo
            .parent()
            .expect("the combo row sits in its own list box");
        assert_eq!(popup_holder.type_().name(), "GtkListBox");
        assert_eq!(popup_holder.parent(), label.parent(), "one group");
        assert_eq!(
            popup_holder.next_sibling().as_ref(),
            Some(label.upcast_ref()),
            "the help is under"
        );
        assert_eq!(listed(&combo), labels("en"), "one item per option");
        assert_eq!(selected(&combo), 0);
        assert_eq!(label.text(), help_of("en", 0));

        realize(&mut realizer, &tree(second), "pt-BR");
        assert_eq!(inventory(&realizer), made, "no peer was made again");
        assert_eq!(
            realizer.factory().native(&help),
            Some(label.clone().upcast())
        );
        assert_ne!(labels("en"), labels("pt-BR"), "the two languages differ");
        assert_eq!(
            listed(&combo),
            labels("pt-BR"),
            "the same combo row relists"
        );
        assert_eq!(
            selected(&combo),
            u32::try_from(second).expect("a small index")
        );
        assert_eq!(
            label.text(),
            help_of("pt-BR", second),
            "the same label follows"
        );

        realize(&mut realizer, &tree(unexplained), "pt-BR");
        let chosen = u32::try_from(unexplained).expect("a small index");
        assert_eq!(selected(&combo), chosen);
        assert!(
            popup_holder.next_sibling().is_none(),
            "no help under the pop-up"
        );

        realize(&mut realizer, &tree(second), "pt-BR");
        let label = realizer.factory().native(&help).expect("a help again");
        assert_eq!(
            popup_holder.next_sibling().as_ref(),
            Some(label.upcast_ref()),
            "under again"
        );
        let label = label.downcast::<gtk4::Label>().expect("a label");
        assert_eq!(label.text(), help_of("pt-BR", second));
    });
}

/// The rows of one list: a switch, a number, an entry and a button, each the control of its
/// `row:<id>` row, holding the values given.
fn controls(on: bool, number: u32, text: &str) -> Tree {
    let page = NodeId::root(Surface::Preferences).child("page");
    let list = page.child("list");
    let title = || TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE);
    let line = |id: &str, kind: NodeKind, state: NodeState| {
        let row = list.keyed("row", id);
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_text(title())
            .with_child(
                TreeNode::new(row.child("control"), kind)
                    .with_text(title())
                    .with_state(state),
            )
    };
    let number = NumberState {
        value: number,
        low: 2,
        high: 40,
        step: 2,
        draft: None,
    };
    let list = TreeNode::new(list.clone(), NodeKind::List)
        .with_child(line("tiling.on", NodeKind::Switch, NodeState::Checked(on)))
        .with_child(line(
            "tiling.gap",
            NodeKind::Number,
            NodeState::Number(number),
        ))
        .with_child(line(
            "tiling.name",
            NodeKind::Entry,
            NodeState::Text(text.to_owned()),
        ))
        .with_child(line("tiling.reset", NodeKind::Button, NodeState::None));
    Tree::new(TreeNode::new(page, NodeKind::Page).with_child(list)).expect("the ids are unique")
}

/// Each control is the libadwaita row of its kind, named by the id of its control and showing
/// the value of the tree; what the user does reports `UiEvent::Control`, and a value of the tree
/// (a new realization, or a refresh after a refusal) reports nothing.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rows_show_the_tree_and_report_the_user_input() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("the_rows_show_the_tree_and_report_the_user_input") else {
            return;
        };
        let app = application();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink: EventSink = {
            let seen = Rc::clone(&seen);
            Rc::new(move |event| seen.borrow_mut().push(event))
        };
        let mut realizer = reporting(adw, &app, sink);
        realize(&mut realizer, &controls(true, 10, "main"), "en");
        let list = NodeId::root(Surface::Preferences)
            .child("page")
            .child("list");
        let control = |id: &str| list.keyed("row", id).child("control");
        let native = |id: &str| {
            let row = realizer.factory().native(&control(id)).expect("a widget");
            assert_eq!(
                row.widget_name().as_str(),
                id,
                "named by the id of its control"
            );
            row
        };
        let (switch, number, entry, button) = (
            native("tiling.on"),
            native("tiling.gap"),
            native("tiling.name"),
            native("tiling.reset"),
        );
        let title = crate::support::en("ui-label-window-margin-size");
        for (row, kind) in [
            (&switch, "AdwSwitchRow"),
            (&number, "AdwSpinRow"),
            (&entry, "AdwEntryRow"),
            (&button, "AdwActionRow"),
        ] {
            assert_eq!(row.type_().name(), kind);
            assert_eq!(row.property::<String>("title"), title);
        }
        let adjustment = number.property::<gtk4::Adjustment>("adjustment");
        assert_eq!(
            (adjustment.lower(), adjustment.step_increment()),
            (2.0, 2.0)
        );
        assert_eq!(
            adjustment.upper(),
            f64::from(u32::MAX),
            "the box takes what the range refuses, so the tree can refuse it"
        );
        assert!(switch.property::<bool>("active"));
        assert_eq!(number.property::<f64>("value"), 10.0);
        assert_eq!(entry.property::<String>("text"), "main");
        let action = button.property::<Option<gtk4::Widget>>("activatable-widget");
        let action = action.and_downcast::<gtk4::Button>().expect("a button");
        assert_eq!(action.label().as_deref(), Some(title.as_str()));
        assert!(seen.borrow().is_empty(), "a value of the tree is no input");

        switch.set_property("active", false);
        number.set_property("value", 14.0);
        entry.set_property("text", "side");
        entry.emit_by_name::<()>("entry-activated", &[]);
        action.emit_clicked();
        let input = |id: &str, input: Edit| UiEvent::Control {
            node: control(id),
            input,
        };
        assert_eq!(
            *seen.borrow(),
            [
                input("tiling.on", Edit::Toggle(false)),
                input("tiling.gap", Edit::Number(14)),
                input("tiling.name", Edit::Text("side".to_owned())),
                input("tiling.reset", Edit::Press),
            ]
        );

        // The session refused the switch: the refresh shows the value the tree still holds.
        realizer.refresh(&control("tiling.on"));
        assert!(switch.property::<bool>("active"));
        realize(&mut realizer, &controls(true, 20, "other"), "en");
        assert_eq!(number.property::<f64>("value"), 20.0);
        assert_eq!(entry.property::<String>("text"), "other");
        assert_eq!(seen.borrow().len(), 4, "a value of the tree is no input");
    });
}

/// The tray and the notification are realized by the freedesktop renderer, as under plain GTK:
/// the factory's peers are its backends, they are available, and the tray draws with the values
/// of the realization. What the item shows (label, shortcut hint, attention) is mapped from the
/// tree by that renderer's own tests.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_and_the_notification_are_realized_by_the_freedesktop_renderer() {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
    use tessera_ui::toolkit::tray::{notification_of, tray_menu};
    use tessera_ui::tray::{TrayAvailability, TrayMenuModel};
    use tessera_ui::{NativeNotificationBackend, NativeTrayBackend, NotificationAvailability};
    use tessera_ui_gtk_toolkit::peers::{SniTrayBackend, SystemNotificationBackend};

    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("the_tray_and_the_notification_are_realized") else {
            return;
        };
        let app = application();
        let mut factory = AdwFactory::new(
            adw,
            &app,
            Rc::new(crate::support::en_localizer()),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");
        let taller = DrawnValues {
            tray_thumbnail: Rect::new(0, 0, 160, 160).expect("a valid area"),
            ..DrawnValues::DEFAULT
        };
        let node_of = |tree: &Tree| {
            ResolvedNode::of(
                tree.root(),
                None,
                0,
                Position::Frame(tessera_ui::toolkit::layout::Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                }),
                &crate::support::en_localizer(),
                Rc::new(taller),
            )
        };
        let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide]);

        let tray: SniTrayBackend = factory.tray_menu(&node_of(&tray_menu(&model)));
        let notifier: SystemNotificationBackend = factory.notification(&node_of(&notification_of(
            "Tessera",
            tessera_ui::hud::HudNotice::told(
                tessera_ui::toolkit::component::Level::Info,
                "Layout: Tall",
            ),
        )));

        assert!(matches!(
            NativeTrayBackend::availability(&tray),
            TrayAvailability::Available
        ));
        assert!(matches!(
            NativeNotificationBackend::availability(&notifier),
            NotificationAvailability::Available
        ));
        assert_eq!(
            tray.layout_thumbnail_rgba(LayoutId::Tall).len(),
            30 * 30 * 4,
            "the thumbnail follows the values of the realization"
        );
    });
}

/// The help of a notification style option is the subtitle its radio row shows; the row
/// describes itself with it for readers.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_option_radio_row_carries_its_help_as_subtitle_and_description() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita("an_option_radio_row_carries_its_help") else {
            return;
        };
        let app = application();
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let draft: tessera_ui::preferences::pages::state::Snapshot = Box::new(|| {
            tessera_ui::view_model::PreferencesDraft::from_model(
                tessera_ui::view_model::UiModel::for_locale("en"),
            )
        });
        let state =
            tessera_ui::preferences::pages::settings_state::SettingsState::<AdwProfile>::new(
                content,
                tessera_ui::preferences::navigation::SectionId::Application,
                Rc::new(crate::support::en_localizer()),
                draft,
            )
            .expect("the Application page builds");
        let tree = state.tree().clone();
        let mut realizer = realizer(adw, &app);
        realize(&mut realizer, &tree, "en");
        let helps: Vec<_> = tree
            .nodes()
            .filter(|node| {
                let id = node.id.to_string();
                id.contains("option:ui-notification-style-") && id.ends_with("/help")
            })
            .collect();
        assert!(!helps.is_empty(), "the page declares option help notes");
        for help in helps {
            let text = help
                .text
                .as_ref()
                .expect("a help note has text")
                .resolve(&crate::support::en_localizer());
            let note = realizer.factory().native(&help.id).expect("a help peer");
            let row = std::iter::successors(note.parent(), |w| w.parent())
                .find(|w| w.type_().name() == "AdwActionRow")
                .unwrap_or_else(|| panic!("{}: no action row above the help", help.id));
            assert_eq!(
                row.property::<String>("subtitle"),
                text,
                "{}: the row subtitle",
                help.id
            );
            assert_eq!(
                support::accessible_property_text(&row, gtk4::AccessibleProperty::Description)
                    .as_deref(),
                Some(text.as_str()),
                "{}: the row description",
                help.id
            );
        }
    });
}

#[test]
#[ignore = "live session: needs GTK and libadwaita"]
fn an_entry_keeps_its_title_and_limited_description() {
    use tessera_ui::preferences::pages::rows::{LINE_ROW, card_at, row_help};

    fn visible_label(root: &gtk4::Widget, text: &str) -> bool {
        root.get_visible()
            && (root
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == text)
                || std::iter::successors(root.first_child(), |child| child.next_sibling())
                    .any(|child| visible_label(&child, text)))
    }

    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let Some(adw) = libadwaita_for(
            "an_entry_keeps_its_title_and_limited_description",
            support::DISPLAY_PROFILES,
        ) else {
            return;
        };
        let app = application();
        let mut realizer = realizer(adw, &app);
        for limited in [true, false] {
            let page = NodeId::root(Surface::Preferences).child("page");
            let card = page.child("card");
            let row = card.keyed("row", if limited { "limited" } else { "plain" });
            let title = || TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING);
            let mut note = row_help(
                row.child("description"),
                TextRef::new(tessera_i18n::ids::UI_DISABLED_PADDING_UNEVEN),
            );
            if !limited {
                note.layout.wrap_at = None;
            }
            let line = TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_layout(LINE_ROW)
                .with_text(title())
                .with_child(note)
                .with_child(
                    TreeNode::new(row.child("control"), NodeKind::Entry)
                        .with_text(title())
                        .with_state(NodeState::Text("4".to_owned())),
                );
            let tree = Tree::new(
                TreeNode::new(page, NodeKind::Page).with_child(card_at(card, vec![line])),
            )
            .unwrap();
            realize(&mut realizer, &tree, "en");
            let native = realizer.factory().native(&row).unwrap();
            let entry = realizer.factory().native(&row.child("control")).unwrap();
            assert_eq!(entry.type_().name(), "AdwEntryRow");
            assert!(visible_label(&native, &support::en("ui-label-padding")));
            assert!(visible_label(
                &native,
                &support::en("ui-disabled-padding-uneven")
            ));
        }
    });
}
