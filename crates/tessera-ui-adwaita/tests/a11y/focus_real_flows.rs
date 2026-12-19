// SPDX-License-Identifier: GPL-3.0-or-later
//! The real controls that switch themselves off while the keyboard is on them
//! (layout cycle buttons, floating rule buttons, the click picker) must hand
//! the focus to their list instead of dropping it to nothing: GTK clears the
//! focus of a widget that turns insensitive and the reader starts over at the
//! top of the window (WCAG 2.4.3, 2.4.7).
//! `a11y_focus_kept_when_a_control_disables` proves the helper on synthetic
//! widgets; these tests drive the built preferences window. The click-picker
//! flows that fill a field live in `a11y_click_picker_focus`.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y_focus_real_flows`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::{each_look, en, en_localizer, find_named, section_stack, settle, wait_until};

/// The open preferences window in English with the layouts section shown.
fn present(
    style: &str,
    look: &dyn GtkLook,
    id: &str,
    page_name: &str,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    let mut model = PreferencesModel::from_config(Settings::default(), &en_localizer());
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Grid];
    model.floating.add_application("org.first");
    present_model(style, look, id, page_name, &model)
}

/// [`present`] with the model the caller built.
fn present_model(
    style: &str,
    look: &dyn GtkLook,
    id: &str,
    page_name: &str,
    model: &PreferencesModel,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.a11y_focus_real_flows.{style}.{id}"
    ));

    let window = present_preferences(&app, look, model, Rc::new(|_| {}));
    window.present();
    let stack = section_stack(window.upcast_ref());
    stack.set_visible_child_name(page_name);
    assert!(
        wait_until(|| window.is_active() && stack.is_mapped()),
        "the {page_name} section is on screen"
    );
    settle();

    (app, window)
}

/// The widget of one preferences section, the scope every lookup below uses.
fn page(window: &gtk4::ApplicationWindow, name: &str) -> gtk4::Widget {
    section_stack(window.upcast_ref())
        .child_by_name(name)
        .unwrap_or_else(|| panic!("the window has a {name} section"))
}

/// The rows of the cycle in the gallery, in order.
fn cycle_rows(scope: &gtk4::Widget) -> Vec<gtk4::Widget> {
    support::widgets_under(&gallery(scope))
        .into_iter()
        .filter(|widget| {
            widget.is::<gtk4::ListBoxRow>() && !widget.has_css_class("tessera-add-row")
        })
        .filter(|row| {
            support::widgets_under(row)
                .into_iter()
                .all(|child| child.downcast_ref::<gtk4::Button>().is_none())
        })
        .collect()
}

/// The button on the detail card whose label is the catalog text `id`.
fn detail_button(scope: &gtk4::Widget, id: &str) -> gtk4::Button {
    support::button_labelled(scope, &en(id))
}

/// The Move menu on the detail card of the layout shown.
fn move_menu(scope: &gtk4::Widget) -> gtk4::MenuButton {
    support::find_widget(scope, &|widget| widget.is::<gtk4::MenuButton>())
        .and_downcast()
        .expect("the shown layout has its Move menu")
}

/// The button inside the gallery that opens the "Add to the cycle" dialog.
fn add_button(scope: &gtk4::Widget) -> gtk4::Button {
    support::button_labelled(&gallery(scope), &en("ui-layouts-add-layout"))
}

/// The gallery of the Layouts section: the group that holds one drawn card per layout.
fn gallery(scope: &gtk4::Widget) -> gtk4::Widget {
    find_named(scope, "layouts.gallery").expect("the section has a gallery")
}

/// The first catalog card of the open sheet: a layer of the window or a window of its own.
fn wait_for_card() -> Option<gtk4::Widget> {
    let find = || {
        gtk4::Window::list_toplevels().into_iter().find_map(|top| {
            support::widgets_under(&top)
                .into_iter()
                .find(|widget| widget.has_css_class("tessera-catalog-card") && widget.is_mapped())
        })
    };
    wait_until(|| find().is_some());
    find()
}

fn focus_in_gallery(window: &gtk4::ApplicationWindow, scope: &gtk4::Widget, what: &str) {
    let gallery = gallery(scope);
    let focus = RootExt::focus(window);
    assert!(
        focus
            .as_ref()
            .is_some_and(|focus| *focus == gallery || focus.is_ancestor(&gallery)),
        "{what}: the focus moved out of the gallery, got {focus:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn layout_move_after_that_reaches_the_end_keeps_the_focus_in_the_cycle() {
    each_look(|style, look| {
        let (_app, window) = present(style, look.as_ref(), "move", "layouts");
        let scope = page(&window, "layouts");
        assert_eq!(
            cycle_rows(&scope).len(),
            3,
            "the model's cycle holds three layouts"
        );
        // Walk the shown layout to the end of the cycle through its Move menu, focused before
        // each pick: "Move later" is the first move from the first place, the third from the
        // second.
        for later in [0_u32, 2] {
            let menu = move_menu(&scope);
            menu.grab_focus();
            assert!(
                wait_until(|| RootExt::focus(&window)
                    .is_some_and(|focus| focus == menu || focus.is_ancestor(&menu))),
                "menu focused"
            );
            menu.activate_action("menu.pick", Some(&later.to_variant()))
                .expect("menu.pick activates");
            settle();
        }
        // The cycle is rebuilt: the shown layout is now last, so the menu offers only Move to
        // start and Move earlier, and the focus did not fall out of the gallery.
        assert_eq!(
            move_menu(&scope)
                .menu_model()
                .map_or(0, |model| model.n_items()),
            2,
            "layout reached the end"
        );
        focus_in_gallery(&window, &scope, "move later to the last card");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn layout_remove_that_leaves_one_layout_keeps_the_focus_in_the_cycle() {
    each_look(|style, look| {
        let (_app, window) = present(style, look.as_ref(), "remove", "layouts");
        let scope = page(&window, "layouts");
        for _ in 0..2 {
            let remove = detail_button(&scope, "ui-integration-confirm-remove");
            remove.grab_focus();
            assert!(wait_until(|| remove.has_focus()));
            remove.emit_clicked();
            settle();
        }
        let last = detail_button(&scope, "ui-integration-confirm-remove");
        assert!(!last.is_sensitive(), "a cycle keeps one layout");
        focus_in_gallery(&window, &scope, "remove down to one layout");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn layout_add_keeps_the_focus_in_the_cycle() {
    each_look(|style, look| {
        let (_app, window) = present(style, look.as_ref(), "add", "layouts");
        let scope = page(&window, "layouts");
        let add = add_button(&scope);
        add.grab_focus();
        assert!(wait_until(|| add.has_focus()), "add button focused");
        add.emit_clicked();
        settle();
        // The button opens the "Add to the cycle" sheet; the layout joins when a card is chosen.
        let card = wait_for_card().expect("the sheet lists catalog cards");
        support::press_card(&card);
        settle();
        assert_eq!(cycle_rows(&scope).len(), 4, "the layout joined the cycle");
        focus_in_gallery(&window, &scope, "add a layout");
        window.destroy();
    });
}
