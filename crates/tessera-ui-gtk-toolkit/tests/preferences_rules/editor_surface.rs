// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor of the XFCE look, which the window hosts over its own content: the editor
//! paints a surface of its own, so the Rules page under it does not show through its form, and its
//! title reads against that surface in dark.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

use crate::support::{self, settle};

/// The card of the open editor: the child of the sheet layer that holds the form.
fn editor_card(window: &gtk4::ApplicationWindow) -> gtk4::Widget {
    let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
    new.emit_clicked();
    support::settle_for(30, std::time::Duration::from_millis(10));
    let mut card = support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
        .filter(gtk4::Widget::is_mapped)
        .expect("the editor opens over the window");
    while let Some(parent) = card.parent() {
        if parent.widget_name() == SHEET_LAYER_NAME {
            return card;
        }
        card = parent;
    }
    panic!("the XFCE look hosts the editor in the sheet layer of the window");
}

/// The sRGBA bytes `widget` paints, row by row.
fn pixels(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> (usize, Vec<u8>) {
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(
        &snapshot,
        f64::from(widget.width()),
        f64::from(widget.height()),
    );
    let node = snapshot.to_node().expect("the editor paints");
    let texture = window
        .native()
        .and_then(|native| native.renderer())
        .expect("a renderer")
        .render_texture(&node, None);
    let stride = texture.width() as usize * 4;
    let mut bytes = vec![0u8; stride * texture.height() as usize];
    texture.download(&mut bytes, stride);
    (stride, bytes)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_rule_editor_paints_an_opaque_surface_its_title_reads_on() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.set_gtk_theme_name(Some("Greybird"));
        settings.set_gtk_application_prefer_dark_theme(true);
        let app = support::application("app.tesseratiling.test.preferences_rules.editor_surface");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let window = present_preferences_with_services(
            &app,
            &PlainLook::xfce(),
            &PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(()))),
        );
        window.present();
        support::section_stack(window.upcast_ref()).set_visible_child_name("rules");
        settle();

        let card = editor_card(&window);
        let (stride, bytes) = pixels(&window, &card);
        let clear = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] < 255)
            .count();
        assert_eq!(
            clear,
            0,
            "{clear} of {} pixels of the editor let the page show through",
            bytes.len() / 4
        );

        let title = card
            .first_child()
            .and_then(|child| child.downcast::<gtk4::Label>().ok())
            .expect("the title of the editor heads its card");
        // The top right corner of the card: the title is short and starts at the left.
        let at = stride - 2 * 4;
        let fill = [bytes[at + 2], bytes[at + 1], bytes[at]].map(f64::from);
        let ink = title.color();
        let ink = [ink.red(), ink.green(), ink.blue()].map(|c| f64::from(c) * 255.0);
        let ratio = tessera_ui::wcag::contrast_ratio(fill, ink);
        assert!(
            ratio >= 4.5,
            "the title {ink:?} on {fill:?} is {ratio:.2}:1"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_before_the_first_frame_allows_the_same_window_to_reopen_the_editor() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.hideBeforeFrame");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let window = present_preferences_with_services(
            &app,
            &PlainLook::xfce(),
            &PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(()))),
        );
        window.present();
        support::section_stack(window.upcast_ref()).set_visible_child_name("rules");
        settle();
        let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
        assert!(new.grab_focus());
        new.emit_clicked();
        let editor = || support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor");
        assert!(editor().is_some());
        window.set_visible(false);
        window.present();
        assert!(
            support::wait_until(
                || new.is_mapped() && !editor().is_some_and(|form| form.is_mapped())
            ),
            "the old editor is gone after the window returns"
        );
        new.emit_clicked();
        assert!(
            support::wait_until(|| editor().is_some_and(|form| form.is_mapped())),
            "New rule reopens a mapped editor in the same window"
        );
        window.destroy();
    });
}
