// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the parts of the open window stand, read from GTK after it laid them out.

use super::*;
use crate::peers::px;
use crate::preferences::{
    PlainLook,
    test_support::{pump_until, test_application},
    widgets::common::find_where,
};
use tessera_ui::{
    preferences::{PreferencesModel, Welcome},
    toolkit::{
        layout::TranslationTable,
        names::{Spacing, Text},
    },
};
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: needs GTK on a display"]
fn welcome_keeps_a_margin_around_its_text_and_its_buttons() {
    gtk4::test_synced(|| {
        let app = test_application();
        let host = Rc::new(Host::new(&app));
        let look: Rc<dyn GtkLook> = Rc::new(PlainLook);
        let mut model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        assert!(host.show(&services, &look, true));
        let window = app.windows().pop().expect("Welcome opened");
        let content = window.child().expect("content");
        pump_until("Welcome laid out", || content.width() > 0);

        let words = tessera_i18n::Localizer::with_locale("en");
        let intro = words.text(tessera_i18n::ids::UI_WELCOME_INTRO);
        let button = |id| {
            let label = words.text(id);
            find_where(&content, &|w| {
                w.downcast_ref::<gtk4::Button>()
                    .is_some_and(|b| b.label().as_deref() == Some(label.as_str()))
            })
            .expect("a button of the footer")
        };
        let bounds = |widget: &gtk4::Widget| widget.compute_bounds(&content).expect("bounds");
        let text = find_where(&content, &|w| {
            w.downcast_ref::<gtk4::Label>()
                .is_some_and(|l| l.text() == intro)
        })
        .expect("the first text");
        let later = bounds(&button(tessera_i18n::ids::UI_WELCOME_LATER));
        let main = bounds(&button(tessera_i18n::ids::UI_WELCOME_ARRANGE));
        // The content scrolls with its margin; the buttons stay.
        let scrolled = text
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the content scrolls");
        let viewport = scrolled.child().and_downcast::<gtk4::Viewport>();
        let first = viewport
            .and_then(|port| port.child())
            .and_then(|page| page.first_child())
            .expect("the first part of the content");
        let (width, height) = (content.width() as f32, content.height() as f32);
        let margin = px(GnomeHig.spacing(Spacing::Page)) as f32;
        let gap = px(GnomeHig.spacing(Spacing::Related)) as f32;

        let footer = button(tessera_i18n::ids::UI_WELCOME_LATER)
            .parent()
            .unwrap();
        // The line of the buttons, which centers them in its height.
        let footer = bounds(&footer);
        assert_eq!(
            [
                ("start of the content", bounds(&first).x()),
                ("top of the content", bounds(&first).y()),
                ("end of the buttons", width - main.x() - main.width()),
                ("under the buttons", height - footer.y() - footer.height()),
                ("between the buttons", main.x() - later.x() - later.width()),
            ],
            [
                ("start of the content", margin),
                ("top of the content", margin),
                ("end of the buttons", margin),
                ("under the buttons", margin),
                ("between the buttons", gap),
            ]
        );
        assert!(
            bounds(scrolled.upcast_ref()).x() == 0.0 && bounds(scrolled.upcast_ref()).y() == 0.0
        );
        assert!(!button(tessera_i18n::ids::UI_WELCOME_LATER).is_ancestor(&scrolled));
        let login = find_where(&content, &|w| w.is::<gtk4::CheckButton>()).expect("login choice");
        let choice = bounds(&login);
        assert!(!login.is_ancestor(&scrolled));
        assert!(
            choice.y() >= 0.0 && choice.y() + choice.height() <= height,
            "{choice:?}"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: needs GTK on a display"]
fn welcome_uses_the_preferences_text_and_keycap_styles() {
    gtk4::test_synced(|| {
        let app = test_application();
        let host = Rc::new(Host::new(&app));
        let look: Rc<dyn GtkLook> = Rc::new(PlainLook);
        let mut model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        assert!(host.show(&services, &look, true));
        let window = app.windows().pop().expect("Welcome opened");
        let content = window.child().expect("content");

        assert!(
            window.has_css_class(crate::preferences::style::WINDOW_CLASS),
            "Welcome must use the same stylesheet scope as Preferences"
        );
        let title = find_where(&content, &|widget| {
            widget.has_css_class(GnomeHig.text_size_class(Text::Title))
        })
        .expect("the welcome title uses the Preferences text size");
        let keycap = find_where(&content, &|widget| widget.has_css_class("keycap"))
            .expect("the shortcuts use GTK key caps");
        assert_eq!(keycap.margin_top(), 0);
        pump_until("Welcome laid out", || keycap.height() > 0);
        // The cap of the prototype is 21 pixels high; without the Preferences style it was 30.
        assert!(keycap.height() <= 22, "{}", keycap.height());
        assert!(title.is_visible());
        window.destroy();
    });
}
