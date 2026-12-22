// SPDX-License-Identifier: GPL-3.0-or-later
//! Proves that opening preferences under GTK `System` and `Adwaita` looks (and its fallback),
//! applying a valid edit, and rejecting an invalid edit preserves the valid edit and surfaces
//! identical model state and localized rejection errors across both looks. The widget test at the
//! end opens the real preferences window in each look and does the same with the pointer and the
//! keyboard of a private X server.

#![allow(unused_imports)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use crate::common;
use common::fixture;
use tessera_app::message_ids;
use tessera_app::wiring::{preferences_model, preferences_on_change};
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::{
    Margins, NotificationError, NotificationStrategy, Notifier, PreferencesChange, PreferencesModel,
};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

use crate::support;

use gtk4::prelude::*;

#[derive(Default)]
struct TestNotificationSink(RefCell<Vec<String>>);

impl NotificationStrategy for TestNotificationSink {
    fn try_deliver(&self, _: &str, content: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push(content.text.clone());
        Ok(())
    }
}

fn make_notifier() -> (Rc<RefCell<Notifier>>, Rc<TestNotificationSink>) {
    let sink = Rc::new(TestNotificationSink::default());
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::clone(&sink) as Rc<dyn NotificationStrategy>,
        Rc::clone(&sink) as Rc<dyn NotificationStrategy>,
    );
    (Rc::new(RefCell::new(notifier)), sink)
}

/// What the reader and the configuration file show after one run of the pointer-and-keyboard
/// script in one look.
#[derive(Debug, PartialEq)]
struct Outcome {
    /// The file after the click on the margins switch.
    after_edit: String,
    /// The draft the entry keeps after the invalid value was typed.
    draft: String,
    /// The file after that invalid value.
    after_rejection: String,
}

fn named(root: &gtk4::Widget, name: &str) -> gtk4::Widget {
    support::find_widget(root, &|widget| widget.widget_name() == name)
        .unwrap_or_else(|| panic!("the window has the control {name}"))
}

/// Scrolls the scrolled windows above `widget` until `widget` sits in their views, as a user
/// turns the mouse wheel to a control below the fold.
///
/// A scrolled window that shows its whole page leaves the scrolling to the one above it (the
/// libadwaita look nests one in another). A page that is still growing to its full height clamps
/// a first scroll, so the scroll is repeated, with the loop turning in between, until the control
/// is in view.
fn scroll_into_view(widget: &gtk4::Widget) {
    let scrollers: Vec<gtk4::ScrolledWindow> =
        std::iter::successors(widget.parent(), |ancestor| ancestor.parent())
            .filter_map(|ancestor| ancestor.downcast::<gtk4::ScrolledWindow>().ok())
            .collect();
    assert!(
        !scrollers.is_empty(),
        "the control sits in a scrolled window"
    );
    support::settle_until("the control to scroll into view", || {
        let mut in_view = true;
        for scrolled in &scrollers {
            let adjustment = scrolled.vadjustment();
            if adjustment.upper() <= adjustment.page_size() {
                continue;
            }
            let Some(bounds) = widget.compute_bounds(scrolled) else {
                return false;
            };
            let centre = f64::from(bounds.y() + bounds.height() / 2.0);
            let offset = centre - adjustment.page_size() / 2.0;
            if offset.abs() >= adjustment.page_size() / 2.0 - 1.0 {
                adjustment.set_value(adjustment.value() + offset);
                in_view = false;
            }
        }
        in_view
    });
    support::settle();
}

/// Whether a label under `root` is on screen with exactly `message`.
fn shows(root: &gtk4::Widget, message: &str) -> bool {
    support::find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.is_mapped() && label.text() == message)
    })
    .is_some()
}

