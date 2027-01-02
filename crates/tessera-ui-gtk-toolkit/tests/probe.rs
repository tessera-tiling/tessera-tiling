// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The probe of the GTK library: one edit in `tessera-ui` reaches every native widget.
//!
//! The reference tree of the preferences window is realized with the real GTK factory under
//! `DrawnValues::DEFAULT`; its restructured twin (`restructured`: another order, axis,
//! alignment, span and group) is realized under `tessera_ui_test_support::test_support::DRAWN_PROBE`. What each native widget
//! reports (its place in the window, the padding, border, margin and colour its computed CSS
//! gives it, the size of a drawing area) is read back from the widget, never from the input.
//! A node whose place and values are the same in both realizations keeps something native.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! probe`.

#[path = "support/mod.rs"]
mod support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::areas_state::{AreasPageState, AreasSnapshot};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::pages::state::Snapshot;
use tessera_ui::preferences::{AboutState, OpenWindows, RulesState};
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayAvailability, TrayMenuModel};
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui::{NativeTrayBackend, PreferencesModel};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::profile::GtkProfile;
use tessera_ui_platform_freedesktop::SniTrayBackend;
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_test_support::conformance::{
    assert_names_follow_tree, assert_peers_conform, assert_probe_follows, assert_tolerance_ratchet,
    unchanged_by_probe,
};
use tessera_ui_test_support::test_support::test_env::{require_profile, unrun};
use tessera_ui_test_support::test_support::{probe_scope, restructured};

use support::conformance::{Named, Shown, application, read, rect_of};

/// The live-session profiles whose display the swept windows are realized on.
const DISPLAY_PROFILES: &[&str] = &["x11-bare", "x11", "gnome-wayland", "all"];

/// Exits 3 with an `UNRUN` line unless the display holds a `width` x `height` window: a smaller
/// screen clips the window, and every place read back from it is false.
fn require_room(test: &str, width: u32, height: u32) {
    let display = gtk4::gdk::Display::default().expect("GTK display is open");
    let screens: Vec<(u32, u32)> = if display.type_().name() == "GdkX11Display" {
        // Xvfb's RandR output can report a mode larger than its screen, so GDK's monitor
        // geometry overstates the room on X11; the root window is the bound.
        use x11rb::connection::Connection;
        let (connection, screen) =
            x11rb::connect(None).expect("the X display GTK opened accepts a connection");
        let root = &connection.setup().roots[screen];
        vec![(root.width_in_pixels.into(), root.height_in_pixels.into())]
    } else {
        display
            .monitors()
            .iter::<gtk4::gdk::Monitor>()
            .filter_map(Result::ok)
            .map(|monitor| monitor.geometry())
            .map(|geometry| {
                (
                    u32::try_from(geometry.width()).unwrap_or_default(),
                    u32::try_from(geometry.height()).unwrap_or_default(),
                )
            })
            .collect()
    };
    if !screens.iter().any(|&(w, h)| w >= width && h >= height) {
        let seen: Vec<_> = screens.iter().map(|(w, h)| format!("{w}x{h}")).collect();
        unrun(
            test,
            &format!("a screen of at least {width}x{height} px"),
            &format!(
                "the swept viewport does not fit the screen [{}]",
                seen.join(", ")
            ),
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn probe_one_edit_in_the_core_reaches_every_gtk_widget() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees().swap_remove(0);
        let other = restructured(&tree);
        let before = read(&app, &tree, &DrawnValues::DEFAULT);
        let after = read(
            &app,
            &other,
            &tessera_ui_test_support::test_support::DRAWN_PROBE,
        );
        let (before, after) = probe_scope(&tree, &before, &after);
        assert_probe_follows(&before, &after, &[]);
    });
}

/// The conformance half of the probe: the tree realized with the default values shows, place by
/// place and value by value, what the neutral tree declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_native_tree_conforms_to_the_reference_tree() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let tree = reference_trees().swap_remove(0);
        let shown = Shown::new(&app, &tree, &DrawnValues::DEFAULT);
        let inventory = Named {
            shown: &shown,
            tree: &tree,
        };

        assert_tolerance_ratchet("tessera-ui-gtk", &inventory);
        assert_peers_conform::<GtkProfile>(&tree, &GnomeHig, &inventory);
        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        let shown_poisoned = Shown::new(&app, &poisoned, &DrawnValues::DEFAULT);
        let inventory_poisoned = Named {
            shown: &shown_poisoned,
            tree: &poisoned,
        };
        assert_names_follow_tree("tessera-ui-gtk", &poisoned, &inventory_poisoned);
        shown_poisoned
            .windows
            .iter()
            .for_each(gtk4::Window::destroy);
        shown.windows.iter().for_each(gtk4::Window::destroy);
    });
}

