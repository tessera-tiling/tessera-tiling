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

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::{en_localizer, looks, section_stack, settle, wait_until_within, walk};

/// The theme properties of the process-wide settings the window listens to: the navigation
/// list and the live layout preview. GTK listens to the animation and color-scheme
/// properties itself, so those say nothing about the window.
const THEME_PROPERTIES: [&str; 2] = ["gtk-theme-name", "gtk-application-prefer-dark-theme"];

/// Whether a handler listens to a change of a theme property of the process-wide settings.
///
/// libadwaita's `AdwStyleManager` of the display listens to the dark preference for as long as
/// the process lives, so the adwaita look is judged by the theme name alone.
fn theme_listeners_connected(style: &str) -> bool {
    let settings = gtk4::Settings::default().expect("GTK settings are available");
    let notify = gtk4::glib::subclass::SignalId::lookup("notify", gtk4::Settings::static_type())
        .expect("GObject declares notify");
    THEME_PROPERTIES
        .into_iter()
        .filter(|property| style != "adwaita" || *property == "gtk-theme-name")
        .any(|property| {
            gtk4::glib::signal::signal_has_handler_pending(
                &settings,
                notify,
                Some(gtk4::glib::Quark::from_str(property)),
                true,
            )
        })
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
        let app = support::application("app.tesseratiling.test.preferences_tab_pages_release");
        let looks = looks();
        // The leak this test guards only shows in the Adwaita look: never a silent skip.
        assert!(
            looks.iter().any(|(style, _)| *style == "adwaita")
                || std::env::var_os("TESSERA_REQUIRE_ADWAITA").is_none(),
            "TESSERA_REQUIRE_ADWAITA is set but the libadwaita look is missing"
        );
        for (style, look) in looks {
            assert!(
                !theme_listeners_connected(style),
                "{style}: the check needs a process without theme listeners"
            );
            let model = PreferencesModel::from_config(Settings::default(), &en_localizer());
            let window = present_preferences(&app, look.as_ref(), &model, Rc::new(|_| {}));
            window.present();
            settle();
            assert!(
                theme_listeners_connected(style),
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
            assert!(
                wait_until_within(Duration::from_secs(2), || !theme_listeners_connected(style)),
                "{style}: a destroyed window must disconnect its theme listeners from the settings"
            );
        }
    });
}
