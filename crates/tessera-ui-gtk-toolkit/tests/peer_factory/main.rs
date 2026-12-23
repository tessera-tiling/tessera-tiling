// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The GTK factory realizes every kind of node of the reference trees as one peer of the
//! native control GTK has for it, and a second realization changes those peers instead of
//! building them again; the translation table answers every semantic name.
//!
//! The widgets need a display: the `all` live session runs `cargo test -p tessera-ui-gtk --test
//! peer_factory`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

mod app_glyph;
mod box_only_number;
mod button_one_line;
mod form_row_group;
mod help_limit;
mod overlays;
mod own_app_icon;
mod owner_hide;
mod peer_span_compact;
mod row_columns;
mod scrolling_list_compact_cap;
mod slider_wheel;
mod spacing_row;
mod split_columns;
mod symbol_glyph;
mod text_edits;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rows::{control_id, popup_help_id, popup_id, rows};
use tessera_ui::toolkit::component::{ChoiceOption, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::input::control_change;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Color, ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{ControlKind, ControlOption, PreferencesDraft};
use tessera_ui_gtk_toolkit::peers::{GtkFactory, PeerRecord, launcher_image};
use tessera_ui_gtk_toolkit::profile::GtkProfile;
use tessera_ui_tables::gtk::GnomeHig;

fn application() -> gtk4::Application {
    gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.PeerFactoryTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build()
}

fn realizer_with(app: &gtk4::Application, sink: EventSink) -> Realizer<GtkFactory> {
    Realizer::new(GtkFactory::new(
        app,
        Rc::new(Localizer::with_locale("en")),
        sink,
    ))
}

fn realizer(app: &gtk4::Application) -> Realizer<GtkFactory> {
    realizer_with(app, Rc::new(|_| {}))
}

fn realize(
    realizer: &mut Realizer<GtkFactory>,
    tree: &tessera_ui::toolkit::component::Tree,
    locale: &str,
) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale(locale),
            Placement::Containers,
        )
        .expect("a reference tree realizes with container placement");
}

fn inventory(realizer: &Realizer<GtkFactory>) -> Vec<PeerRecord> {
    realizer.factory().inventory().to_vec()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn monitor_selector_chips_track_the_monitor_count() {
    use tessera_ui::toolkit::component::{MonitorRect, MonitorTopology, PreviewFrame};

    fn tree(scope: &NodeId, widths: &[u32]) -> Tree {
        let mut x = 0;
        let monitors = widths
            .iter()
            .enumerate()
            .map(|(index, &width)| {
                let monitor = MonitorRect {
                    id: index as u32,
                    name: format!("Monitor {index}"),
                    connector: None,
                    x,
                    y: 0,
                    width,
                    height: 100,
                    active: index == 0,
                    focused: index == 0,
                };
                x += width as i32;
                monitor
            })
            .collect();
        let topology = MonitorTopology { monitors };
        let children: Vec<_> = topology
            .monitors
            .iter()
            .map(|monitor| {
                TreeNode::new(
                    scope.keyed("monitor", monitor.id.to_string()),
                    NodeKind::Chip,
                )
                .with_text(TextRef::verbatim(monitor.name.clone()))
            })
            .collect();
        Tree::new(
            TreeNode::new(scope.clone(), NodeKind::Group)
                .with_preview(PreviewFrame::monitor_topology(topology.aspect()))
                .with_monitor_topology(topology)
                .with_children(children),
        )
        .expect("a monitor topology tree")
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let scope = NodeId::root(Surface::Preferences).child("monitor-scope");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree(&scope, &[100, 300]), "en");
        let group = realizer.factory().native(&scope).expect("selector");
        let chips = |root: &gtk4::Widget| {
            let (mut count, mut stack) = (0, vec![root.clone()]);
            while let Some(widget) = stack.pop() {
                count += usize::from(widget.is::<gtk4::ToggleButton>());
                let mut child = widget.first_child();
                while let Some(next) = child {
                    child = next.next_sibling();
                    stack.push(next);
                }
            }
            count
        };
        assert_eq!(chips(&group), 2);

        realize(&mut realizer, &tree(&scope, &[100, 100, 100]), "en");
        assert_eq!(chips(&group), 3);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_node_of_the_reference_trees_gets_the_native_control_of_its_kind() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        for tree in reference_trees() {
            let mut realizer = realizer(&app);

            realize(&mut realizer, &tree, "en");

            let expected: Vec<_> = tree
                .realized_nodes(false)
                .map(|node| {
                    let parent = tree
                        .nodes()
                        .find(|above| above.children.iter().any(|child| child.id == node.id))
                        .map(|above| above.kind);
                    let role = GtkProfile::role_at(&RoleSite::of_tree(node, parent));
                    (node.id.clone(), node.kind, role)
                })
                .collect();
            let made: Vec<_> = inventory(&realizer)
                .into_iter()
                .map(|peer| (peer.id, peer.kind, peer.native))
                .collect();
            assert_eq!(made, expected);
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_second_realization_updates_the_peers_it_has() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees()
            .into_iter()
            .next()
            .expect("the first reference tree is the Preferences window");
        let mut realizer = realizer(&app);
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
#[ignore = "live session: run with --ignored under the live-session harness"]
fn peer_factory_conforms_to_reference_trees() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees().swap_remove(0);
        let shown = support::conformance::Shown::new(&app, &tree, &DrawnValues::DEFAULT);
        let inventory = support::conformance::Named::new(&shown, &tree);
        tessera_ui_test_support::conformance::assert_tolerance_ratchet(
            "tessera-ui-gtk",
            &inventory,
        );
        tessera_ui_test_support::conformance::assert_peers_conform::<GtkProfile>(
            &tree, &GnomeHig, &inventory,
        );
        shown.windows.iter().for_each(gtk4::Window::destroy);

        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        let shown = support::conformance::Shown::new(&app, &poisoned, &DrawnValues::DEFAULT);
        let inventory = support::conformance::Named::new(&shown, &poisoned);
        tessera_ui_test_support::conformance::assert_names_follow_tree(
            "tessera-ui-gtk",
            &poisoned,
            &inventory,
        );
        shown.windows.iter().for_each(gtk4::Window::destroy);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn peer_factory_probe_updates_on_core_edit() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees().swap_remove(0);
        let other = tessera_ui_test_support::test_support::restructured(&tree);
        let before = support::conformance::read(&app, &tree, &DrawnValues::DEFAULT);
        let after = support::conformance::read(
            &app,
            &other,
            &tessera_ui_test_support::test_support::DRAWN_PROBE,
        );
        let (before, after) =
            tessera_ui_test_support::test_support::probe_scope(&tree, &before, &after);
        tessera_ui_test_support::conformance::assert_probe_follows(&before, &after, &[]);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_at_most_window_width_resets_the_default_height_to_natural() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees()
            .into_iter()
            .find(|tree| tree.nodes().any(|node| node.kind == NodeKind::Dialog))
            .expect("a reference tree holds a dialog");
        let mut realizer = realizer(&app);
        let title = Localizer::with_locale("en").text("ui-shortcut-dialog-restore");
        let dialogs = || -> Vec<gtk4::Window> {
            gtk4::Window::list_toplevels()
                .into_iter()
                .filter_map(|window| window.downcast::<gtk4::Window>().ok())
                .filter(|window| window.title().is_some_and(|t| t == title))
                .collect()
        };
        // Windows other tests left open are not this realization's.
        let before = dialogs();
        realize(&mut realizer, &tree, "en");
        let dialog = dialogs()
            .into_iter()
            .find(|window| !before.contains(window))
            .expect("the realization made the dialog window");
        dialog.set_default_size(333, 444);

        // A tree equal to the last updates nothing, so the second one differs in its language.
        realize(&mut realizer, &tree, "pt-BR");

        let (width, height) = dialog.default_size();
        let metric = GnomeHig.metric(Measure::PopupMaxWidth);
        assert_eq!(u32::try_from(width), Ok(metric));
        assert_ne!(height, 444, "the height the window had is not kept");
        assert!(height <= 0, "the default height is the natural one");
    });
}

