// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Destroying the preferences window releases every widget of every tab page,
//! and the window takes its listeners off the process-wide settings. The
//! language change rebuilds the window, so a page kept alive by a handler
//! cycle, or by a main-context timer, leaks its whole tree on every rebuild.
//!
//! The pages are tracked widget by widget, not only the stack: a page that a
//! handler keeps alive keeps its children, while the window and the stack are
//! already gone (`preferences_navigation_release`).
//!
//! The widget tests need a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test preferences_tab_pages_release`.

#[path = "../support/tab_pages_release.rs"]
mod support;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib::translate::IntoGlib;
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::style::scheme::install;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::{en_localizer, looks, section_stack, settle, wait_until_within, walk};

/// The theme properties of the process-wide settings the window listens to: the navigation
/// list and the live layout preview. GTK listens to the animation and color-scheme
/// properties itself, so those say nothing about the window.
const THEME_PROPERTIES: [&str; 2] = ["gtk-theme-name", "gtk-application-prefer-dark-theme"];

/// How many handlers listen to a change of a theme property of the process-wide settings, by its
/// name or by a `notify` without a property.
///
/// libadwaita's `AdwStyleManager` of the display listens to the dark preference for as long as
/// the process lives, so the adwaita look is judged by the theme name alone.
fn theme_listeners(style: &str) -> usize {
    THEME_PROPERTIES
        .into_iter()
        .filter(|property| style != "adwaita" || *property == "gtk-theme-name")
        .map(|property| handlers(gtk4::glib::Quark::from_str(property).into_glib()))
        .sum::<usize>()
        + handlers(0)
}

/// The handlers of `notify` on the settings that carry exactly this detail. GObject only finds
/// the first match, so each one found is blocked until all are counted.
fn handlers(detail: gtk4::glib::ffi::GQuark) -> usize {
    use gtk4::glib::gobject_ffi;

    let settings = gtk4::Settings::default().expect("GTK settings are available");
    let notify = gtk4::glib::subclass::SignalId::lookup("notify", gtk4::Settings::static_type())
        .expect("GObject declares notify");
    let object = settings.as_ptr().cast::<gobject_ffi::GObject>();
    let mut found = Vec::new();
    loop {
        // SAFETY: `settings` keeps the object alive, and the closure, function and data are not
        // part of the mask, so GObject does not read them.
        let id = unsafe {
            gobject_ffi::g_signal_handler_find(
                object,
                gobject_ffi::G_SIGNAL_MATCH_ID
                    | gobject_ffi::G_SIGNAL_MATCH_DETAIL
                    | gobject_ffi::G_SIGNAL_MATCH_UNBLOCKED,
                notify.into_glib(),
                detail,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if id == 0 {
            break;
        }
        // SAFETY: the handler was just found on this object.
        unsafe { gobject_ffi::g_signal_handler_block(object, id) };
        found.push(id);
    }
    for id in &found {
        // SAFETY: the loop above blocked each of these handlers once.
        unsafe { gobject_ffi::g_signal_handler_unblock(object, *id) };
    }
    found.len()
}

/// Connects the listeners that live as long as the program, without a preferences window: a bare
/// widget takes the style, and its own listeners go with it.
fn connect_program_listeners() {
    let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    install(&widget, &DrawnValues::DEFAULT, SchemeChoice::System);
}

/// A widget of a page: the page, its type and, when it carries one, its anchor.
fn describe(page: &str, widget: &gtk4::Widget) -> String {
    let name = widget.widget_name();
    let kind = widget.type_().name();
    if name.contains('.') {
        format!("{page}: {kind} {name}")
    } else {
        format!("{page}: {kind}")
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn destroying_the_window_releases_every_tab_page_and_the_theme_listeners() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        // The input method of ibus keeps every text field that had the focus, also in a window
        // without Tessera; the method of GTK itself keeps none.
        gtk4::Settings::default()
            .expect("the settings of the display")
            .set_gtk_im_module(Some("gtk-im-context-simple"));
        let app = support::application("app.tesseratiling.test.preferences_tab_pages_release");
        let looks = looks();
        // The leak this test guards only shows in the Adwaita look: never a silent skip.
        assert!(
            looks.iter().any(|(style, _)| *style == "adwaita")
                || std::env::var_os("TESSERA_REQUIRE_ADWAITA").is_none(),
            "TESSERA_REQUIRE_ADWAITA is set but the libadwaita look is missing"
        );
        connect_program_listeners();
        for (style, look) in looks {
            let of_the_program = theme_listeners(style);
            let model = PreferencesModel::from_config(Settings::default(), &en_localizer());
            let window = present_preferences(&app, look.as_ref(), &model, Rc::new(|_| {}));
            window.present();
            settle();
            assert!(
                theme_listeners(style) > of_the_program,
                "{style}: the window listens to the theme, or the disconnect check proves nothing"
            );

            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = section_stack(&root);
            let names: Vec<_> = stack
                .pages()
                .iter::<gtk4::StackPage>()
                .flatten()
                .filter_map(|page| page.name())
                .collect();
            for name in names {
                stack.set_visible_child_name(&name);
                settle();
            }
            let mut tracked = Vec::new();
            for page in stack.pages().iter::<gtk4::StackPage>().flatten() {
                let name = page.name().unwrap_or_default();
                walk(&page.child(), &mut |widget| {
                    tracked.push((describe(&name, widget), widget.downgrade()));
                });
            }
            assert!(
                tracked.len() > 500,
                "{style}: the pages must be tracked, not an empty tree ({} widgets)",
                tracked.len()
            );

            drop((stack, root));
            window.destroy();
            drop(window);

            let released = wait_until_within(Duration::from_secs(2), || {
                tracked.iter().all(|(_, widget)| widget.upgrade().is_none())
            });
            let mut alive = BTreeMap::<&str, usize>::new();
            for (description, widget) in &tracked {
                if widget.upgrade().is_some() {
                    *alive.entry(description).or_default() += 1;
                }
            }
            assert!(
                released,
                "{style}: a destroyed preferences window must not keep the widgets of its pages \
                 ({} of {} alive): {alive:#?}",
                alive.values().sum::<usize>(),
                tracked.len()
            );
            // The dialogs of the pages are toplevels of their own; they go with the pages, once
            // the main loop has run the disposals.
            let disconnected = wait_until_within(Duration::from_secs(2), || {
                theme_listeners(style) == of_the_program
            });
            assert!(
                disconnected,
                "{style}: a destroyed window must disconnect its theme listeners from the settings \
                 ({} connected, {of_the_program} of the program)",
                theme_listeners(style)
            );
        }
    });
}