/// Opens the preferences window of `look` over a session on disk, edits with the pointer and
/// rejects with the keyboard, in `locale`.
///
/// The window is widened first: below 1000 px the sections stack above the page, which is then
/// left a few pixels of height, and the controls sit below the fold out of the pointer's reach.
fn drive(style: &str, look: Rc<dyn GtkLook>, locale: &'static str) -> Outcome {
    // The window speaks its model's language, which is the session's: the session is built in
    // `locale`, as a running one is after a language switch.
    let shared = Arc::new(common::Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is the documented shape.
    let factory: &'static common::Factory =
        Box::leak(Box::new(common::Factory(Arc::clone(&shared))));
    let fx = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        "layouts:\n  - tall\n  - wide\n",
        None,
        shared,
        factory,
        locale,
    );
    let config_path = fx.config.clone();
    let read_config = || std::fs::read_to_string(&config_path).unwrap_or_default();
    let session = Rc::new(RefCell::new(fx.session));
    let (notifier, _sink) = make_notifier();
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        notifier,
        Rc::new(Cell::new(locale)),
        tessera_i18n::LocaleEnv::new(Some(locale), &[]),
    );
    let app = gtk4::Application::builder()
        .application_id(format!(
            "app.tesseratiling.test.DualLookClicks.{style}.{}",
            locale.replace('-', "_")
        ))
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
    window.set_default_size(1280, 900);
    support::settle_until("the window to take the wide layout", || {
        window.width() >= 1200
    });
    let root = window.clone().upcast::<gtk4::Widget>();
    // Preferences opens on Application; navigate to Appearance before clicking its switch.
    // The sidebar lists only the sections the model offers: the row is found by its section.
    let general = support::sidebar_rows(&support::sidebar(&root))
        .into_iter()
        .find(|row| row.widget_name() == "spacing")
        .expect("the Appearance section is in the navigation");
    support::click_widget(&window, &general);
    let stack = support::section_stack(&root);
    support::settle_until("the Appearance section to open", || {
        stack.visible_child_name().as_deref() == Some("spacing")
    });

    // A valid edit: the margins switch, clicked.
    support::click_widget(&window, &named(&root, ControlId::OuterMargins.id()));
    support::settle_until("the click to reach the configuration file", || {
        read_config().contains("window-margins: true")
    });
    let after_edit = read_config();

    // An invalid one: the Layouts section opened by its sidebar button, then a value that is not a
    // number typed into the resize interval.
    // The sidebar lists only the sections the model offers: the row is found by its section.
    let layouts = support::sidebar_rows(&support::sidebar(&root))
        .into_iter()
        .find(|row| row.widget_name() == "layouts")
        .expect("the Layouts section is in the navigation");
    support::click_widget(&window, &layouts);
    support::settle_until("the Layouts section to open", || {
        stack.visible_child_name().as_deref() == Some("layouts")
    });
    // When a closed fold holds the resize interval, the pointer opens it by its title first, as a
    // reader does, then reaches the entry.
    let entry = named(&root, "layouts.resize-interval");
    support::settle();
    if !entry.is_mapped() {
        let title = std::iter::successors(entry.parent(), |widget| widget.parent())
            .find_map(|ancestor| {
                support::find_widget(&ancestor, &|widget| widget.is::<gtk4::ToggleButton>())
            })
            .expect("a fold with a title button holds the hidden resize interval");
        scroll_into_view(&title);
        support::click_widget(&window, &title);
    }
    support::settle_until("the resize interval to show", || entry.is_mapped());
    scroll_into_view(&entry);
    // The centre of the narrow box of the GTK look is a step button: click the text.
    let text = support::find_widget(&entry, &|widget| widget.is::<gtk4::Text>())
        .expect("the resize interval has a text to type into");
    support::click_widget(&window, &text);
    // The reader types the value and confirms it: the core judges it then.
    support::press_keys(&window, &["ctrl+a", "x", "Return"]);
    let rejection = Localizer::with_locale(locale).text("error-ui-window-resize-interval");
    support::settle_until("the rejection to show under the entry", || {
        shows(&root, &rejection)
    });
    let draft = entry
        .downcast_ref::<gtk4::Editable>()
        .expect("the resize interval is an editable")
        .text()
        .to_string();
    let after_rejection = read_config();

    window.destroy();
    support::settle();
    Outcome {
        after_edit,
        draft,
        after_rejection,
    }
}

