// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Adwaita peers expose live GTK widgets to the shared core-value conformance harness.

use tessera_ui_linux_test_support::gtk as gtk_support;

use std::collections::HashMap;
use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_adwaita::peers::AdwFactory;
use tessera_ui_linux_test_support::gtk::behavior::{
    AccentWindow, FIRST_ACCENT, KeyboardWindow, LiveHud, LiveRecorder,
    assert_hud_window_plays_timeline, cycle_rows, live,
};
use tessera_ui_test_support::adapters::FakeSystemAppearance;
use tessera_ui_test_support::conformance::{
    ProvidedNode, assert_accent_refresh_conforms, assert_cycle_rows_conform, assert_hud_conforms,
    assert_keyboard_conforms, assert_provider_repeats_no_core_value, assert_recorder_follows_core,
    contributed_page_tree, control_and_rule_form_tree, layout_suggestion_page_tree,
};

#[path = "provider_core_values/cycle_list.rs"]
mod cycle_list;
#[path = "provider_core_values/keyed_edits.rs"]
mod keyed_edits;
#[path = "provider_core_values/notice_click.rs"]
mod notice_click;
#[path = "provider_core_values/reader.rs"]
mod reader;
#[path = "provider_core_values/reduced_motion.rs"]
mod reduced_motion;
#[path = "provider_core_values/selected_page.rs"]
mod selected_page;
#[path = "provider_core_values/whole_texts.rs"]
mod whole_texts;

#[test]
#[ignore = "needs a GTK display and libadwaita"]
fn rapid_move_native_conformance() {
    const TEST: &str = "rapid_move_native_conformance";
    live(TEST, || {
        if tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            gtk_support::behavior::assert_rapid_moves(
                tessera_ui_linux_test_support::adwaita::adwaita_look(),
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_provider_repeats_no_value_the_core_decides() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        if gtk4::init().is_err() {
            tessera_ui_test_support::test_support::test_env::skip(
                "the_provider_repeats_no_value_the_core_decides",
                "GTK display is unavailable",
            );
            return;
        }
        let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() else {
            return;
        };
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.AdwCoreValuesTest")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let localizer = Localizer::with_locale("en");
        let mut trees = reference_trees();
        trees.extend(tessera_ui_test_support::conformance::problem_trees());
        trees.push(tessera_ui_test_support::conformance::welcome_window_tree());
        trees.push(control_and_rule_form_tree());
        trees.push(contributed_page_tree());
        trees.push(tessera_ui_test_support::conformance::broken_configuration_tree());
        trees.push(tessera_ui_test_support::conformance::integration_page_tree());
        trees.push(layout_suggestion_page_tree::<tessera_ui_adwaita::AdwProfile>());
        trees.push(tessera_ui_test_support::conformance::swap_bands_tree());
        let mut provided = Vec::new();

        for tree in &trees {
            let mut realizer = Realizer::new(
                AdwFactory::new(
                    look.adw(),
                    &app,
                    Rc::new(Localizer::with_locale("en")),
                    Rc::new(|_| {}),
                )
                .expect("libadwaita initializes"),
            );
            realizer
                .realize(
                    tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the tree realizes with container placement");
            // Toasts present from an idle callback: run what realize queued so the overlay
            // shows them before their titles are read.
            gtk_support::settle();
            let factory = realizer.factory();
            let records: HashMap<_, _> = factory
                .inventory()
                .into_iter()
                .map(|record| (record.id.clone(), record))
                .collect();

            for node in tree.nodes() {
                let (Some(record), Some(widget)) =
                    (records.get(&node.id), factory.native(&node.id))
                else {
                    continue;
                };
                let id = node.id.to_string();
                let key = id
                    .rsplit('/')
                    .next()
                    .and_then(|last| last.split_once(':'))
                    .map(|(_, key)| key.to_owned());
                let default_button = gtk_support::conformance::default_of(&widget, node.kind)
                    .and_then(|default| {
                        tree.nodes().find(|other| {
                            factory.native(&other.id).as_ref() == Some(&default)
                                || factory.control_of(&other.id).as_ref() == Some(&default)
                        })
                    })
                    .map(|button| button.id.to_string());
                let row_body = if widget.has_css_class("tessera-boxed") {
                    "boxed"
                } else if widget.has_css_class("link")
                    || widget.has_css_class("tessera-disclosure-button")
                {
                    "link"
                } else {
                    "plain"
                };
                // The recorder shows its combination until pressed; press it, then read the
                // prompt it listens with, as the core names it.
                if record.kind == NodeKind::ShortcutRecorder
                    && !node.shortcut_action
                    && let Some(control) = factory.control_of(&node.id)
                    && let Some(button) = control.downcast_ref::<gtk4::Button>()
                {
                    button.emit_clicked();
                }
                provided.push(ProvidedNode {
                    id,
                    kind: format!("{:?}", record.kind),
                    default_button,
                    row_body: row_body.to_owned(),
                    key,
                    selected: gtk_support::conformance::selected_of(&widget, node),
                    text: if record.kind == NodeKind::Toast {
                        // The toast lives in the overlay, not in a widget: read what
                        // libadwaita's own toast object shows.
                        factory.toast_title(&node.id).unwrap_or_default()
                    } else if record.kind == NodeKind::Hud {
                        // The realized card stays empty until the HUD is shown: show the node
                        // text on a live HUD and read back what its card draws.
                        gtk_support::conformance::hud_text(
                            &app,
                            &localizer,
                            &node
                                .text
                                .as_ref()
                                .map(|text| text.resolve(&localizer))
                                .unwrap_or_default(),
                        )
                    } else {
                        gtk_support::conformance::text_of(&widget, record.kind)
                    },
                });
            }
        }

        // The tray menu and the notification are drawn by the desktop, not by a widget.
        assert_provider_repeats_no_core_value(&trees, &localizer, &provided, &|node| {
            matches!(node.kind, NodeKind::TrayMenu | NodeKind::Notification)
        });
    });
}

/// A change of the platform accent repaints the open layout previews through the core.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_previews_repaint_when_the_system_accent_changes() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    const TEST: &str = "the_previews_repaint_when_the_system_accent_changes";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let source = FakeSystemAppearance::watching(Some(FIRST_ACCENT));
        let mut window = AccentWindow::new(tessera_ui_linux_test_support::adwaita::adwaita_look());
        assert_accent_refresh_conforms::<tessera_ui_adwaita::AdwProfile>(&mut window, source);
    });
}

