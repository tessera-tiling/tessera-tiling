// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use gtk4::prelude::*;
use support::{find_named, find_widget, settle, wait_until};
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::dialogs::{default_button, reset_layouts, window_id};
use tessera_ui::preferences::pages::rule_editor;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

/// The button the core's text `key` labels, in any open window: the peer of that node.
fn peer(key: &str) -> Option<gtk4::Widget> {
    let text = Localizer::with_locale("en").text(key);
    gtk4::Window::list_toplevels().into_iter().find_map(|top| {
        find_widget(&top, &|w| {
            w.downcast_ref::<gtk4::Button>()
                .is_some_and(|b| b.label().as_deref() == Some(text.as_str()))
        })
    })
}

fn default_of(peer: &gtk4::Widget) -> Option<gtk4::Widget> {
    peer.root()?
        .downcast::<gtk4::Window>()
        .ok()?
        .default_widget()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rule_editor_and_the_reset_question_default_to_the_button_the_core_names() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.dialogDefault");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let services = PreferencesServices::new(
            std::rc::Rc::new(move || model.clone()),
            std::rc::Rc::new(|_| Ok(())),
        );
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let stack = support::section_stack(window.upcast_ref());

        stack.set_visible_child_name("rules");
        let new_button = support::rules_node(&["new"]);
        wait_until(|| find_named(window.upcast_ref(), &new_button).is_some());
        let new: gtk4::Button = support::named(window.upcast_ref(), &new_button);
        new.emit_clicked();
        settle();
        let editor = rule_editor::dialog_id(&window_id());
        let want = editor.child("footer").child("save");
        let node = tessera_ui::toolkit::component::TreeNode::new(
            editor,
            tessera_ui::toolkit::component::NodeKind::Dialog,
        );
        assert_eq!(default_button(&node), Some(want));
        let save = peer("ui-rule-editor-save").expect("the editor realizes its save button");
        assert_eq!(
            default_of(&save),
            Some(save.clone()),
            "Save is the editor's default"
        );

        // Close the editor, then ask the reset question.
        gtk4::prelude::GtkWindowExt::close(&window);
        settle();
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let stack = support::section_stack(window.upcast_ref());
        stack.set_visible_child_name("about");
        wait_until(|| {
            find_named(
                window.upcast_ref(),
                tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
            )
            .is_some()
        });
        let reset: gtk4::Button = support::named(
            window.upcast_ref(),
            tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
        );
        reset.emit_clicked();
        settle();
        let node = reset_layouts(&window_id());
        let want = default_button(&node).expect("a question names its default");
        assert_eq!(want, node.id.child("cancel"));
        let cancel =
            peer("ui-reset-layouts-cancel").expect("the question realizes its default button");
        assert_eq!(
            default_of(&cancel),
            Some(cancel.clone()),
            "Cancel is the question's default"
        );
        window.destroy();
    });
}