#[test]
#[ignore = "needs the all profile: a display, a window manager, xdotool and libadwaita"]
fn real_clicks_edit_and_reject_alike_in_the_gtk_and_adwaita_looks() {
    if !support::libadwaita_or_unrun(
        "real_clicks_edit_and_reject_alike_in_the_gtk_and_adwaita_looks",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let adwaita = support::adwaita_look();
        for locale in ["en", "pt-BR"] {
            let gtk = drive("gtk", Rc::new(PlainLook), locale);
            let adw = drive("adwaita", Rc::clone(&adwaita), locale);
            assert_eq!(gtk, adw, "the two looks end alike ({locale})");
            assert!(
                gtk.after_edit.contains("window-margins: true"),
                "the click wrote the edit ({locale}): {}",
                gtk.after_edit
            );
            assert_eq!(gtk.draft, "x", "the entry keeps the draft ({locale})");
            assert!(
                gtk.after_rejection.contains("window-margins: true"),
                "the valid edit survives the rejected one ({locale}): {}",
                gtk.after_rejection
            );
        }
    });
}

/// The path no file has: the dynamic loader refuses it.
const MISSING_LIBRARY: &str = "/nonexistent/libadwaita-1.so.0";

/// With the libadwaita library absent, the loader is asked for a path no file has, refuses
/// it with that path, and the registry hands over to GTK with the refusal as the reason.
/// No clicks and no xdotool: this checks the loader refusal and the registry choice only.
///
/// The session names the missing path through an injected loader, so no process state changes.
#[test]
#[ignore = "needs the all profile: a display for GTK"]
fn libadwaita_absent_falls_back_to_gtk_with_the_refusal_reason() {
    use tessera_ui::provider::{
        Platform, UiProviderId, UiRegistry, UiSessionFacts, UiUnavailableReason,
    };
    use tessera_ui_adwaita::AdwProvider;
    use tessera_ui_adwaita::platform::loader::{
        AdwLibrary, LibraryLoader, LoadError, ProcessTrust, SystemLoader,
    };
    use tessera_ui_adwaita::platform::probe_with;
    use tessera_ui_adwaita::platform::requirements::ADW_CONTRACT;
    use tessera_ui_linux_test_support::adwaita::suite_trust;

    struct SessionNamesMissing;
    impl LibraryLoader for SessionNamesMissing {
        fn load(
            &self,
            _default: &str,
            trust: &ProcessTrust<'_>,
        ) -> Result<Box<dyn AdwLibrary>, LoadError> {
            SystemLoader.load(MISSING_LIBRARY, trust)
        }
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");

        // The provider refuses the library with its path, and the registry serves with GTK.
        let tessera_ui::provider::UiProbe::Unavailable { reason } = probe_with(
            &SessionNamesMissing,
            "default",
            &suite_trust(),
            &ADW_CONTRACT,
        ) else {
            panic!("a library that is not there cannot load");
        };
        assert!(
            matches!(
                &reason,
                UiUnavailableReason::Provider { args, .. } if args.contains(&("path", MISSING_LIBRARY.to_owned()))
            ),
            "the refusal names the missing path: {reason:?}"
        );
        static ADWAITA: AdwProvider = AdwProvider::with_loader(&SessionNamesMissing);
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("GNOME"))
            .with_session_type(Some("x11"))
            .with_display(Some(":76"));
        let registry = UiRegistry::new()
            .register(&tessera_ui_gtk::GtkProvider)
            .register(&ADWAITA);
        let chosen = registry.preview(&facts).expect("gtk serves");
        assert_eq!(chosen.id, UiProviderId::GTK, "the look falls back to GTK");
        let fallback = chosen.fallback.expect("libadwaita was passed over");
        assert_eq!(fallback.reasons.len(), 1, "{:?}", fallback.reasons);
        assert_eq!(fallback.reasons[0].0, UiProviderId::ADWAITA);
    });
}