/// Native keys move and restore the focus as the core says; the sidebar rows are exposed as the profile names them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_keyboard_and_the_accessibility_tree_follow_the_core() {
    const TEST: &str = "the_keyboard_and_the_accessibility_tree_follow_the_core";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let app =
            tessera_ui_linux_test_support::gtk::application("app.tesseratiling.test.adw_behavior");
        let mut window =
            KeyboardWindow::new(&app, tessera_ui_linux_test_support::adwaita::adwaita_look());
        assert_keyboard_conforms::<tessera_ui_adwaita::AdwProfile, _>(
            &mut window,
            &Localizer::with_locale("en"),
        );
    });
}

/// The live HUD draws and speaks the core's card, with the window count only when the model holds it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_shows_what_the_core_declares() {
    const TEST: &str = "the_hud_shows_what_the_core_declares";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let app =
            tessera_ui_linux_test_support::gtk::application("app.tesseratiling.test.adw_behavior");
        let localizer = Localizer::with_locale("de");
        let mut hud = LiveHud::new(&app, &localizer);
        assert_hud_conforms(&mut hud, &localizer);
        hud.assert_notice_contrast();
        tessera_ui_linux_test_support::gtk::behavior::assert_notice_press(
            TEST,
            &hud,
            &tessera_ui_tables::adwaita::Libadwaita,
        );
        hud.assert_painted_contrast(&localizer);
    });
}

/// The swap offer stays whole in every shipped language at 430 and 1120.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn swap_offer_provider_shows_the_whole_offer_in_every_language() {
    const TEST: &str = "swap_offer_provider_shows_the_whole_offer_in_every_language";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let app =
            tessera_ui_linux_test_support::gtk::application("app.tesseratiling.test.adw_behavior");
        tessera_ui_test_support::conformance::assert_swap_offer_conforms(|locale| {
            LiveHud::new(&app, &Localizer::with_locale(locale))
        });
    });
}

/// The HUD window's opacity follows the core timeline frame by frame.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_window_plays_the_core_timeline() {
    const TEST: &str = "the_hud_window_plays_the_core_timeline";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let app =
            tessera_ui_linux_test_support::gtk::application("app.tesseratiling.test.adw_behavior");
        assert_hud_window_plays_timeline(TEST, &LiveHud::new(&app, &Localizer::with_locale("en")));
    });
}