#[test]
fn the_table_gives_every_name_a_native_value_in_the_order_the_hig_has_them() {
    let table = GnomeHig;

    assert!(table.spacing(Spacing::Related) > table.spacing(Spacing::Tight));
    assert!(table.spacing(Spacing::Section) >= table.spacing(Spacing::Related));
    assert!(table.control_size(ControlSize::Regular) > table.control_size(ControlSize::Compact));
    assert!(table.text(Text::Title) > table.text(Text::Body));
    assert!(table.text(Text::Body) > table.text(Text::Caption));
    for name in Spacing::ALL {
        // A caption follows its label flush (`.check small`): zero is its value.
        assert!(
            table.spacing(*name) > 0 || *name == Spacing::Caption,
            "{name:?}"
        );
    }
    for name in Text::ALL {
        assert!(table.text(*name) > 0, "{name:?}");
    }
    for name in ControlSize::ALL {
        assert!(table.control_size(*name) > 0, "{name:?}");
    }
    for name in Measure::ALL {
        let value = table.metric(*name);
        assert!(value > 0 || *name == Measure::HeaderGap, "{name:?}");
    }
}

#[test]
fn every_colour_role_is_a_named_colour_of_the_theme() {
    for name in Color::ALL {
        let css = GnomeHig.color(*name);

        assert!(
            css.starts_with('@') || css.starts_with("alpha(@"),
            "{name:?} is {css}, not a named colour"
        );
    }
}

/// The icon a launcher the system does not know gets: the generic executable icon.
const GENERIC_LAUNCHER_ICON: &str = "application-x-executable-symbolic";

/// An icon of the shipped resource bundle, which the theme has once the bundle is registered.
const SHIPPED_ICON: &str = "app.tesseratiling.Tessera-rules-symbolic";

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_launcher_the_system_does_not_know_gets_the_generic_executable_icon() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");

        let image = launcher_image(&gio::AppInfo::all(), "no-such-launcher.desktop", 32);

        assert_eq!(image.icon_name().as_deref(), Some(GENERIC_LAUNCHER_ICON));
        assert_eq!(image.pixel_size(), 32);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_name_the_theme_has_is_the_icon_of_the_image() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let bytes = gtk4::glib::Bytes::from_static(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/tessera-icons.gresource"
        )));
        gio::resources_register(&gio::Resource::from_data(&bytes).expect("icon resource"));
        let display = gtk4::gdk::Display::default().expect("a display");
        gtk4::IconTheme::for_display(&display)
            .add_resource_path("/app/tesseratiling/Tessera/icons");

        let image = launcher_image(&gio::AppInfo::all(), SHIPPED_ICON, 16);

        assert_eq!(image.icon_name().as_deref(), Some(SHIPPED_ICON));
        assert_eq!(image.pixel_size(), 16);
    });
}

/// A sink that keeps every event it is given.
fn recorder() -> (EventSink, Rc<RefCell<Vec<UiEvent>>>) {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    (Rc::new(move |event| sink.borrow_mut().push(event)), events)
}

