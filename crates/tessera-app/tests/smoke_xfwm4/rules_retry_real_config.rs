// SPDX-License-Identifier: GPL-3.0-or-later
//! Against the real configuration file: the Rules page of the real preferences window, in
//! both looks, saves a rule while the configuration cannot be written (a non-empty directory
//! stands where the file is, so the rename fails even for root, which ignores folder modes),
//! keeps what was typed, and after the file is back the window's Retry writes the file with the rule exactly once and leaves the
//! form empty. the `all` live session runs `cargo test -p tessera-app --test
//! rules_retry_real_config -- --ignored`.

// linux-only: needs gtk4 and zbus, Linux-only dependencies

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::common;
use common::{Silent, fixture};
use tessera_app::wiring::{preferences_model, preferences_on_change};
use tessera_settings::NotificationStyle;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::{NotificationStrategy, Notifier, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

use crate::support;

use gtk4::prelude::*;

const APP: &str = "Thunderbird";

/// A widget of the preferences window, whose sheets (the rule editor) are layers inside it.
fn find(name: &str) -> Option<gtk4::Widget> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .find_map(|window| support::find_widget(&window, &|widget| widget.widget_name() == name))
}

fn named(name: &str) -> gtk4::Widget {
    find(name).unwrap_or_else(|| panic!("no control named {name}"))
}

/// The check button that floats the rule: the editor names no widget for it, so it is found by
/// the label the core gives it.
fn exception_check() -> gtk4::CheckButton {
    let label = tessera_i18n::Localizer::with_locale("en").text("ui-rules-effect-float");
    gtk4::Window::list_toplevels()
        .into_iter()
        .find_map(|window| {
            support::find_widget(&window, &|widget| {
                widget
                    .downcast_ref::<gtk4::CheckButton>()
                    .is_some_and(|check| check.label().as_deref() == Some(label.as_str()))
            })
        })
        .and_downcast::<gtk4::CheckButton>()
        .expect("the editor has the check that floats the rule")
}

/// Takes the file away for a non-empty directory of its name (the final rename then fails, as
/// root too) or puts the file back.
fn set_writable(config: &std::path::Path, writable: bool) {
    let aside = config.with_extension("aside");
    if writable {
        std::fs::remove_dir_all(config).expect("remove the blocking directory");
        std::fs::rename(&aside, config).expect("restore the file");
    } else {
        std::fs::rename(config, &aside).expect("move the file aside");
        std::fs::create_dir(config).expect("block the path");
        std::fs::write(config.join("keep"), b"x").expect("fill the blocking directory");
    }
}

