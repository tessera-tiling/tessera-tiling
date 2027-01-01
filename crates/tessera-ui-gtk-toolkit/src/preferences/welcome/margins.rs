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
        // The line of all shortcuts is whole over the fixed part when the window opens.
        let all = words.text(tessera_i18n::ids::UI_WELCOME_ALL);
        let hint = find_where(&content, &|w| {
            w.downcast_ref::<gtk4::Label>()
                .is_some_and(|l| l.text().starts_with(all.as_str()))
        })
        .expect("the line of all shortcuts");
        assert!(!hint.is_ancestor(&scrolled), "the hint never scrolls");
        let line = bounds(&hint);
        assert!(
            line.y() >= 0.0 && line.y() + line.height() <= height,
            "{line:?}"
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
        // The sizes of Preferences: the title is 1.75 times the body text.
        let px = |widget: &gtk4::Widget| {
            let font = widget.pango_context().font_description().expect("a font");
            assert!(font.is_size_absolute(), "the style sheet sizes in pixels");
            f64::from(font.size()) / f64::from(gtk4::pango::SCALE)
        };
        let (large, body) = (px(&title), px(&content));
        assert!(
            (large / body - 1.75).abs() < 0.05,
            "title {large} over text {body}"
        );
        // A painted key cap face: the pixel inside its border differs from the card around it.
        let cap = keycap
            .compute_bounds(&window)
            .expect("key cap in the window");
        let at = painted(&window);
        let middle = cap.y() + cap.height() / 2.0;
        assert_ne!(
            at(cap.x() + 3.0, middle),
            at(cap.x() - 3.0, middle),
            "the key cap has a face of its own"
        );
        // One card around the shortcuts, not a card inside a card.
        let cards = std::iter::successors(keycap.parent(), |widget| widget.parent())
            .filter(|widget| {
                widget.css_classes().iter().any(|class| {
                    class.starts_with("tessera-card") || class == "card" || class == "boxed-list"
                })
            })
            .map(|widget| widget.css_classes())
            .collect::<Vec<_>>();
        assert_eq!(cards.len(), 1, "one card around the shortcuts: {cards:?}");
        assert!(title.is_visible());
        window.destroy();
    });
}

/// Paints the open window and reads one pixel of it at a place.
fn painted(window: &gtk4::Window) -> impl Fn(f32, f32) -> Vec<u8> {
    let picture = gtk4::WidgetPaintable::new(Some(window));
    let snapshot = gtk4::Snapshot::new();
    picture.snapshot(
        &snapshot,
        f64::from(window.width()),
        f64::from(window.height()),
    );
    let texture = window
        .renderer()
        .expect("a renderer")
        .render_texture(snapshot.to_node().expect("a painted window"), None);
    let stride = texture.width() as usize * 4;
    let mut pixels = vec![0_u8; stride * texture.height() as usize];
    texture.download(&mut pixels, stride);
    move |x, y| {
        let start = y as usize * stride + x as usize * 4;
        pixels[start..start + 4].to_vec()
    }
}

#[test]
#[ignore = "live session: needs GTK on a display"]
fn welcome_takes_the_measures_of_the_xfce_design() {
    gtk4::test_synced(|| {
        let app = test_application();
        let host = Rc::new(Host::new(&app));
        let look: Rc<dyn GtkLook> = Rc::new(PlainLook::xfce());
        let words = tessera_i18n::Localizer::with_locale("en");
        let mut model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), &words);
        model.drawn = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Xfce);
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let drawn = model.drawn;
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        assert!(host.show(&services, &look, true));
        let window = app.windows().pop().expect("Welcome opened");
        let content = window.child().expect("content");
        pump_until("Welcome laid out", || content.width() > 0);
        assert!(window.has_css_class(crate::preferences::style::XFCE_CLASS));

        let labelled = |text: &str| {
            find_where(&content, &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|l| l.text() == text)
            })
            .unwrap_or_else(|| panic!("no {text}"))
        };
        let px = |widget: &gtk4::Widget| {
            let font = widget.pango_context().font_description().expect("a font");
            f64::from(font.size()) / f64::from(gtk4::pango::SCALE)
        };
        let label = labelled("Cycle layout forward");
        let title = labelled("Welcome to Tessera");
        assert!((px(&label) - 13.33).abs() < 0.05, "row text {}", px(&label));
        assert!(
            (px(&title) / px(&label) - 1.75).abs() < 0.05,
            "title {} over text {}",
            px(&title),
            px(&label)
        );
        // Two rows stand one row apart: the least height of the core, or more when the key caps
        // or the text need it, and the line between two rows.
        let row = drawn
            .look_box(tessera_ui::toolkit::component::Look::ReadRow)
            .expect("a row to read has a box");
        let keycap = find_where(&content, &|w| w.has_css_class("keycap")).expect("a key cap");
        // The border of a key cap takes room too, so its box is measured and not its content.
        let outer = |widget: &gtk4::Widget| widget.compute_bounds(widget).expect("bounds").height();
        let needed = outer(&keycap).max(outer(&label)) + 2.0 * row.padding_block as f32;
        let wanted = needed.max(row.min_height.unwrap_or(0) as f32);
        let top = |widget: &gtk4::Widget| widget.compute_bounds(&content).expect("bounds").y();
        let pitch = top(&labelled("Focus next window")) - top(&label);
        assert!(
            (wanted..=wanted + 1.5).contains(&pitch),
            "rows repeat every {pitch}, not {wanted}: key cap {}, text {}",
            outer(&keycap),
            outer(&label)
        );
        // The corner of the card around the rows has the colour of its edge exactly when the core
        // declares a square corner.
        let card = find_where(&content, &|w| w.has_css_class("tessera-group-frame"))
            .expect("a card around the shortcuts")
            .compute_bounds(&window)
            .expect("the card in the window");
        let at = painted(&window);
        let corner = at(card.x(), card.y());
        let edge = at(card.x() + card.width() / 2.0, card.y());
        assert_eq!(
            corner == edge,
            drawn.card.radius == 0,
            "the core declares a corner of {}: corner {corner:?}, edge {edge:?}",
            drawn.card.radius
        );
        window.destroy();
    });
}