/// The focus-follows-mouse switch of the Mouse page, realized from `rows()`, sends its node
/// and the toggle it read; `control_change` turns that into the change the legacy
/// `build_mouse_tab` row emitted for the same switch. Realizing the tree sends nothing.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_toggle_switch_realized_by_rows_emits_the_same_preferences_change_the_legacy_row_did() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let english = Localizer::with_locale("en");
        let draft = PreferencesDraft::for_locale("en");
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let page = draft
            .pages(&english)
            .into_iter()
            .find(|page| page.section == SectionId::Mouse)
            .expect("a Mouse page");
        let control = page
            .controls
            .iter()
            .find(|control| ControlId::parse(&control.id) == Some(ControlId::FocusFollowsMouse))
            .expect("the focus-follows-mouse row");
        let switch_id = control_id(&content, control);
        let nodes = rows::<GtkProfile>(&content, &page).expect("the page has rows");
        let root = TreeNode::new(window.clone(), NodeKind::Window)
            .with_child(TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes));
        let tree = Tree::new(root).expect("the ids are unique and nested");
        let (sink, events) = recorder();
        let mut realizer = realizer_with(&app, sink);

        realize(&mut realizer, &tree, "en");
        assert_eq!(*events.borrow(), [], "realizing the tree sends nothing");
        let switch = realizer
            .factory()
            .native(&switch_id)
            .and_downcast::<gtk4::Switch>()
            .expect("the control is a switch");
        // An animated switch toggles on a frame tick, which a window off screen never gets.
        if let Some(settings) = gtk4::Settings::default() {
            settings.set_gtk_enable_animations(false);
        }
        switch.activate();

        let changes: Vec<_> = events
            .borrow()
            .iter()
            .filter_map(|event| match event {
                UiEvent::Control { node, input } => control_change(
                    tree.get(node)?,
                    input.clone(),
                    &draft.model.preferences,
                    &english,
                ),
                _ => None,
            })
            .collect();
        assert_eq!(changes, [Ok(PreferencesChange::SetFocusFollowsMouse(true))]);
    });
}

/// a pop-up choice is a `GtkDropDown` listing its options, with a label right
/// under it that reads the help of the option it shows; a new selection, in another language,
/// relists and reselects that one drop-down and changes that one label in place; an option
/// with no help takes the label away, and an explained one brings it back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_popup_lists_its_options_and_its_help_follows_the_selection() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let english = Localizer::with_locale("en");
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
        while options.len() <= GtkProfile::FEW_OPTIONS {
            options.push(first.clone());
        }
        let control = page.controls[at].clone();
        // The core puts the rows of a group in the card of the group: the ids of the pop-up and
        // of its help come from the core, so the test names the nodes the tree really declares.
        let (popup, help) = (
            popup_id(&content, &control),
            popup_help_id(&content, &control),
        );
        let tree = |chosen: usize| {
            let mut shown = page.clone();
            shown.controls[at].value = control.options[chosen].label.clone();
            let nodes = rows::<GtkProfile>(&content, &shown).expect("the page has rows");
            let root = TreeNode::new(window.clone(), NodeKind::Window)
                .with_child(TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes));
            Tree::new(root).expect("the ids are unique and nested")
        };
        let listed = |dropdown: &gtk4::DropDown| -> Vec<String> {
            let list = dropdown.model().and_downcast::<gtk4::StringList>();
            let list = list.expect("a list of strings");
            (0..list.n_items())
                .filter_map(|at| list.string(at).map(Into::into))
                .collect()
        };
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
        let (sink, events) = recorder();
        let mut realizer = realizer_with(&app, sink);

        realize(&mut realizer, &tree(0), "en");
        let made = inventory(&realizer);
        let native = |id: &NodeId| realizer.factory().native(id).expect("a native widget");
        let dropdown = native(&popup)
            .last_child()
            .and_downcast::<gtk4::DropDown>()
            .expect("the pop-up is a drop-down");
        let label = native(&help).downcast::<gtk4::Label>().expect("a label");
        let popup_widget = native(&popup);
        assert_eq!(popup_widget.parent(), label.parent(), "one group");
        assert_eq!(
            popup_widget.next_sibling().as_ref(),
            Some(label.upcast_ref()),
            "the help is under"
        );
        assert_eq!(listed(&dropdown), labels("en"), "one item per option");
        assert_eq!(dropdown.selected(), 0);
        assert_eq!(label.text(), help_of("en", 0));

        realize(&mut realizer, &tree(second), "pt-BR");
        assert_eq!(inventory(&realizer), made, "no peer was made again");
        assert_eq!(
            realizer.factory().native(&help),
            Some(label.clone().upcast())
        );
        assert_ne!(labels("en"), labels("pt-BR"), "the two languages differ");
        assert_eq!(
            listed(&dropdown),
            labels("pt-BR"),
            "the same drop-down relists"
        );
        assert_eq!(
            dropdown.selected(),
            u32::try_from(second).expect("a small index")
        );
        assert_eq!(
            label.text(),
            help_of("pt-BR", second),
            "the same label follows"
        );

        realize(&mut realizer, &tree(unexplained), "pt-BR");
        let chosen = u32::try_from(unexplained).expect("a small index");
        assert_eq!(dropdown.selected(), chosen);
        assert!(
            popup_widget.next_sibling().is_none(),
            "no help under the pop-up"
        );

        realize(&mut realizer, &tree(second), "pt-BR");
        let label = realizer.factory().native(&help).expect("a help again");
        assert_eq!(
            popup_widget.next_sibling().as_ref(),
            Some(label.upcast_ref()),
            "under again"
        );
        let label = label.downcast::<gtk4::Label>().expect("a label");
        assert_eq!(label.text(), help_of("pt-BR", second));
        assert_eq!(
            *events.borrow(),
            [],
            "a selection the tree sets sends nothing"
        );
    });
}