/// Every swept page, realized in a window of the swept size and scheme, keeps the layout
/// invariants and the reading order the tree declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_swept_page_keeps_the_layout_invariants() {
    use tessera_ui_test_support::conformance::{
        dump_swept_page, layout_violations, order_violations, sweep,
    };
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        if !require_profile(
            "every_swept_page_keeps_the_layout_invariants",
            DISPLAY_PROFILES,
        ) {
            return;
        }
        let app = application();
        let mut violations = Vec::new();
        for page in sweep::<GtkProfile>(tessera_ui::Platform::Linux) {
            require_room(
                "every_swept_page_keeps_the_layout_invariants",
                page.viewport.size.width,
                page.viewport.size.height,
            );
            let shown = Shown::at(
                &app,
                &page.tree,
                &DrawnValues::DEFAULT,
                page.viewport,
                page.scheme,
            );
            let inventory = Named {
                shown: &shown,
                tree: &page.tree,
            };
            let place = format!(
                "{:?} at {} ({:?})",
                page.section, page.viewport.size.width, page.scheme
            );
            violations.extend(
                layout_violations::<GtkProfile>(&page.tree, &GnomeHig, &inventory)
                    .into_iter()
                    .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
                    .chain(tessera_ui_test_support::conformance::drawn_violations(
                        &page.tree, &GnomeHig, &inventory,
                    ))
                    .chain(order_violations(&page.tree, &inventory))
                    .map(|violation| format!("{place}: {violation}")),
            );
            dump_swept_page("xfce", &page, &page.tree, &inventory);
            shown.windows.iter().for_each(gtk4::Window::destroy);
        }
        assert!(
            violations.is_empty(),
            "the realized pages break the layout invariants:\n{}",
            violations.join("\n")
        );
    });
}

/// A page patched through each core state change, in one window, shows what the page realized
/// from nothing shows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_page_patched_through_each_transition_shows_what_a_fresh_one_shows() {
    use tessera_ui::toolkit::realize::Placement;
    use tessera_ui_test_support::conformance::{assert_patched_equals_fresh, transitions};
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        if !require_profile(
            "a_page_patched_through_each_transition_shows_what_a_fresh_one_shows",
            DISPLAY_PROFILES,
        ) {
            return;
        }
        let app = application();
        // shortcut: each realization and its tree are leaked so the inventory can borrow them
        // while its window stays open; fine for one test process.
        let mut open: Vec<&'static Shown> = Vec::new();
        assert_patched_equals_fresh(&transitions::<GtkProfile>(), |pages| {
            // The page realized last stays open: the check compares it with this one.
            let kept = open.pop();
            for shown in open.drain(..) {
                shown.windows.iter().for_each(gtk4::Window::destroy);
            }
            open.extend(kept);
            let (first, rest) = pages.split_first().expect("at least one page");
            for page in pages {
                require_room(
                    "a_page_patched_through_each_transition_shows_what_a_fresh_one_shows",
                    page.viewport.size.width,
                    page.viewport.size.height,
                );
            }
            let mut shown = Shown::at(
                &app,
                &first.tree,
                &DrawnValues::DEFAULT,
                first.viewport,
                first.scheme,
            );
            for page in rest {
                shown.realizer.set_compact(page.viewport.compact);
                shown
                    .realizer
                    .realize(
                        &page.tree,
                        &DrawnValues::DEFAULT,
                        &Localizer::with_locale("en"),
                        Placement::Containers,
                    )
                    .expect("a swept page patches with container placement");
                shown.realizer.factory().set_compact(page.viewport.compact);
                // The window keeps the frame it grew by around its content.
                let window = &shown.windows[0];
                let (width, height) = window.default_size();
                window.set_default_size(
                    page.viewport.size.width as i32 + (width - window.width()),
                    page.viewport.size.height as i32 + (height - window.height()),
                );
                support::settle_layout();
                shown.viewport = page.viewport;
            }
            // The factory keeps every peer it made; a removed one left the window.
            let factory = shown.realizer.factory();
            shown.records = factory
                .inventory()
                .iter()
                .filter(|record| {
                    factory
                        .native(&record.id)
                        .is_some_and(|widget| widget.root().is_some())
                })
                .map(|record| (record.id.clone(), record.clone()))
                .collect();
            let shown: &'static Shown = Box::leak(Box::new(shown));
            let tree: &'static Tree = Box::leak(Box::new(
                pages.last().expect("at least one page").tree.clone(),
            ));
            open.push(shown);
            Named { shown, tree }
        });
        for shown in open {
            shown.windows.iter().for_each(gtk4::Window::destroy);
        }
    });
}

