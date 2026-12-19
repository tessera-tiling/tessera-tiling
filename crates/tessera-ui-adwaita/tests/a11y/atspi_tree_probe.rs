// SPDX-License-Identifier: GPL-3.0-or-later
//! AT-SPI probe of the libadwaita preferences window: opens it, reads the accessibility tree
//! over the bus the way a screen reader does, and asserts roles, names and states of the controls.
//!
//! Needs a display and the registry that `the all live session|gate` starts
//! (`TESSERA_ATSPI=1`), so it is `#[ignore]`d. Without the registry it prints `UNRUN` and
//! returns; with it, an unreachable registry or tree fails.

use crate::support;

use crate::support::atspi::{
    assert_every_section_is_a_named_tab_panel, assert_preferences_tree, assert_section_tree,
    assert_unavailable_session_page, listed_session_windows, registry_or_unrun, tree_when,
};
use crate::support::{adwaita_look, en_localizer, open_folds, settle, wait_until};

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_settings::{NotificationStyle, Settings};
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

#[test]
#[ignore = "needs the all live session|gate: an X display and the AT-SPI registry"]
fn adwaita_preferences_atspi_tree_exposes_roles_names_and_states() {
    if !registry_or_unrun("adwaita_preferences_atspi_tree_exposes_roles_names_and_states") {
        return;
    }
    if !support::libadwaita_or_unrun(
        "adwaita_preferences_atspi_tree_exposes_roles_names_and_states",
    ) {
        return;
    }
    crate::support::synced(read_the_tree_of_both_channels);
}

fn read_the_tree_of_both_channels() {
    let app = support::application("app.tesseratiling.test.adwAtspiProbe");
    let localizer = en_localizer();
    let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
    // GTK 4.24 exposes no content of a page not on screen (4.18 did), and the window opens on
    // Session: the HUD switches sit on the Application page, so open there to read them.
    model.active_tab = SectionId::Application;

    // Default channel (System): the HUD options are not offered, so no HUD switch shows.
    let title = localizer.text("ui-preferences-title");
    let system = tessera_ui_gtk_toolkit::present_preferences(
        &app,
        adwaita_look().as_ref(),
        &model,
        Rc::new(|_| {}),
    );
    system.present();
    settle();
    let tree = tree_when(Duration::from_secs(15), settle, |t| {
        t.with_role("window").iter().any(|w| w.name == title) && !t.with_role("switch").is_empty()
    })
    .unwrap_or_else(|e| panic!("AT-SPI tree of the System-channel preferences: {e}"));
    support::atspi::assert_hud_switch_not_exposed(&tree, &localizer, "adwaita");

    // This window cannot list windows (the default): its Session page has no list, and says so
    // in text a reader finds.
    let session = SectionId::Session.title(&localizer);
    support::find_stack_with(&system.clone().upcast(), SectionId::Session.id())
        .expect("the sections stack exists")
        .set_visible_child_name(SectionId::Session.id());
    settle();
    let tree = tree_when(Duration::from_secs(15), settle, |t| {
        t.with_role("tab panel")
            .iter()
            .any(|p| p.name == session && !p.children.is_empty())
    })
    .unwrap_or_else(|e| panic!("AT-SPI tree of the Session page without a list: {e}"));
    assert_unavailable_session_page(&tree, &localizer, "adwaita");
    system.destroy();
    tree_when(Duration::from_secs(15), settle, |t| {
        !t.with_role("window").iter().any(|w| w.name == title)
    })
    .unwrap_or_else(|e| panic!("the System-channel window did not leave the tree: {e}"));
    // The HUD options are offered only on the overlay channel; the audit needs them built.
    model.general.notification_style = NotificationStyle::Hud;
    let snapshot = model.clone();
    let model_view = model.clone();
    configure_application_with_look(
        &app,
        adwaita_look(),
        model,
        PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(())))
            // The session lists a window, so the Session page draws its list.
            .with_open_windows(Rc::new(listed_session_windows)),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    app.windows()[0].present();
    settle();

    let title = localizer.text("ui-preferences-title");
    let open = |what: &str| {
        tree_when(Duration::from_secs(15), settle, |t| {
            t.with_role("window").iter().any(|w| w.name == title)
                && !t.with_role("switch").is_empty()
        })
        .unwrap_or_else(|e| panic!("AT-SPI tree of the {what} preferences: {e}"))
    };

    let tree = open("libadwaita");
    assert_preferences_tree(&tree, &localizer, "adwaita");

    let window: gtk4::Widget = app.windows()[0].clone().upcast();
    let stack = support::find_stack_with(&window, SectionId::Session.id())
        .expect("the sections stack exists");
    assert_every_section_is_a_named_tab_panel(&tree, &stack, &localizer, "adwaita");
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
            tree_when(Duration::from_secs(15), settle, |t| {
                t.with_role("tab panel")
                    .iter()
                    .any(|p| p.name == title && !p.children.is_empty())
            })
            .unwrap_or_else(|e| panic!("AT-SPI tree of the {title} page: {e}"))
        };
        stack.set_visible_child_name(section.id());
        settle();
        open_folds(&stack);
        settle();
        let except: &[&str] = if section == SectionId::Spacing {
            &SIDES
        } else {
            &[]
        };
        assert_section_tree(
            &read(),
            &localizer,
            &model_view,
            section,
            "adwaita",
            false,
            except,
        );
        if section == SectionId::Spacing {
            let sides = support::find_named(&window, "spacing.padding-sides")
                .expect("the sides switch is on the Spacing page");
            sides.set_property("active", true);
            settle();
            assert_section_tree(
                &read(),
                &localizer,
                &model_view,
                section,
                "adwaita",
                false,
                &["spacing.padding"],
            );
        }
    }
}