/// A choice the tree leaves with nothing chosen shows nothing chosen: its drop-down's
/// selection is no option at all, not the first entry the title stands for.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_choice_with_nothing_chosen_shows_nothing_chosen() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let window = NodeId::root(Surface::Preferences).child("window");
        let page = window.child("content");
        let list_id = page.child("list");
        let row_id = list_id.child("row");
        let id = row_id.child("control");
        let node = TreeNode::new(id.clone(), NodeKind::Choice)
            .with_text(TextRef::new(tessera_i18n::ids::UI_RULES_EFFECT_FLOAT))
            .with_options(
                [
                    ChoiceOption {
                        key: "first".to_owned(),
                        text: tessera_ui_test_support::adapters::unchecked_text("ui-button-ok"),
                        accessible_name: None,
                    },
                    ChoiceOption {
                        key: "second".to_owned(),
                        text: tessera_ui_test_support::adapters::unchecked_text("ui-button-cancel"),
                        accessible_name: None,
                    },
                ],
                None,
            );
        let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(
            TreeNode::new(page.clone(), NodeKind::Page).with_child(
                TreeNode::new(list_id.clone(), NodeKind::List)
                    .with_child(TreeNode::new(row_id.clone(), NodeKind::ListRow).with_child(node)),
            ),
        );
        let tree = Tree::new(root).expect("the ids are unique and nested");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let row_widget = realizer.factory().native(&row_id).expect("a row peer");
        let dropdown = descendants(&row_widget)
            .into_iter()
            .find_map(|widget| widget.downcast::<gtk4::DropDown>().ok())
            .expect("the row holds a drop-down");
        // The drop-down always shows an entry, so it leads with the one that names the
        // control; the readback maps that entry to no option.
        let model = dropdown.model().and_downcast::<gtk4::StringList>();
        let title = Localizer::with_locale("en").text("ui-rules-effect-float");
        let leads = model
            .and_then(|model| model.string(0))
            .is_some_and(|first| first == title);
        let at = dropdown.selected();
        let chosen = (at != gtk4::INVALID_LIST_POSITION)
            .then(|| usize::try_from(at).expect("a small index"))
            .and_then(|at| if leads { at.checked_sub(1) } else { Some(at) });
        assert_eq!(
            chosen, None,
            "a choice with nothing chosen reports no option"
        );
    });
}

/// The areas controls report what the user did, nothing more: a card, a chip and a button
/// are pressed; a radio (the monitor tab) is chosen with `Toggle(true)`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_card_a_chip_a_button_and_a_radio_report_the_press_or_the_choice_they_read() {
    use tessera_ui::preferences::edit::Edit;
    use tessera_ui::toolkit::component::{NodeState, TextRef};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let window = NodeId::root(Surface::Preferences).child("window");
        let page = window.child("content");
        let leaf = |name: &'static str, kind| {
            TreeNode::new(page.child(name), kind)
                .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH))
        };
        let board = TreeNode::new(page.child("board"), NodeKind::AreaBoard).with_child(
            TreeNode::new(page.child("board").child("card"), NodeKind::Card)
                .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
        );
        let nodes = [
            board,
            leaf("chip", NodeKind::Chip).with_state(NodeState::Checked(false)),
            leaf("button", NodeKind::Button),
            leaf("radio", NodeKind::Radio).with_state(NodeState::Checked(false)),
        ];
        let root = TreeNode::new(window.clone(), NodeKind::Window)
            .with_child(TreeNode::new(page.clone(), NodeKind::Page).with_children(nodes));
        let tree = Tree::new(root).expect("the ids are unique and nested");
        let (sink, events) = recorder();
        let mut realizer = realizer_with(&app, sink);
        realize(&mut realizer, &tree, "en");
        assert!(events.borrow().is_empty(), "realizing sends nothing");

        let native = |name: &'static str| {
            realizer
                .factory()
                .native(&page.child(name))
                .expect("a peer")
        };
        let card = page.child("board").child("card");
        let release = realizer
            .factory()
            .native(&card)
            .expect("a peer")
            .observe_controllers()
            .into_iter()
            .flatten()
            .find_map(|controller| controller.downcast::<gtk4::GestureClick>().ok())
            .expect("a card carries its click gesture");
        release.emit_by_name::<()>("released", &[&1_i32, &0.0_f64, &0.0_f64]);
        native("chip")
            .downcast::<gtk4::ToggleButton>()
            .expect("a chip is a toggle")
            .emit_clicked();
        native("button")
            .downcast::<gtk4::Button>()
            .expect("a button")
            .emit_clicked();
        native("radio")
            .downcast::<gtk4::CheckButton>()
            .expect("a radio is a check button")
            .set_active(true);

        let seen: Vec<_> = events
            .borrow()
            .iter()
            .filter_map(|event| match event {
                UiEvent::Control { node, input } => Some((node.clone(), input.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            seen,
            [
                (card, Edit::Press),
                (page.child("chip"), Edit::Press),
                (page.child("button"), Edit::Press),
                (page.child("radio"), Edit::Toggle(true)),
            ]
        );
    });
}

/// A radio that is itself the option holds the lines of the option: they stand under it, in the
/// window, inset to its label.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_lines_of_a_radio_option_stand_under_it() {
    use tessera_ui::toolkit::component::{NodeState, TextRef};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let window = NodeId::root(Surface::Preferences).child("window");
        let page = window.child("content");
        let option = page.keyed("option", "tile");
        let hint = option.child("hint");
        let radio = TreeNode::new(option.clone(), NodeKind::Radio)
            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH))
            .with_state(NodeState::Checked(true))
            .with_child(
                TreeNode::new(hint.clone(), NodeKind::Note)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
            );
        let root = TreeNode::new(window.clone(), NodeKind::Window)
            .with_child(TreeNode::new(page.clone(), NodeKind::Page).with_child(radio));
        let tree = Tree::new(root).expect("the ids are unique and nested");
        let (sink, _events) = recorder();
        let mut realizer = realizer_with(&app, sink);
        realize(&mut realizer, &tree, "en");

        let factory = realizer.factory();
        let option = factory.native(&option).expect("the option");
        let hint = factory.native(&hint).expect("the line of the option");
        assert!(hint.is_ancestor(&option), "the line stands in the option");
        let inset = i32::try_from(GnomeHig.metric(Measure::RadioTitleInset)).unwrap();
        let mut offset = 0;
        let mut widget = Some(hint.clone());
        while let Some(current) = widget.filter(|current| current != &option) {
            offset += current.margin_start();
            widget = current.parent();
        }
        assert_eq!(offset, inset, "the line is inset to the label, once");
    });
}

/// The widgets under `root`, `root` first.
fn descendants(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = vec![root.clone()];
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}