/// Drives one look; returns the configuration file after the retry.
fn drive(style: &str, look: Rc<dyn GtkLook>) -> String {
    let fx = fixture("layouts:\n  - tall\n  - wide\n");
    let config_path = fx.config.clone();
    let read_config = || std::fs::read_to_string(&config_path).unwrap_or_default();
    let session = Rc::new(RefCell::new(fx.session));
    let notifier = Rc::new(RefCell::new(Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(Silent) as Rc<dyn NotificationStrategy>,
        Rc::new(Silent) as Rc<dyn NotificationStrategy>,
    )));
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        notifier,
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::new(Some("en"), &[]),
    );

    let app = gtk4::Application::builder()
        .application_id(format!("app.tesseratiling.test.RulesRetryReal.{style}"))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    let snapshot: Rc<dyn Fn() -> PreferencesModel> = {
        let session = Rc::clone(&session);
        Rc::new(move || preferences_model(&session.borrow()))
    };
    configure_application_with_look(
        &app,
        look,
        snapshot(),
        PreferencesServices::new(Rc::clone(&snapshot), Rc::new(on_change)),
    );
    app.activate_action("preferences", None);
    support::settle_until("the preferences window", || app.windows().len() == 1);
    let window = app.windows()[0].clone();
    window.present();
    let spec = WindowSpec::PREFERENCES;
    window.set_default_size(spec.width() as i32, spec.height() as i32);
    support::settle_until("the window to take the wide layout", || {
        !spec.is_compact(window.width() as u32)
    });
    let root = window.clone().upcast::<gtk4::Widget>();

    // The Rules section, by its sidebar button; then the editor, by the page's "new rule" button.
    // The sidebar lists only the sections the model offers: the row is found by its section.
    let rules = support::sidebar_rows(&support::sidebar(&root))
        .into_iter()
        .find(|row| row.widget_name() == "rules")
        .expect("the Rules section is in the navigation");
    support::click_widget(&window, &rules);
    let new = support::rules_node(&["new"]);
    support::settle_until("the Rules section to open", || find(&new).is_some());
    named(&new)
        .downcast::<gtk4::Button>()
        .expect("the New rule node is a button")
        .emit_clicked();
    // The dialog of a look is on the window before it shows its form, and a reader types only into
    // a field on the screen.
    support::settle_until("the rule editor to open", || {
        find("rules.editor.app").is_some_and(|field| field.is_mapped())
    });

    // The file becomes unwritable, then the rule is typed and saved.
    set_writable(&config_path, false);
    let entry = named("rules.editor.app")
        .downcast::<gtk4::Editable>()
        .expect("the application field is editable");
    entry.set_text(APP);
    // A new rule opens as the exception (floating); the retry must write that effect.
    assert!(
        exception_check().is_active(),
        "{style}: a new rule opens as an exception"
    );
    named("rules.editor.save")
        .downcast::<gtk4::Button>()
        .expect("rules.editor.save is a button")
        .emit_clicked();
    support::settle();
    assert_eq!(
        entry.text(),
        APP,
        "{style}: the failed write keeps what was typed"
    );
    assert!(
        !read_config().contains(APP),
        "{style}: the unwritable path kept the rule out of the file: {}",
        read_config()
    );

    // The file is back; the window's Retry writes the same edit.
    set_writable(&config_path, true);
    support::press_retry(&root);
    support::settle_until("the retry to write the file", || {
        read_config().contains(APP)
    });
    let after_retry = read_config();
    // A dialog look closes with an animation: the editor is gone once its field unmaps.
    support::settle_until("the editor to close once the retry saved the rule", || {
        !entry.is_mapped()
    });
    // A reader who opens the editor again finds an empty form.
    named(&new)
        .downcast::<gtk4::Button>()
        .expect("the New rule node is a button")
        .emit_clicked();
    // The closed editor may outlive its close unmapped: the reopened form is the mapped one.
    let shown_field = || {
        gtk4::Window::list_toplevels()
            .into_iter()
            .find_map(|window| {
                support::find_widget(&window, &|widget| {
                    widget.widget_name() == "rules.editor.app" && widget.is_mapped()
                })
            })
    };
    support::settle_until("the rule editor to open again", || shown_field().is_some());
    let reopened = shown_field()
        .expect("the reopened editor has its application field")
        .downcast::<gtk4::Editable>()
        .expect("the application field is editable");
    assert_eq!(
        reopened.text(),
        "",
        "{style}: the form is empty once the retry saved the rule"
    );
    window.destroy();
    after_retry
}

#[test]
#[ignore = "needs the all profile: a display, a window manager, xdotool and libadwaita"]
fn a_real_write_failure_then_retry_saves_the_rule_once_in_both_looks() {
    if !support::libadwaita_or_unrun(
        "a_real_write_failure_then_retry_saves_the_rule_once_in_both_looks",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let adwaita = support::adwaita_look();
        for (style, look) in [
            ("gtk", Rc::new(PlainLook) as Rc<dyn GtkLook>),
            ("adw", adwaita),
        ] {
            let file = drive(style, look);
            assert_eq!(
                file.matches(APP).count(),
                1,
                "{style}: the file has the rule once after the retry:\n{file}"
            );
        }
    })
}