/// A swept page whose viewport is compact is realized in the compact form: its window keeps
/// within the swept width.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_compact_viewport_realizes_the_compact_form() {
    use tessera_ui_test_support::conformance::sweep;
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        if !require_profile(
            "a_compact_viewport_realizes_the_compact_form",
            DISPLAY_PROFILES,
        ) {
            return;
        }
        let app = application();
        let page = sweep::<GtkProfile>(tessera_ui::Platform::Linux)
            .find(|page| page.viewport.compact)
            .expect("the sweep holds a compact width");
        require_room(
            "a_compact_viewport_realizes_the_compact_form",
            page.viewport.size.width,
            page.viewport.size.height,
        );
        let shown = Shown::at(
            &app,
            &page.tree,
            &DrawnValues::DEFAULT,
            page.viewport,
            page.scheme,
        );
        let width = shown.windows[0].width();
        shown.windows.iter().for_each(gtk4::Window::destroy);
        assert!(
            width <= page.viewport.size.width as i32,
            "the compact window is {width} px wide, wider than the swept {} px",
            page.viewport.size.width
        );
    });
}

/// The action of a page head ends the head line in the wide form, as the core places a line
/// whose buttons stand at its end; the description starts it. A notice is a line with padding:
/// its action ends where the content of the line ends.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_head_action_ends_the_head_line() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    use tessera_ui::ColorScheme;
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::layout::Align;
    use tessera_ui_test_support::conformance::sweep;
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        if !require_profile("the_page_head_action_ends_the_head_line", DISPLAY_PROFILES) {
            return;
        }
        let app = application();
        let mut checked = 0;
        let mut off = Vec::new();
        for page in sweep::<GtkProfile>(tessera_ui::Platform::Linux)
            .filter(|page| !page.viewport.compact && page.scheme == ColorScheme::Light)
        {
            let lines: Vec<_> = page
                .tree
                .nodes()
                .filter(|node| node.layout.page_head)
                .flat_map(|head| head.children.iter())
                .filter(|line| line.layout.buttons == Some(Align::End))
                .filter_map(|line| {
                    line.children
                        .iter()
                        .rev()
                        .find(|child| child.kind == NodeKind::Button)
                        .map(|action| (line.id.clone(), action.id.clone()))
                })
                .collect();
            if lines.is_empty() {
                continue;
            }
            require_room(
                "the_page_head_action_ends_the_head_line",
                page.viewport.size.width,
                page.viewport.size.height,
            );
            let shown = Shown::at(
                &app,
                &page.tree,
                &DrawnValues::DEFAULT,
                page.viewport,
                page.scheme,
            );
            for (line, action) in lines {
                let end = |id: &NodeId| {
                    let rect = rect_of(&shown.native(id).expect("a realized node has its widget"));
                    rect.x + rect.width
                };
                // The width of a widget is the width of its content, without padding and border.
                let line_end = {
                    let line = shown.native(&line).expect("a realized node has its widget");
                    let root = line.root().expect("a shown line has a window");
                    let edge = gtk4::graphene::Point::new(line.width() as f32, 0.0);
                    let edge = line.compute_point(&root, &edge).expect("one window");
                    edge.x().round() as u32
                };
                let action_end = end(&action);
                checked += 1;
                if line_end.abs_diff(action_end) > 1 {
                    off.push(format!(
                    "{:?} at {}: {action} ends at {action_end}, the content of its line at {line_end}",
                    page.section, page.viewport.size.width
                ));
                }
            }
            shown.windows.iter().for_each(gtk4::Window::destroy);
        }
        assert!(checked > 0, "the sweep holds a page head with an action");
        assert!(
            off.is_empty(),
            "the page head actions do not end their lines:\n{}",
            off.join("\n")
        );
    });
}

fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content_id() -> NodeId {
    window_id().child("content")
}