fn label_texts(root: &gtk4::Widget) -> Vec<String> {
    descendants(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
        .map(|label| label.text().to_string())
        .collect()
}

/// A page group (no text) holding a group with no title and a group titled "When moving", whose
/// one row has a switch.
fn titled_group_tree() -> (Tree, NodeId, NodeId, NodeId) {
    use tessera_ui::toolkit::component::{NodeState, TextRef};

    let page = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .child("page");
    let (plain, titled) = (page.child("head"), page.child("on-move"));
    let row = titled.keyed("row", "workspaces.follow-thrown");
    let title = || TextRef::new(tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS);
    let tree = Tree::new(
        TreeNode::new(page.clone(), NodeKind::Group)
            .with_child(
                TreeNode::new(plain.clone(), NodeKind::Group).with_child(
                    TreeNode::new(plain.child("title"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
                ),
            )
            .with_child(
                TreeNode::new(titled.clone(), NodeKind::Group)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SECTION_AREAS_ON_MOVE))
                    .with_child(
                        TreeNode::new(row.clone(), NodeKind::ListRow)
                            .with_text(title())
                            .with_child(
                                TreeNode::new(row.child("control"), NodeKind::Switch)
                                    .with_text(title())
                                    .with_state(NodeState::Checked(false)),
                            ),
                    ),
            ),
    )
    .expect("the ids are unique and nested");
    (tree, plain, titled, row)
}

/// The footer of a dialog hosts the buttons that answer it: its note and buttons sit inside it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_footer_of_a_dialog_hosts_its_buttons() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let dialog = NodeId::root(Surface::Preferences).child("dialog");
        let footer = dialog.child("footer");
        let tree = Tree::new(
            TreeNode::new(dialog.clone(), NodeKind::Dialog).with_child(
                TreeNode::new(footer.clone(), NodeKind::Footer)
                    .with_child(
                        TreeNode::new(footer.child("cancel"), NodeKind::Button).with_text(
                            tessera_ui::toolkit::component::TextRef::new(
                                tessera_i18n::ids::UI_AREAS_SEARCH,
                            ),
                        ),
                    )
                    .with_child(
                        TreeNode::new(footer.child("save"), NodeKind::Button).with_text(
                            tessera_ui::toolkit::component::TextRef::new(
                                tessera_i18n::ids::UI_AREAS_SEARCH,
                            ),
                        ),
                    ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);

        realize(&mut realizer, &tree, "en");

        let native = |id: &NodeId| realizer.factory().native(id).expect("a peer");
        let host = native(&footer);
        assert!(host.is::<gtk4::Box>(), "the footer of a dialog is a box");
        for button in ["cancel", "save"] {
            assert!(
                native(&footer.child(button)).is_ancestor(&host),
                "{button} sits in the footer"
            );
        }
        assert_eq!(
            GtkProfile::role_at(&RoleSite::of_tree(
                tree.get(&footer).expect("the footer"),
                Some(NodeKind::Window),
            )),
            Some("GtkLabel")
        );
    });
}

/// The texts the widgets under `root` show, in tree order: a button keeps the label it draws
/// inside itself to itself, and a line with no text shows nothing.
fn shown_texts(root: &gtk4::Widget, out: &mut Vec<String>) {
    if let Some(button) = root.downcast_ref::<gtk4::Button>() {
        out.extend(button.label().map(|label| label.to_string()));
        return;
    }
    if let Some(label) = root.downcast_ref::<gtk4::Label>()
        && !label.text().is_empty()
    {
        out.push(label.text().to_string());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        shown_texts(&widget, out);
        child = widget.next_sibling();
    }
}

/// The text of a text field is its placeholder and the name of its entry, whether it sits in a
/// form or on a page; the id of the row it sits in names the entry.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_text_field_shows_its_text_as_the_placeholder_of_its_entry() {
    use tessera_ui::toolkit::component::{NodeState, TextRef};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .child("page");
        let editor = page.keyed("dialog", "rule-editor");
        let named = editor.keyed("row", "rules.editor.app");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(editor.clone(), NodeKind::Dialog).with_child(
                        TreeNode::new(named.clone(), NodeKind::Group).with_child(
                            TreeNode::new(named.child("entry"), NodeKind::TextField)
                                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_ASSIGNMENT_ID))
                                .with_state(NodeState::Text("Calc".to_owned())),
                        ),
                    ),
                )
                .with_child(
                    TreeNode::new(page.child("search"), NodeKind::TextField)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH))
                        .with_state(NodeState::Text(String::new())),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);

        realize(&mut realizer, &tree, "en");

        let localizer = Localizer::with_locale("en");
        let entry_of = |id: &NodeId| {
            let field = realizer.factory().native(id).expect("a peer");
            let entry = descendants(&field)
                .into_iter()
                .find_map(|widget| widget.downcast::<gtk4::Entry>().ok())
                .expect("the field holds an entry");
            (field, entry)
        };

        let (_, entry) = entry_of(&named.child("entry"));
        assert_eq!(
            entry.placeholder_text().as_deref(),
            Some(localizer.text("ui-label-assignment-id").as_str()),
            "the text of a field is its example, drawn as the placeholder"
        );
        assert_eq!(
            entry.text(),
            "Calc",
            "the entry shows the value of the node"
        );
        assert_eq!(
            entry.widget_name(),
            "rules.editor.app",
            "the id of the row names the entry"
        );

        let (search, plain) = entry_of(&page.child("search"));
        // The placeholder is a label inside the entry; a title would sit outside it.
        assert!(
            descendants(&search)
                .iter()
                .filter(|widget| widget.is::<gtk4::Label>())
                .all(|label| label.is_ancestor(&plain)),
            "a search field draws no title beside it"
        );
        assert_eq!(
            plain.placeholder_text().as_deref(),
            Some(localizer.text("ui-areas-search").as_str()),
            "its text is the placeholder"
        );
        assert_eq!(
            plain.widget_name(),
            plain.type_().name(),
            "a field that sits in no row keeps the name GTK gives it"
        );
    });
}

