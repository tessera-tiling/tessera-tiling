// SPDX-License-Identifier: GPL-3.0-or-later
//! A question hides with the window it is over, and the core hears that as a cancel: the
//! state does not stay Busy, so the same question opens again when the window comes back.

use std::rc::Rc;
use std::sync::Arc;

use crate::support::{self, find_named, settle};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{IntegrationHandle, IntegrationState, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};
use tessera_ui_test_support::test_support::FakeIntegration as Fake;

/// The widget name of the consent question's window, as the provider names it.
const DIALOG: &str = tessera_ui_gtk_toolkit::preferences::CONSENT_DIALOG_NAME;

/// The consent question while it is open: a visible modal window over `window`.
fn question(window: &gtk4::ApplicationWindow) -> Option<gtk4::Window> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
        .find(|toplevel| {
            toplevel.widget_name() == DIALOG
                && toplevel.is_visible()
                && toplevel.transient_for().as_ref() == Some(window.upcast_ref())
        })
}

/// The install button of the About page.
fn install_button(window: &gtk4::ApplicationWindow) -> gtk4::Button {
    let stack = support::widgets_under(window.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Stack>().ok())
        .find(|stack| stack.child_by_name("spacing").is_some())
        .expect("the section stack");
    stack.set_visible_child_name(SectionId::About.id());
    settle();
    let about = stack
        .child_by_name(SectionId::About.id())
        .expect("the About page");
    find_named(&about, "debug.integration-install")
        .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
        .expect("the group offers the install")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_the_owner_cancels_the_question_so_it_opens_again() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.peerFactory.ownerHide");
        let fake = Fake::new(IntegrationState::Absent);
        let model = {
            let fake: Arc<Fake> = fake.clone();
            move || {
                let mut model = PreferencesModel::from_config(
                    Settings::default(),
                    &Localizer::with_locale("en"),
                );
                model.debug.integration = Some(IntegrationHandle::new(fake.clone()));
                model
            }
        };
        let services = PreferencesServices::new(Rc::new(model), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        settle();

        install_button(&window).emit_clicked();
        settle();
        assert!(question(&window).is_some(), "the click opens the question");

        window.set_visible(false);
        settle();
        assert!(
            question(&window).is_none(),
            "the question hides with its owner"
        );

        window.present();
        settle();
        install_button(&window).emit_clicked();
        settle();
        assert!(
            question(&window).is_some(),
            "the state heard a cancel, so it is not Busy and the question opens again"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_owned_window_with_no_handler_stays_hidden_when_the_owner_comes_back() {
    use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_gtk_toolkit::peers::GtkFactory;

    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.peerFactory.ownerHideBare");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let dialog = NodeId::root(Surface::Preferences).child("dialog");
        let tree =
            Tree::new(TreeNode::new(dialog.clone(), NodeKind::Dialog)).expect("one node is a tree");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the dialog realizes");
        let owned = realizer
            .factory()
            .native(&dialog)
            .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
            .expect("a dialog is a window");
        let owner = gtk4::Window::new();
        owned.set_transient_for(Some(&owner));
        owner.present();
        owned.present();
        settle();
        assert!(owned.is_visible(), "the window is open over its owner");

        owner.set_visible(false);
        settle();
        owner.present();
        settle();
        assert!(
            !owned.is_visible(),
            "no handler took the close-request, so the hook hid the window"
        );
        owner.close();
    });
}