/// The shortcut recorder means by each native key press what the core's chord grammar says.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_recorder_follows_the_core_chord_grammar() {
    const TEST: &str = "the_recorder_follows_the_core_chord_grammar";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let app =
            tessera_ui_linux_test_support::gtk::application("app.tesseratiling.test.adw_behavior");
        let mut recorder =
            LiveRecorder::new(tessera_ui_linux_test_support::adwaita::adwaita_look(), &app);
        recorder.contributed_row();
        assert_recorder_follows_core(&mut recorder);
    });
}

/// Every cycle row draws its picture in the box the core declares and shows no number.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cycle_rows_draw_the_core_picture_box_and_no_number() {
    const TEST: &str = "the_cycle_rows_draw_the_core_picture_box_and_no_number";
    live(TEST, || {
        if !tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(TEST) {
            return;
        }
        let (model, rows) = cycle_rows(tessera_ui_linux_test_support::adwaita::adwaita_look());
        assert_cycle_rows_conform(&model, &rows);
    });
}

/// Each drag-modifier key of the Mouse page is drawn with the drawn key cap padding and border,
/// the bottom border thicker than the others.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_key_cap_takes_the_drawn_key_cap_values() {
    const TEST: &str = "a_key_cap_takes_the_drawn_key_cap_values";
    live(TEST, || {
        use tessera_ui::toolkit::component::Look;
        let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() else {
            return;
        };
        let app = gtk_support::conformance::application();
        let drawn = DrawnValues::DEFAULT;
        let cap = drawn.keycap;
        let tree = tessera_ui_test_support::conformance::sweep::<tessera_ui_adwaita::AdwProfile>(
            tessera_ui::Platform::Linux,
        )
        .find(|page| page.section == tessera_ui::SectionId::Mouse)
        .expect("the sweep has the Mouse page")
        .tree;
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(
            AdwFactory::new(
                look.adw(),
                &app,
                Rc::new(Localizer::with_locale("en")),
                Rc::new(|_| {}),
            )
            .expect("libadwaita initializes"),
        );
        realizer
            .realize(&tree, &drawn, &localizer, Placement::Containers)
            .expect("the Mouse page realizes");
        let window = gtk4::Window::new();
        tessera_ui_gtk_toolkit::preferences::style::scheme::install(
            &window,
            &drawn,
            tessera_ui::color_scheme::SchemeChoice::Light,
        );
        let mut keys = 0;
        for node in tree.nodes().filter(|node| node.look == Look::Keycap) {
            let key = realizer
                .factory()
                .native(&node.id)
                .expect("each key cap has a widget");
            if key.root().is_none() {
                let mut top = key.clone();
                while let Some(parent) = top.parent() {
                    top = parent;
                }
                window.set_child(Some(&top));
            }
            #[allow(deprecated)]
            let (padding, border) = (key.style_context().padding(), key.style_context().border());
            let sides = |b: gtk4::Border| [b.top(), b.right(), b.bottom(), b.left()].map(i32::from);
            let px = |value: u32| i32::try_from(value).expect("a key cap length fits");
            let (block, inline) = (px(cap.shape.padding_block), px(cap.shape.padding_inline));
            assert_eq!(
                sides(padding),
                [block, inline, block, inline],
                "{} padding",
                node.id
            );
            let (edge, bottom) = (px(cap.shape.border_width), px(cap.bottom_border_width));
            assert_eq!(
                sides(border),
                [edge, edge, bottom, edge],
                "{} border",
                node.id
            );
            keys += 1;
        }
        assert!(keys > 1, "the drag modifier has more than one key");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_reorder_hint_draws_the_core_keycaps() {
    use tessera_ui_test_support::conformance::{assert_reorder_hint_keycaps, sweep};

    live("the_reorder_hint_draws_the_core_keycaps", || {
        let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() else {
            return;
        };
        let app = gtk_support::conformance::application();
        let tree = sweep::<tessera_ui_adwaita::AdwProfile>(tessera_ui::Platform::Linux)
            .find(|page| page.section == tessera_ui::SectionId::Layouts)
            .expect("the sweep has the Layouts page")
            .tree;
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(
            AdwFactory::new(
                look.adw(),
                &app,
                Rc::new(Localizer::with_locale("en")),
                Rc::new(|_| {}),
            )
            .expect("libadwaita initializes"),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the Layouts page realizes");
        assert_reorder_hint_keycaps(&tree, &localizer, |node| {
            let widget = realizer.factory().native(&node.id)?;
            widget
                .has_css_class("keycap")
                .then(|| gtk_support::conformance::text_of(&widget, node.kind))
        });
    });
}

#[test]
fn undo_notice_keyboard_and_long_question() {
    tessera_ui_test_support::conformance::assert_undo_conforms::<tessera_ui_adwaita::AdwProfile>();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_control_that_is_off_says_why() {
    use tessera_ui_linux_test_support::gtk::behavior::shown_reason;
    use tessera_ui_test_support::conformance::assert_disabled_reason_conforms;

    live("a_control_that_is_off_says_why", || {
        let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() else {
            return;
        };
        let app = gtk_support::conformance::application();
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(
            AdwFactory::new(
                look.adw(),
                &app,
                Rc::new(Localizer::with_locale("en")),
                Rc::new(|_| {}),
            )
            .expect("libadwaita initializes"),
        );
        assert_disabled_reason_conforms::<tessera_ui_adwaita::AdwProfile>(
            tessera_ui::Platform::Linux,
            |step| {
                realizer
                    .realize(
                        &step.tree,
                        &DrawnValues::DEFAULT,
                        &localizer,
                        Placement::Containers,
                    )
                    .expect("the page realizes");
                let factory = realizer.factory();
                step.rows
                    .iter()
                    .map(|row| {
                        shown_reason(row, |id| {
                            if *id == row.control {
                                factory.control_of(id)
                            } else {
                                factory.native(id)
                            }
                        })
                    })
                    .collect()
            },
        );
        tessera_ui_test_support::conformance::assert_shortcut_states::<
            tessera_ui_adwaita::AdwProfile,
        >(tessera_ui::Platform::Linux, |tree| {
            use tessera_ui::toolkit::component::NodeKind;
            realizer
                .realize(
                    tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the shortcuts page realizes");
            let factory = realizer.factory();
            tree.realized_nodes(false)
                .filter_map(|node| {
                    use gtk4::AccessibleState;
                    use tessera_ui_linux_test_support::gtk::accessible_state_is;
                    let (widget, state) = match node.kind {
                        NodeKind::Fold => (
                            factory.control_of(&node.id.child("toggle"))?,
                            AccessibleState::Expanded,
                        ),
                        NodeKind::Chip => (factory.control_of(&node.id)?, AccessibleState::Pressed),
                        _ => return None,
                    };
                    // GTK publishes the initial pressed state in GtkToggleButton::realize.
                    if state == AccessibleState::Pressed {
                        widget.realize();
                    }
                    let on = [true, false]
                        .into_iter()
                        .find(|value| accessible_state_is(&widget, state, *value))?;
                    Some((node.id.clone(), on))
                })
                .collect()
        });
    });
}

#[test]
#[ignore = "needs a GTK display"]
fn page_notice_looks_and_values() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        gtk4::init().expect("GTK display");
        let look = tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.AdwCoreValuesTest")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let factory = AdwFactory::new(
            look.adw(),
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");
        let drawn = DrawnValues::for_design(tessera_ui::provider::Design::Gnome);
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(factory);
        tessera_ui_test_support::conformance::assert_page_notices(&drawn, 0, 0, |tree, level| {
            realizer
                .realize(tree, &drawn, &localizer, Placement::Containers)
                .expect("notice");
            let band = realizer.factory().native(&tree.root().id).expect("banner");
            tessera_ui_linux_test_support::gtk::conformance::notice_parts(band, level)
        });
    });
}

#[test]
#[ignore = "needs a live desktop session"]
fn permission_level_colors() {
    use tessera_ui_linux_test_support::gtk::{contributed, synced};
    contributed::without_portals();
    synced(|| {
        gtk4::init().expect("GTK display");
        contributed::anchors_mount(
            tessera_ui_linux_test_support::adwaita::adwaita_look(),
            "adwaita.permission_level_colors",
        );
    });
}

#[test]
#[ignore = "needs a live desktop session"]
fn the_chosen_permission_level_shows_its_focus_ring() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        gtk4::init().expect("GTK display");
        tessera_ui_linux_test_support::gtk::contributed::chosen_level_shows_its_focus_ring(
            tessera_ui_linux_test_support::adwaita::adwaita_look(),
            "adwaita.level_focus_ring",
        );
    });
}

#[test]
#[ignore = "needs a live desktop session"]
fn the_primary_label_follows_the_reported_mid_blue_accent() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        tessera_ui_linux_test_support::gtk::behavior::assert_system_primary_pair(
            tessera_ui_linux_test_support::adwaita::adwaita_look(),
        );
    });
}

#[test]
#[ignore = "needs a private GTK display"]
fn the_selected_cycle_row_keeps_a_distinct_drop_edge() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        tessera_ui_linux_test_support::gtk::behavior::assert_cycle_drop_edge(
            tessera_ui_linux_test_support::adwaita::adwaita_look(),
        );
    });
}