/// A banner hosts the lines it reports and the button that acts on them: every one of them
/// sits inside the strip, in the order the tree lists them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_banner_hosts_its_lines_and_its_action_inside_the_strip() {
    use tessera_ui::toolkit::component::{Level, TextRef};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .child("page");
        let banner = page.keyed("banner", "save-failed");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group).with_child(
                TreeNode::new(banner.clone(), NodeKind::Banner)
                    .with_level(Level::Failure)
                    .with_child(
                        TreeNode::new(banner.keyed("line", "0"), NodeKind::Note)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
                    )
                    .with_child(
                        TreeNode::new(banner.keyed("line", "1"), NodeKind::Note)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_FILTER_CLEAR)),
                    )
                    .with_child(
                        TreeNode::new(banner.child("action"), NodeKind::Button)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_RESET_LAYOUTS)),
                    ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);

        realize(&mut realizer, &tree, "en");

        let localizer = Localizer::with_locale("en");
        let strip = realizer.factory().native(&banner).expect("a peer");
        assert!(
            strip
                .css_classes()
                .iter()
                .any(|class| class == "tessera-drawn-failure"),
            "the strip carries the failure class"
        );
        let mut shown = Vec::new();
        shown_texts(&strip, &mut shown);
        assert_eq!(
            shown,
            [
                localizer.text("ui-areas-search"),
                localizer.text("ui-shortcuts-filter-clear"),
                localizer.text("ui-button-reset-layouts"),
            ],
            "the lines and the action show in the tree's order"
        );
        for child in [
            banner.keyed("line", "0"),
            banner.keyed("line", "1"),
            banner.child("action"),
        ] {
            assert!(
                realizer
                    .factory()
                    .native(&child)
                    .expect("a peer")
                    .is_ancestor(&strip),
                "{child:?} sits in the strip"
            );
        }
    });
}

/// A row's description stands the core's row-description gap under its title line.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_description_stands_the_row_description_gap_under_its_title() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let row = list.keyed("row", "tiling.gap");
        let description = row.child("description");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(list, NodeKind::List).with_child(
                    TreeNode::new(row.clone(), NodeKind::ListRow)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
                        .with_child(
                            TreeNode::new(description.clone(), NodeKind::Note)
                                .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
                        )
                        .with_child(TreeNode::new(row.child("switch"), NodeKind::Switch)),
                ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let note = realizer
            .factory()
            .native(&description)
            .expect("the description has its widget");
        let under = note
            .parent()
            .and_downcast::<gtk4::Box>()
            .expect("the description sits in the row's under box");
        assert_eq!(
            under.spacing(),
            i32::try_from(GnomeHig.spacing(Spacing::RowDescription)).expect("the gap fits"),
            "the description stands the row-description gap under the title"
        );
    });
}

/// A row without a title leads with its controls, with no gap before them: they start where
/// the parts of its titled siblings start; a titled row parts its title from its controls by the
/// tight gap, and they trail it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_without_a_title_leads_with_its_controls() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let titled = list.keyed("row", "titled");
        let bare = list.keyed("row", "bare");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(list, NodeKind::List)
                    .with_child(
                        TreeNode::new(titled.clone(), NodeKind::ListRow)
                            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
                            .with_child(TreeNode::new(titled.child("switch"), NodeKind::Switch)),
                    )
                    .with_child(
                        TreeNode::new(bare.clone(), NodeKind::ListRow)
                            .with_child(TreeNode::new(bare.child("switch"), NodeKind::Switch)),
                    ),
            ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let controls = |row: &NodeId| {
            realizer
                .factory()
                .native(&row.child("switch"))
                .and_then(|switch| switch.parent())
                .expect("the switch sits in the controls of the row")
        };
        let gap_before = |row: &NodeId| {
            controls(row)
                .parent()
                .and_downcast::<gtk4::Box>()
                .expect("the controls sit in the line of the row")
                .spacing()
        };
        let gap = i32::try_from(GnomeHig.spacing(Spacing::Row)).expect("the gap fits");
        assert_eq!(gap_before(&titled), gap, "the title stands apart");
        assert_eq!(gap_before(&bare), 0, "the controls start the row");
        assert_eq!(
            controls(&titled).halign(),
            gtk4::Align::End,
            "the controls trail the title"
        );
        assert_eq!(
            controls(&bare).halign(),
            gtk4::Align::Start,
            "the controls lead the row"
        );
    });
}

/// A row that gets its title through a patch parts it from its controls by the row gap, as a
/// row built with its title does.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_titled_by_a_patch_parts_its_title_as_a_fresh_one() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let row = list.keyed("row", "late");
        let tree = |titled: bool| {
            let mut node = TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_child(TreeNode::new(row.child("switch"), NodeKind::Switch));
            if titled {
                node = node.with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE));
            }
            Tree::new(
                TreeNode::new(page.clone(), NodeKind::Page)
                    .with_child(TreeNode::new(list.clone(), NodeKind::List).with_child(node)),
            )
            .expect("the ids are unique and nested")
        };
        let gap_before = |realizer: &Realizer<GtkFactory>| {
            realizer
                .factory()
                .native(&row.child("switch"))
                .and_then(|switch| switch.parent())
                .and_then(|controls| controls.parent())
                .and_downcast::<gtk4::Box>()
                .expect("the controls sit in the line of the row")
                .spacing()
        };
        let mut patched = realizer(&app);
        realize(&mut patched, &tree(false), "en");
        assert_eq!(gap_before(&patched), 0, "no title, no gap");
        realize(&mut patched, &tree(true), "en");
        let mut fresh = realizer(&app);
        realize(&mut fresh, &tree(true), "en");
        let gap = i32::try_from(GnomeHig.spacing(Spacing::Row)).expect("the gap fits");
        assert_eq!(gap_before(&fresh), gap, "a fresh title stands apart");
        assert_eq!(
            gap_before(&patched),
            gap_before(&fresh),
            "a patched title stands as far apart as a fresh one"
        );
    });
}

