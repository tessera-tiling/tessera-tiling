// SPDX-License-Identifier: GPL-3.0-or-later
//! WCAG 4.1.2: every control of the Debug page a keyboard can focus has a name a
//! screen reader can speak, in the GTK look and in the libadwaita look. The
//! read-only summary `TextView` shows no text a reader could take as its name, so
//! it must carry an explicit label.
//!
//! A widget is named as a reader composes it (`support::audit::reader_name`): by its explicit
//! `Label` property, by a `LabelledBy` relation, or by its content (the button's caption). A
//! row of a list is named by the labels it holds, the way GTK composes the name of a `row`.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y_debug_focusables_named`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::audit::reader_name;
use crate::support::{each_look, en_localizer, section_stack, settle, walk};

/// What a reader hears for `widget`: its name, else, for a row of a list or a wrapped child, the labels it holds.
fn heard(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> String {
    let name = reader_name(window.upcast_ref(), widget);
    if !name.trim().is_empty()
        || !(widget.is::<gtk4::ListBoxRow>() || widget.is::<gtk4::FlowBoxChild>())
    {
        return name;
    }
    let mut held = Vec::new();
    walk(widget, &mut |inner| {
        if let Some(label) = inner.downcast_ref::<gtk4::Label>()
            && !label.text().is_empty()
        {
            held.push(label.text().to_string());
        }
    });
    held.join(" ")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_focusable_control_of_the_debug_page_has_an_accessible_name() {
    each_look(|style, look| {
        let app = support::application(format!("app.tesseratiling.test.DebugNames.{style}"));
        let model = PreferencesModel::from_config(Settings::default(), &en_localizer());
        let window = present_preferences(&app, look.as_ref(), &model, Rc::new(|_| {}));
        window.present();
        settle();

        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = section_stack(&root);
        stack.set_visible_child_name(SectionId::About.id());
        settle();
        let page = stack
            .child_by_name(SectionId::About.id())
            .expect("the Debug page exists");
        let (mut focusable, mut unnamed) = (0, Vec::new());
        walk(&page, &mut |widget| {
            // A scrolled window and a list hand the focus to the child or row inside
            // them, which this walk checks; they are not names a reader speaks.
            let delegates = widget.is::<gtk4::ScrolledWindow>() || widget.is::<gtk4::ListBox>();
            if widget.is_focusable() && widget.is_visible() && !delegates {
                focusable += 1;
                let name = heard(&window, widget);
                if name.trim().is_empty() {
                    unnamed.push(format!(
                        "{} {}",
                        widget.type_().name(),
                        widget.widget_name()
                    ));
                }
            }
        });
        assert!(
            focusable >= 3,
            "{style}: the walk found {focusable} focusable widgets"
        );
        assert!(
            unnamed.is_empty(),
            "{style}: focusable controls without an accessible name: {unnamed:?}"
        );
        window.destroy();
    });
}