fn page_tree(section: SectionId, model: &PreferencesModel) -> TreeNode {
    let localizer = || Rc::new(Localizer::with_locale("en"));
    let draft = || -> Snapshot {
        let model = model.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(model.locale);
            ui.preferences = model.clone();
            PreferencesDraft::from_model(ui)
        })
    };
    let snapshot = || {
        let model = model.clone();
        Box::new(move || model.clone()) as Box<dyn Fn() -> PreferencesModel>
    };
    let tree = match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => {
            SettingsState::<GtkProfile>::new(content_id(), section, localizer(), draft())
                .expect("a settings page builds")
                .tree()
                .clone()
        }
        SectionId::Session => {
            let model = model.clone();
            let snapshot =
                Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))) as AreasSnapshot;
            AreasPageState::new(content_id(), snapshot).tree().clone()
        }
        SectionId::Rules => {
            let rules = RulesState::new(
                model.clone(),
                localizer(),
                Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
            );
            RulesPageState::new(window_id(), rules, snapshot())
                .tree()
                .clone()
        }
        SectionId::Shortcuts => ShortcutsPageState::new(content_id(), localizer(), snapshot())
            .tree()
            .clone(),
        SectionId::Layouts => {
            LayoutsPageState::<GtkProfile>::new(content_id(), localizer(), draft())
                .expect("the layouts page builds")
                .tree()
                .clone()
        }
        SectionId::About => {
            let state = AboutState::new(model.clone(), localizer());
            Tree::new(about::page(&content_id(), &state, model)).expect("the about page builds")
        }
        SectionId::Contributed(_) => unreachable!("the probe builds only the core pages"),
    };
    tree.root().clone()
}

fn graft(node: &mut TreeNode, at: &NodeId, child: TreeNode) {
    if node.id == *at {
        node.children.push(child);
        return;
    }
    let inner = node
        .children
        .iter_mut()
        .find(|inner| at.is_under(&inner.id))
        .expect("the shell holds the content node");
    graft(inner, at, child);
}

fn window_with_page(section: SectionId) -> Tree {
    let model = UiModel::for_locale("en").preferences;
    let page = page_tree(section, &model);
    assert!(
        page.id.is_child_of(&content_id()),
        "{section:?}: the page hangs from the content"
    );
    let shell = shell(|_| true, section, Some(true));
    let mut root = shell.root().clone();
    graft(&mut root, &content_id(), page);
    Tree::new(root).expect("the page ids are not the shell's")
}

/// Every preferences section's page responds to the probe: another structure moves each widget
/// and the probe drawn values reach every drawing node on the page.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_probe_changes_every_page() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let mut kept = Vec::new();
        for section in SectionId::all().iter().copied() {
            let tree = window_with_page(section);
            let other = restructured(&tree);
            let before = read(&app, &tree, &DrawnValues::DEFAULT);
            let after = read(
                &app,
                &other,
                &tessera_ui_test_support::test_support::DRAWN_PROBE,
            );
            let (before, after) = probe_scope(&tree, &before, &after);
            kept.extend(
                unchanged_by_probe(&before, &after, &[])
                    .into_iter()
                    .map(|r| {
                        let then = before
                            .iter()
                            .find(|b| b.id == r.id)
                            .map(|b| (b.rect, b.drawn.clone()));
                        format!(
                            "{section:?} {}: now {:?}, {:?}; before {then:?}",
                            r.id, r.rect, r.drawn
                        )
                    }),
            );
        }
        assert!(
            kept.is_empty(),
            "the probe changed neither place nor drawn values of:\n{}",
            kept.join("\n")
        );
    });
}

/// The HUD card and the tray menu follow the drawn values of their realization through
/// `GtkFactory`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_probe_changes_the_hud_and_tray() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let en = Localizer::with_locale("en");
        let hud_tree = Hud::tree(&HudNotice::layout_card(
            LayoutId::Tall,
            Some("DP-2"),
            Some(6),
            &en,
        ));
        let other = restructured(&hud_tree);
        let before = read(&app, &hud_tree, &DrawnValues::DEFAULT);
        let after = read(
            &app,
            &other,
            &tessera_ui_test_support::test_support::DRAWN_PROBE,
        );
        assert_probe_follows(&before, &after, &[]);

        let mut factory =
            GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}))
                .with_table(GnomeHig);
        let model = TrayMenuModel::new(true, LayoutId::Tall, LayoutId::ALL.to_vec());
        let menu = tray_menu(&model);
        let resolved = |values: DrawnValues| {
            ResolvedNode::of(
                menu.root(),
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                }),
                &en,
                Rc::new(values),
            )
        };
        let tray_before: SniTrayBackend = factory.tray_menu(&resolved(DrawnValues::DEFAULT));
        let tray_after: SniTrayBackend = factory.tray_menu(&resolved(
            tessera_ui_test_support::test_support::DRAWN_PROBE,
        ));
        assert!(matches!(
            NativeTrayBackend::availability(&tray_before),
            TrayAvailability::Available
        ));
        assert_ne!(
            tray_before.layout_thumbnail_rgba(LayoutId::Tall),
            tray_after.layout_thumbnail_rgba(LayoutId::Tall),
            "the tray layout thumbnail follows the probe drawn values"
        );
    });
}