/// A group with a title of its own is a titled framed list of rows even under a page group;
/// a group without one only arranges its children (the head and the filter of the Areas page).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_titled_group_on_a_bare_page_shows_its_title_over_a_framed_list() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let (tree, plain, titled, row) = titled_group_tree();
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let native = |id: &NodeId| realizer.factory().native(id).expect("a peer");
        let has = |root: &gtk4::Widget, is: &dyn Fn(&gtk4::Widget) -> bool| {
            descendants(root).iter().any(is)
        };

        let group = native(&titled);
        assert!(
            label_texts(&group)
                .contains(&Localizer::with_locale("en").text("ui-section-areas-on-move")),
            "the title is drawn"
        );
        let list = descendants(&group)
            .into_iter()
            .find(|widget| widget.is::<gtk4::ListBox>())
            .expect("the rows are in a list");
        assert!(list.is_ancestor(&group) && native(&row).is_ancestor(&list));
        assert!(has(&group, &|widget| widget.is::<gtk4::Frame>()));

        let bare = native(&plain);
        assert!(!has(&bare, &|widget| widget.is::<gtk4::Frame>()
            || widget.is::<gtk4::ListBox>()));
        assert_eq!(
            label_texts(&bare),
            [Localizer::with_locale("en").text("ui-areas-search")],
            "the group without a title draws no heading"
        );
    });
}

/// The row of a group says what its switch does once: the title of the row is the caption, the
/// switch keeps its text as its name and tooltip.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_switch_of_a_row_in_a_group_has_no_caption_of_its_own() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let (tree, _, titled, row) = titled_group_tree();
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let title = Localizer::with_locale("en").text("ui-label-follow-space-thrown-windows");
        let group = realizer.factory().native(&titled).expect("a peer");

        let captions = label_texts(&group)
            .into_iter()
            .filter(|text| *text == title)
            .count();
        assert_eq!(
            captions,
            1,
            "the title is drawn once: {:?}",
            label_texts(&group)
        );
        let switch = realizer
            .factory()
            .native(&row.child("control"))
            .expect("a peer")
            .downcast::<gtk4::Switch>()
            .expect("the switch is a switch");
        assert_eq!(switch.tooltip_text().as_deref(), Some(title.as_str()));
        assert_eq!(switch.widget_name(), "workspaces.follow-thrown");
        let title_label = descendants(&group)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
            .find(|label| label.text() == title)
            .expect("the title of the row");
        assert_eq!(
            title_label.mnemonic_widget().as_ref(),
            Some(switch.upcast_ref()),
            "the title of the row names its switch"
        );
    });
}

/// A row says what its control does once, wherever its group is framed: the switch and the text
/// field of a row in a bare group (the behavior groups of Layouts, Window resize step), the box
/// with its unit of a limit row (Minimum width) and the
/// colour button of a row in a titled group (Accent color) keep their text as their name, with no
/// caption of their own.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_row_control_has_no_caption_of_its_own_in_any_group() {
    use tessera_ui::toolkit::component::{NodeState, TextRef};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .child("page");
        let (bare, titled) = (page.child("behavior"), page.child("appearance"));
        let switch_row = bare.keyed("row", "workspaces.follow-thrown");
        let entry_row = bare.keyed("row", "layouts.resize-interval");
        let limit_row = bare.keyed("row", "layouts.minimum-width");
        let color_row = titled.keyed("row", "general.accent");
        let switch_title = || TextRef::new(tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS);
        let entry_title = || TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_RESIZE_INTERVAL);
        let limit_title = || TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_WIDTH);
        let color_title = || TextRef::new(tessera_i18n::ids::UI_LABEL_ACCENT_COLOR);
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(bare.clone(), NodeKind::Group)
                        .with_child(
                            TreeNode::new(switch_row.clone(), NodeKind::ListRow)
                                .with_text(switch_title())
                                .with_child(
                                    TreeNode::new(switch_row.child("control"), NodeKind::Switch)
                                        .with_text(switch_title())
                                        .with_state(NodeState::Checked(false)),
                                ),
                        )
                        .with_child(
                            TreeNode::new(entry_row.clone(), NodeKind::ListRow)
                                .with_text(entry_title())
                                .with_child(
                                    TreeNode::new(entry_row.child("control"), NodeKind::Entry)
                                        .with_text(entry_title())
                                        .with_state(NodeState::Text("5".to_owned())),
                                ),
                        )
                        .with_child(
                            TreeNode::new(limit_row.clone(), NodeKind::ListRow)
                                .with_text(limit_title())
                                .with_child(
                                    TreeNode::new(limit_row.child("control"), NodeKind::Number)
                                        .with_text(limit_title())
                                        .with_box_only(true)
                                        .with_unit(TextRef::new(tessera_i18n::ids::UI_UNIT_PIXELS))
                                        .with_state(NodeState::Number(
                                            tessera_ui::toolkit::component::NumberState {
                                                value: 200,
                                                low: 0,
                                                high: 4000,
                                                step: 1,
                                                draft: None,
                                            },
                                        )),
                                ),
                        ),
                )
                .with_child(
                    TreeNode::new(titled.clone(), NodeKind::Group)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_SECTION_AREAS_ON_MOVE))
                        .with_child(
                            TreeNode::new(color_row.clone(), NodeKind::ListRow)
                                .with_text(color_title())
                                .with_child(
                                    TreeNode::new(color_row.child("control"), NodeKind::Color)
                                        .with_text(color_title()),
                                ),
                        ),
                ),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let localizer = Localizer::with_locale("en");
        let root = realizer.factory().native(&page).expect("a peer");
        for id in [
            "ui-label-follow-space-thrown-windows",
            "ui-label-window-resize-interval",
            "ui-label-window-minimum-width",
            "ui-label-accent-color",
        ] {
            let title = localizer.text(id);
            let drawn = label_texts(&root)
                .into_iter()
                .filter(|text| *text == title)
                .count();
            assert_eq!(drawn, 1, "{title} is drawn once: {:?}", label_texts(&root));
        }
        // The colour picker's inner button is the focus stop a reader lands on: the row title
        // names it, as it names every other row control.
        let window = gtk4::Window::new();
        window.set_child(Some(&root));
        let picker = realizer
            .factory()
            .native(&color_row.child("control"))
            .expect("a peer");
        let inner = support::find_typed::<gtk4::Button>(&picker).expect("the picker's button");
        assert_eq!(
            support::audit::reader_name(&window, inner.upcast_ref()),
            localizer.text("ui-label-accent-color"),
            "the colour picker's button is named by its row title"
        );
        // The one drawn title is also the name a reader hears for the control of its row.
        for (row, id) in [
            (&switch_row, "ui-label-follow-space-thrown-windows"),
            (&entry_row, "ui-label-window-resize-interval"),
        ] {
            let control = realizer
                .factory()
                .native(&row.child("control"))
                .expect("a peer");
            assert!(
                support::named_by_visible_title(&root, &control, &localizer.text(id)),
                "{id} names the control of its row"
            );
        }
        // The box of a limit row is the focus stop a reader types in: the row title names it.
        let limit = realizer
            .factory()
            .native(&limit_row.child("control"))
            .expect("a peer");
        let field = support::find_typed::<gtk4::SpinButton>(&limit).expect("the box of the limit");
        assert!(
            support::named_by_visible_title(
                &root,
                field.upcast_ref(),
                &localizer.text("ui-label-window-minimum-width")
            ),
            "the title of the limit row names its box"
        );
    });
}

