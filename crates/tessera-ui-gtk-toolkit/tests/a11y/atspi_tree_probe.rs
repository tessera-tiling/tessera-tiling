// SPDX-License-Identifier: GPL-3.0-or-later
//! AT-SPI probe of the GTK preferences window: opens it, reads the accessibility tree over the
//! bus the way a screen reader does, and asserts roles, names and states of the controls.
//!
//! Needs the registry that `the all live session|gate` starts (`TESSERA_ATSPI=1`); without
//! it the test prints `UNRUN` and returns. With it, an unreachable registry or tree fails.
use crate::support;

use std::rc::Rc;
use std::time::Duration;

use crate::support::atspi::{
    assert_every_section_is_a_named_tab_panel, assert_hud_switch_not_exposed,
    assert_preferences_tree, assert_section_tree, assert_unavailable_session_page,
    listed_session_windows, registry_or_unrun, tree_when, unavailable_session_page_problems,
};
use crate::support::open_folds;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::{NotificationStyle, Settings};
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::{PlainLook, PreferencesServices};
use tessera_ui_gtk_toolkit::{present_preferences, present_preferences_with_services};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_preferences_atspi_tree_exposes_roles_names_and_states() {
    use tessera_ui::preferences::navigation::SectionId;
    if !registry_or_unrun("gtk_preferences_atspi_tree_exposes_roles_names_and_states") {
        return;
    }
    gtk4::test_synced(|| {
        // The other tests of the target share this process, and the windows they left stand in
        // the same AT-SPI tree under the same title: the probe reads only the windows it opens.
        for window in gtk4::Window::list_toplevels() {
            window
                .downcast::<gtk4::Window>()
                .expect("a toplevel is a window")
                .destroy();
        }
        let app = support::application("app.tesseratiling.test.gtkAtspiProbe");
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        // Pages are built when first shown, and the window opens on Session: the HUD switches
        // sit on the Application page, so a tree read before it is shown holds none of them.
        model.active_tab = SectionId::Application;
        let title = localizer.text("ui-preferences-title");

        // Default channel (System): the HUD options are not offered, so no HUD switch shows.
        let system = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        system.present();
        support::settle();
        let tree = tree_when(Duration::from_secs(15), support::settle, |t| {
            t.with_role("window").iter().any(|w| w.name == title)
                && !t.with_role("switch").is_empty()
        })
        .unwrap_or_else(|e| panic!("AT-SPI tree of the System-channel preferences: {e}"));
        assert_hud_switch_not_exposed(&tree, &localizer, "gtk");

        // This window cannot list windows (the default): its Session page has no list, and
        // says so in text a reader finds.
        support::find_stack_with(&system.clone().upcast(), SectionId::Session.id())
            .expect("the sections stack exists")
            .set_visible_child_name(SectionId::Session.id());
        support::settle();
        open_folds(&system);
        support::settle();
        let last_problems = std::cell::RefCell::new(Vec::new());
        let tree = tree_when(Duration::from_secs(15), support::settle, |t| {
            let problems = unavailable_session_page_problems(t, &localizer);
            let complete = problems.is_empty();
            *last_problems.borrow_mut() = problems;
            complete
        })
        .unwrap_or_else(|e| {
            panic!(
                "AT-SPI tree of the Session page without a list: {e}: {:#?}",
                last_problems.borrow()
            )
        });
        assert_unavailable_session_page(&tree, &localizer, "gtk");
        system.destroy();
        drop(system);
        tree_when(Duration::from_secs(15), support::settle, |t| {
            !t.with_role("window").iter().any(|w| w.name == title)
        })
        .unwrap_or_else(|e| panic!("the System-channel window did not leave the tree: {e}"));

        // The overlay channel offers the HUD options; the full audit needs them built.
        model.general.notification_style = NotificationStyle::Hud;
        // The session lists a window, so the Session page draws its list.
        let snapshot = model.clone();
        let services =
            PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(())))
                .with_open_windows(Rc::new(listed_session_windows));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        support::settle();

        let tree = tree_when(Duration::from_secs(15), support::settle, |t| {
            t.with_role("window").iter().any(|w| w.name == title)
                && !t.with_role("switch").is_empty()
        })
        .unwrap_or_else(|e| panic!("AT-SPI tree of the GTK preferences: {e}"));
        assert_preferences_tree(&tree, &localizer, "gtk");

        let stack = support::find_stack_with(&window.clone().upcast(), SectionId::Session.id())
            .expect("the sections stack exists");
        assert_every_section_is_a_named_tab_panel(&tree, &stack, &localizer, "gtk");
        // The fields of the sides exist only while "Adjust each side" is on, the one distance only while
        // it is off: that page is read in both states.
        const SIDES: [&str; 4] = [
            "spacing.padding-top",
            "spacing.padding-right",
            "spacing.padding-bottom",
            "spacing.padding-left",
        ];
        for section in SectionId::all().iter().copied() {
            let title = section.title(&localizer);
            let read = || {
                tree_when(Duration::from_secs(15), support::settle, |t| {
                    t.with_role("tab panel")
                        .iter()
                        .any(|p| p.name == title && !p.with_role("heading").is_empty())
                })
                .unwrap_or_else(|e| panic!("AT-SPI tree of the {title} page: {e}"))
            };
            stack.set_visible_child_name(section.id());
            support::settle();
            open_folds(&stack);
            support::settle();
            let except: &[&str] = match section {
                SectionId::Spacing => &SIDES,
                _ => &[],
            };
            assert_section_tree(&read(), &localizer, &model, section, "gtk", true, except);
            if section == SectionId::Spacing {
                let sides = support::find_named(
                    &window.clone().upcast::<gtk4::Widget>(),
                    "spacing.padding-sides",
                )
                .expect("the sides switch is on the Spacing page");
                sides.set_property("active", true);
                support::settle();
                assert_section_tree(
                    &read(),
                    &localizer,
                    &model,
                    section,
                    "gtk",
                    true,
                    &["spacing.padding"],
                );
            }
        }
    });
}
