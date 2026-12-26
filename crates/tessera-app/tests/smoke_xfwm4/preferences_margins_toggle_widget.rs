// SPDX-License-Identifier: GPL-3.0-or-later
//! The first GUI write of the "Window margins" switch reaches the file.
//!
//! `preferences_flow` proves the model path (`SetWindowMargins` through
//! `apply_change`). This clicks the real GTK switch of the preferences window
//! with the pointer (xdotool), wired to the controller's callback over a
//! session, and reads the YAML the click left on disk. The toolkit needs a
//! display, a window manager and xdotool:
//! the `all` live session runs `cargo test -p tessera-app --test preferences_margins_toggle_widget -- --ignored`.
// linux-only: needs gtk4 and zbus, Linux-only dependencies

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gtk4::prelude::*;
use tessera_app::wiring::{preferences_model, preferences_on_change};
use tessera_settings::NotificationStyle;
use tessera_ui::notification::{NotificationStrategy, Notifier};
use tessera_ui::preferences::edit::ControlId;
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

#[allow(unused_imports)]
use crate::common;

use crate::support;

use crate::gtk_loop::settle_until;
use common::Silent;

/// Opens the preferences window over `config_text` and flips the margins
/// switch once, then twice, returning the file text after each flip.
fn flip_margins_switch(config_text: &str) -> (bool, [String; 2]) {
    gtk4::init().expect("GTK display is available");

    let fx = common::fixture(config_text);
    let config_path = fx.config.clone();
    let session = Rc::new(RefCell::new(fx.session));
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(Silent) as Rc<dyn NotificationStrategy>,
        Rc::new(Silent) as Rc<dyn NotificationStrategy>,
    );
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        Rc::new(RefCell::new(notifier)),
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::default(),
    );

    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let app = gtk4::Application::builder()
        .application_id(format!(
            "app.tesseratiling.test.MarginsToggleWidget{}",
            CALLS.fetch_add(1, Ordering::Relaxed)
        ))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");

    let snapshot: Rc<dyn Fn() -> tessera_ui::PreferencesModel> = {
        let session = Rc::clone(&session);
        Rc::new(move || preferences_model(&session.borrow()))
    };
    configure_application_with_look(
        &app,
        Rc::new(PlainLook),
        snapshot(),
        PreferencesServices::new(Rc::clone(&snapshot), Rc::new(on_change)),
    );
    app.activate_action("preferences", None);
    settle_until("the window to open", || app.windows().len() == 1);
    let window = app.windows()[0].clone();
    window.present();
    // Below 1000 px the sections stack above the page, which is then left 46 px of height: the
    // switch would sit below the fold and no pointer could reach it.
    window.set_default_size(1280, 900);

    settle_until("the window to take the wide layout", || {
        window.width() >= 1200
    });

    // Preferences opens on Application; navigate to General before clicking its switch.
    let root = window.clone().upcast::<gtk4::Widget>();
    // The sidebar lists only the sections the model offers: the row is found by its section.
    let general = support::sidebar_rows(&support::sidebar(&root))
        .into_iter()
        .find(|row| row.widget_name() == "spacing")
        .expect("the General section is in the navigation");
    support::click_widget(&window, &general);
    let stack = support::section_stack(&root);
    settle_until("the General section to open", || {
        stack.visible_child_name().as_deref() == Some("spacing")
    });

    // The page is built when its section opens, so the switch exists only now.
    let switch: gtk4::Switch = support::find_widget(window.upcast_ref(), &|w| {
        w.widget_name() == ControlId::OuterMargins.id()
    })
    .expect("the general section has the margins switch")
    .downcast()
    .expect("the margins control is a switch");
    let start = switch.is_active();
    assert_eq!(start, session.borrow().config().window_margins);

    let mut texts = Vec::new();
    for _ in 0..2 {
        let before = std::fs::read_to_string(&config_path).unwrap_or_default();
        support::click_widget(&window, &switch);
        settle_until("the click to reach the configuration file", || {
            std::fs::read_to_string(&config_path).unwrap_or_default() != before
        });
        texts.push(std::fs::read_to_string(&config_path).unwrap_or_default());
    }
    window.destroy();
    (start, texts.try_into().expect("two flips"))
}

#[test]
#[ignore = "needs the all profile: a display, a window manager and xdotool"]
fn the_first_gui_toggle_of_window_margins_is_written_to_the_file() {
    gtk4::test_synced(|| {
        let (start, [first, second]) = flip_margins_switch("layouts: [tall]\n");
        assert!(!start);
        assert!(first.contains("window-margins: true"), "{first}");
        assert!(second.contains("window-margins: false"), "{second}");

        let (start, [first, second]) =
            flip_margins_switch("layouts: [tall]\nwindow-margins: true\nwindow-margin-size: 8\n");
        assert!(start);
        assert!(first.contains("window-margins: false"), "{first}");
        assert!(first.contains("window-margin-size: 8"), "{first}");
        assert!(second.contains("window-margins: true"), "{second}");

        let (start, [first, second]) = flip_margins_switch("");
        assert!(!start);
        assert!(
            first.contains("window-margins: true"),
            "empty config: {first}"
        );
        assert!(
            second.contains("window-margins: false"),
            "empty config: {second}"
        );
    });
}