/// The tray and the notification are realized by the freedesktop renderer (StatusNotifierItem and
/// Desktop Notifications): the factory's peers are its backends, they are available, and the
/// tray draws with the values of the realization. What the item shows (label, shortcut hint,
/// attention) is mapped from the tree by that renderer's own tests.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_and_the_notification_are_realized_by_the_freedesktop_renderer() {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
    use tessera_ui::toolkit::tray::{notification_of, tray_menu};
    use tessera_ui::tray::{TrayAvailability, TrayMenuModel};
    use tessera_ui::{NativeNotificationBackend, NativeTrayBackend, NotificationAvailability};
    use tessera_ui_platform_freedesktop::{SniTrayBackend, SystemNotificationBackend};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let mut factory =
            GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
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
                &Localizer::with_locale("en"),
                Rc::new(taller),
            )
        };
        let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide]);

        let tray: SniTrayBackend = factory.tray_menu(&node_of(&tray_menu(&model)));
        let notifier: SystemNotificationBackend =
            factory.notification(&node_of(&notification_of("Tessera", "Layout: Tall")));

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

/// A wrapping group of tags of unequal widths keeps each tag at its own width: all of them
/// share one line as soon as the line holds the sum of their widths. (`GtkFlowBox` alone
/// sizes every item to the widest one, so the About tags stack one per line.)
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wrapping_group_runs_its_children_on_lines_of_their_own_widths() {
    use tessera_ui::toolkit::layout::{Axis, LayoutSpec};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let group = NodeId::root(Surface::Preferences).child("tags");
        let tag = |key: &'static str, text: tessera_i18n::Message| {
            TreeNode::new(group.child(key), NodeKind::Chip).with_text(TextRef::new(text))
        };
        let tree = Tree::new(
            TreeNode::new(group.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    gap: Some(Spacing::Symbol),
                    wrap: true,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(tag("a", tessera_i18n::ids::UI_AREAS_SEARCH))
                .with_child(tag(
                    "b",
                    tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS,
                ))
                .with_child(tag("c", tessera_i18n::ids::UI_AREAS_SEARCH)),
        )
        .expect("the ids are unique and nested");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");

        let flow = realizer
            .factory()
            .native(&group)
            .and_downcast::<gtk4::FlowBox>()
            .expect("the group is a flow box");
        let tags: Vec<gtk4::Widget> = ["a", "b", "c"]
            .iter()
            .map(|key| {
                realizer
                    .factory()
                    .native(&group.child(key))
                    .and_then(|widget| widget.ancestor(gtk4::FlowBoxChild::static_type()))
                    .expect("a tag sits in an item")
            })
            .collect();
        let gap = i32::try_from(flow.column_spacing()).expect("a gap");
        let widths: Vec<i32> = tags
            .iter()
            .map(|tag| tag.measure(gtk4::Orientation::Horizontal, -1).1)
            .collect();
        let line = widths.iter().sum::<i32>() + 2 * gap;
        let one_line = tags[0].measure(gtk4::Orientation::Vertical, widths[0]).1;
        assert_eq!(
            flow.measure(gtk4::Orientation::Vertical, line).1,
            one_line,
            "the three tags fit one line of their summed widths {widths:?}"
        );
        assert!(
            flow.measure(gtk4::Orientation::Vertical, widths[0] + widths[1] + gap)
                .1
                > one_line,
            "the third tag goes under the first two when the line is out"
        );
    });
}

/// The title of the header bar gives way to a narrow window: a long page title ends in an
/// ellipsis instead of widening the window past its compact width.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_long_header_title_does_not_widen_the_window() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees().swap_remove(0);
        let before: Vec<gtk4::Window> = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .collect();
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let title = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .filter(|window| !before.contains(window))
            .find_map(|window| {
                window
                    .titlebar()
                    .and_downcast::<gtk4::HeaderBar>()
                    .and_then(|bar| bar.title_widget())
                    .and_downcast::<gtk4::Label>()
            })
            .expect("the realization made a window with a header bar title");
        title.set_text(&"Long page title ".repeat(8));
        let (least, natural, _, _) = title.measure(gtk4::Orientation::Horizontal, -1);
        assert!(
            least < natural,
            "the header title keeps the whole text as its least width: {least} of {natural}"
        );
    });
}
