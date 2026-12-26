// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The bar of `look` in English, over one section label.
fn bar_title(
    app: &gtk4::Application,
    look: &dyn GtkLook,
    section: &str,
    localizer: &Rc<Localizer>,
) -> (
    String,
    Option<gtk4::pango::EllipsizeMode>,
    Option<String>,
    Option<String>,
) {
    let label = |text: &str| gtk4::Label::new(Some(text)).upcast::<gtk4::Widget>();
    let window = look
        .chrome()
        .build(
            app,
            ChromeParts {
                title: localizer.text("ui-preferences-title"),
                localizer: Rc::clone(localizer),
                size: (1200, 800),
                modal: false,
                forward: false,
                navigation: label("navigation"),
                search: label("search"),
                section_header: label("header"),
                section_title: gtk4::Label::new(Some(section)),
                body: gtk4::Stack::new().upcast(),
                tiling: None,
                report_width: Rc::new(|width| WindowSpec::PREFERENCES.is_compact(width)),
                drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            },
        )
        .window;
    let window_title = window.title().map(|title| title.to_string());
    let titlebar = window.titlebar().and_downcast::<gtk4::HeaderBar>();
    let decoration_layout = titlebar
        .as_ref()
        .map(|bar| bar.property::<String>("decoration-layout"));
    let bar_label = titlebar
        .as_ref()
        .and_then(|bar| bar.title_widget())
        .and_downcast::<gtk4::Label>();
    let heading = bar_label.as_ref().expect("title");
    assert_eq!(heading.accessible_role(), gtk4::AccessibleRole::Heading);
    assert!(gtk4::test_accessible_has_property(
        heading,
        gtk4::AccessibleProperty::Level
    ));
    let named = match &bar_label {
        Some(label) => (
            label.text().to_string(),
            Some(label.ellipsize()),
            decoration_layout,
            window_title,
        ),
        None => (
            window_title.clone().unwrap_or_default(),
            None,
            decoration_layout,
            window_title,
        ),
    };
    window.destroy();
    named
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_bar_titles_the_page_and_the_application_whole() {
    use crate::preferences::test_support::display_available;
    if !display_available("the_xfce_bar_titles_the_page_and_the_application_whole") {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::builder()
            .application_id("app.tessera.test.barTitle")
            .build();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("page", "Appearance");
        let expected = localizer.text_with("ui-preferences-window-title", &args);
        let (title, ellipsize, decoration_layout, window_title) =
            bar_title(&app, &PlainLook::xfce(), "Appearance", &localizer);
        assert_eq!(
            title, expected,
            "the XFCE client title bar names the page and the application"
        );
        assert_eq!(
            ellipsize,
            Some(gtk4::pango::EllipsizeMode::End),
            "the XFCE page title is ellipsized"
        );
        assert_eq!(
            decoration_layout.as_deref(),
            Some(":close"),
            "the XFCE client title bar offers no maximize control"
        );
        assert_eq!(
            window_title.as_deref(),
            Some(expected.as_str()),
            "the window title keeps the page and application"
        );
        let (title, _, _, _) = bar_title(&app, &PlainLook, "Appearance", &localizer);
        assert_eq!(title, "Appearance", "the GNOME bar names the page alone");
    });
}

#[test]
fn a_height_cut_by_the_work_area_comes_back_when_the_area_grows() {
    let mut held = Held::at_width(1120);
    assert_eq!(held.follow_height(780, 0, 1000), 780);
    assert_eq!(held.follow_height(700, 0, 700), 700, "GTK cut the default");
    assert_eq!(held.follow_height(700, 0, 740), 740, "part of the way");
    assert_eq!(held.follow_height(740, 0, 1000), 780, "the asked height");
}

#[test]
fn a_height_the_reader_chose_is_the_new_ask() {
    let mut held = Held::at_width(1120);
    held.follow_height(780, 0, 700);
    held.follow_height(700, 0, 700);
    assert_eq!(held.follow_height(600, 0, 700), 600, "dragged while cut");
    assert_eq!(held.follow_height(600, 0, 1000), 600);
}

#[test]
fn the_height_carries_the_chrome_that_settles_later() {
    let mut held = Held::at_width(1120);
    assert_eq!(held.follow_height(780, 0, i32::MAX), 780);
    assert_eq!(held.follow_height(780, 20, 1000), 800);
    assert_eq!(held.follow_height(700, 20, 700), 700, "GTK cut the default");
    assert_eq!(held.follow_height(700, 20, 1000), 800);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_narrower_monitor_does_not_erase_the_asked_width() {
    use crate::preferences::test_support::display_available;
    if !display_available("a_narrower_monitor_does_not_erase_the_asked_width") {
        return;
    }
    gtk4::test_synced(|| {
        if gtk4::init().is_err() {
            return;
        }
        let app = gtk4::Application::builder()
            .application_id("app.tessera.test.holdWidth")
            .build();
        let window = gtk4::ApplicationWindow::new(&app);
        window.set_child(Some(&gtk4::Label::new(Some("content"))));
        window.present();
        let held = Cell::new(Held::at_width(100_000));
        apply_held_width(&window, &held);
        assert_eq!(
            held.get().width,
            100_000,
            "a monitor narrower than the asked width must not erase the ask"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn plain_look_provides_page_and_chrome() {
    use crate::preferences::test_support::display_available;
    if !display_available("plain_look_provides_page_and_chrome") {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let look = PlainLook;
        let _page = look.page();
        let _chrome = look.chrome();
    });
}
